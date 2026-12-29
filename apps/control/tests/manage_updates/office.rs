//! The owner at a browser, and a run that notes what it was asked.

use crate::browser::{Browser, MANAGE, Ours, Shown};
use crate::stage::{HOST, settle};
use control::frame::{FORM_ID, TestPerson};
use control::manage::updates::shown::{self, ShownPages};
use control::manage::updates::{Outside, Results, UPDATES, UpdatePages};
use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::updates::{OwnersUpdate, Run};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId, UpdateId};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::system::Ids;
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::{person, release, update};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_updates::plan::new_update;
use yours_updates::run::{NotBegun, NotDone, Now, OwnerSays, Stands};

pub const OWNER: &str = "teacher-1";

/// Other numbers than those of the router and of our pages, so that nothing is the same by accident.
#[derive(Default)]
struct Labels(AtomicU64);

impl Ids for Labels {
    fn random(&self) -> [u8; 16] {
        let number = self.0.fetch_add(1, Ordering::Relaxed);
        (u128::from(number) | 0xe << 124).to_be_bytes()
    }
}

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
    fn going(&self) -> Answer<'_, Option<(UpdateId, UpdateState)>, LedgerError> {
        let state = *self.state.lock().unwrap();
        Box::pin(async move { Ok(state.map(|state| (update("new"), state))) })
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

    fn is_pausing(&self) -> bool {
        false
    }

    fn keeps_people_waiting(&self) -> Answer<'_, bool, LedgerError> {
        Box::pin(async { Ok(false) })
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(async move {
            let OwnerSays {
                version,
                build,
                by,
                is_fine,
                also_unseen,
            } = answer;
            let unseen = if *also_unseen { ", also unseen" } else { "" };
            self.answers(format!(
                "{by} says {is_fine} to {version}, {build:?}{unseen}"
            ))
        })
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
    pub kept: Arc<FakeKeptPages>,
    pub shown: Arc<ShownPages>,
    pub background: Option<Background>,
}

fn the_owner() -> TestPerson {
    TestPerson {
        id: person(OWNER),
        name: "Ms Ionescu".to_owned(),
        role: yours_core::access::Role::Teacher,
        about: None,
    }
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
        let (mut background, mut pages, mut shown) = (None, None, None);
        let kept = Arc::new(FakeKeptPages::default());
        let ours = Ours::with_pages(
            |settings| {
                settings.people.push(the_owner());
            },
            |stage, frame| {
                let work = Arc::new(OwnersUpdate::new(script.clone(), stage.clock.clone()));
                let restarts = Restarts {
                    most: 0,
                    within: Duration::from_secs(60),
                };
                background = Some(Background::start(vec![work.clone()], restarts));
                let outside = shown::Outside {
                    kept: kept.clone(),
                    clock: stage.clock.clone(),
                    ids: Arc::new(Labels::default()),
                    router: stage.router.clone(),
                };
                let settings = shown::Settings::new("https", HOST);
                let frames = Arc::new(ShownPages::new(outside, settings));
                shown = Some(frames.clone());
                let outside = Outside {
                    frame: frame.clone(),
                    ledger: stage.ledger.clone(),
                    work,
                    results: script.clone(),
                    kept: kept.clone(),
                    shown: frames,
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
            shown: shown.unwrap(),
            kept,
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

/// Which of our three buttons are on the page. "Sign out" is on every page and none of them.
pub fn buttons(page: &Shown) -> Vec<String> {
    page.all(
        "form[method=\"post\"]:not([action=\"/sign-out\"])",
        "action",
    )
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
