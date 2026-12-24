//! The owner at a browser, and a run that notes what it was asked.

use crate::browser::{Browser, MANAGE, Ours, Shown};
use crate::stage::settle;
use control::frame::{FORM_ID, TestPerson};
use control::manage::updates::{Outside, Results, UPDATES, UpdatePages};
use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::updates::{OwnersUpdate, Run};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId, UpdateId};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::{person, release, update};
use yours_updates::plan::new_update;
use yours_updates::run::{NotBegun, NotDone, Now, OwnerSays, Stands};

pub const OWNER: &str = "teacher-1";

/// What a test wants to hear from the run, and what the run was asked.
#[derive(Default)]
pub struct Script {
    /// The answer to every `go_on`. `None`: a piece runs and never ends.
    pub now: Mutex<Option<Now>>,
    pub state: Mutex<Option<UpdateState>>,
    pub begins: Mutex<Option<NotBegun>>,
    pub refuses: Mutex<Option<NotDone>>,
    pub results: Mutex<Option<Result<Vec<Stands>, NotDone>>>,
    said: Mutex<Vec<String>>,
}

impl Script {
    fn answers(&self, what: String) -> Result<(), NotDone> {
        self.said.lock().unwrap().push(what);
        self.refuses.lock().unwrap().clone().map_or(Ok(()), Err)
    }
}

impl Run for Script {
    fn state(&self) -> Answer<'_, Option<UpdateState>, LedgerError> {
        let state = *self.state.lock().unwrap();
        Box::pin(async move { Ok(state) })
    }

    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun> {
        self.said.lock().unwrap().push(format!("begin {to}"));
        let refused = self.begins.lock().unwrap().clone();
        Box::pin(async move { refused.map_or_else(|| Ok(update("new")), Err) })
    }

    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>> {
        let now = self.now.lock().unwrap().clone();
        Box::pin(async move {
            match now {
                Some(now) => now,
                None => std::future::pending().await,
            }
        })
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(async move { self.answers(format!("the owner says {}", answer.is_fine)) })
    }

    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone> {
        Box::pin(async { self.answers("without the owner".to_owned()) })
    }

    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone> {
        Box::pin(async move { self.answers(format!("stop: {why}")) })
    }
}

impl Results for Script {
    fn results<'a>(&'a self, _: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone> {
        let results = self.results.lock().unwrap().clone();
        Box::pin(async move { results.unwrap_or(Ok(vec![])) })
    }
}

/// An update from `release-1` to `release-2` that is in this state.
pub fn record(id: &str, state: UpdateState) -> UpdateRecord {
    UpdateRecord {
        state,
        ..new_update(update(id), release("release-1"), release("release-2"))
    }
}

pub struct Office {
    pub ours: Arc<Ours>,
    pub pages: Arc<UpdatePages>,
    pub script: Arc<Script>,
    pub background: Option<Background>,
}

impl Office {
    /// No update is going on.
    pub async fn new() -> Self {
        Self::with(&[OWNER], Some(Now::NoUpdate), None).await
    }

    /// This update is going on, and this is what the run says.
    pub async fn during(state: UpdateState, now: Option<Now>) -> Self {
        Self::with(&[OWNER], now, Some(record("first", state))).await
    }

    pub async fn with(owners: &[&str], now: Option<Now>, open: Option<UpdateRecord>) -> Self {
        let script = Arc::new(Script::default());
        *script.now.lock().unwrap() = now;
        *script.state.lock().unwrap() = open.as_ref().map(|one| one.state);
        let owners: Vec<PersonId> = owners.iter().map(|id| person(id)).collect();
        let (mut background, mut pages) = (None, None);
        let ours = Ours::with_pages(
            |settings| {
                settings.people.push(TestPerson {
                    id: person(OWNER),
                    name: "Ms Ionescu".to_owned(),
                    role: yours_core::access::Role::Teacher,
                    about: None,
                });
            },
            |stage, frame| {
                let work = Arc::new(OwnersUpdate::new(script.clone(), stage.clock.clone()));
                let restarts = Restarts {
                    most: 0,
                    within: Duration::from_secs(60),
                };
                background = Some(Background::start(vec![work.clone()], restarts));
                let outside = Outside {
                    frame: frame.clone(),
                    ledger: stage.ledger.clone(),
                    work,
                    results: script.clone(),
                    clock: stage.clock.clone(),
                };
                let site = Arc::new(UpdatePages::new(outside, owners));
                pages = Some(site.clone());
                Some(site)
            },
        )
        .await;
        let office = Self {
            ours,
            pages: pages.unwrap(),
            script,
            background,
        };
        if let Some(open) = open {
            office.saves(&open).await;
        }
        settle().await;
        office
    }

    pub async fn saves(&self, record: &UpdateRecord) {
        self.ours.stage.ledger.save_update(record).await.unwrap();
    }

    pub async fn person(&self, id: &str) -> Browser {
        let mut browser = self.ours.browser();
        browser.signs_in(id).await;
        browser
    }

    /// What the run was asked since the last look, but not each `go_on`.
    pub fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.script.said.lock().unwrap())
    }

    /// The page as the owner sees it now.
    pub async fn page(&self) -> Shown {
        let page = self.person(OWNER).await.open(MANAGE, UPDATES).await;
        assert_eq!(page.status, 200, "{}", page.html);
        page
    }
}

/// Which of our three buttons are on the page.
pub fn buttons(page: &Shown) -> Vec<String> {
    page.all("form[method=\"post\"]", "action")
}

/// Sends the form with this ID from a page on `manage`.
pub async fn presses(
    browser: &mut Browser,
    action: &str,
    id: &str,
    fields: &[(&str, &str)],
) -> Shown {
    let mut all = vec![(FORM_ID, id)];
    all.extend(fields);
    browser.send(browser.post(MANAGE, action, &all)).await
}
