//! The whole program, as `mount` and `Shell::start` put it together, with its background work. The two doors are
//! in memory. virtax, the databases, the ledger, the AI and the clock are fakes.

use crate::app::{App, HOME, Served};
use crate::author::Author;
use crate::browser::{Browser, Page};
use crate::shell::{DOORMAN, Street, door};
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Door, Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::Public;
use control::wiring::{Ai, Mounted, Ports, mount};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::access::PersonAccess;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::PersonId;
use yours_core::operation::{NoHook, Operation, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::LiveStore;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::version::VersionRecord;
use yours_testkit::build::{extra, file, person, release, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::Inside;
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::FakeReleases;
use yours_wishes::build::Settings;

const HOST: &str = "localhost:8080";
/// The page of a waiting wish is loaded again every 10 seconds, so a person sees some of them.
const AN_ANSWER_TAKES: Duration = Duration::from_secs(25);

/// As in the profiles.
const LIMITS: Limits = Limits {
    request_time: Duration::from_secs(10),
    stop_time: Duration::from_secs(20),
    restarts: Restarts {
        most: 5,
        within: Duration::from_secs(60),
    },
};

/// The address of one of our four kinds of page: `app`, `try` or `manage`.
pub fn at(label: &str, path: &str) -> String {
    format!("http://{label}.{HOST}{path}")
}

/// Everything that a person could change: who uses which app, every wish, and the work that is still open.
#[derive(Debug, Clone, PartialEq)]
pub struct Rows {
    pub people: Vec<(PersonId, PersonAccess)>,
    pub versions: Vec<VersionRecord>,
    pub open: Vec<Operation>,
}

/// What another story has in the place of the usual one.
pub struct Story {
    pub author: Author,
    /// The start page of the normal app.
    pub home: &'static str,
    /// Usually empty: nobody has written the live release down.
    pub releases: FakeReleases,
}

pub struct Town {
    pub author: Arc<Author>,
    served: Arc<Mutex<Vec<Served>>>,
    live: Arc<FakeLive>,
    pub ledger: Arc<FakeLedger>,
    platform: Arc<FakePlatform>,
    pub clock: Arc<FakeClock>,
    public: Street,
    _shell: Shell,
}

impl Town {
    pub async fn new() -> Self {
        let (public, public_door) = door();
        Self::behind(public_door, public, HOST, AN_ANSWER_TAKES).await
    }

    pub async fn of(story: Story) -> Self {
        let (public, public_door) = door();
        Self::with(public_door, public, HOST, story, vec![]).await
    }

    /// `host` is what a browser calls it: a name and a port. Nobody uses `public` if the door is a real one. "teacher-2" owns the
    /// app, so that somebody can open a change to others.
    pub async fn behind(
        public_door: Box<dyn Door>,
        public: Street,
        host: &str,
        an_answer_takes: Duration,
    ) -> Self {
        Self::showing(HOME, public_door, public, host, an_answer_takes).await
    }

    /// The same, with another start page of the normal app.
    pub async fn showing(
        home: &'static str,
        public_door: Box<dyn Door>,
        public: Street,
        host: &str,
        an_answer_takes: Duration,
    ) -> Self {
        let story = Story {
            author: Author::new(an_answer_takes),
            home,
            releases: FakeReleases::default(),
        };
        Self::with(public_door, public, host, story, vec![person("teacher-2")]).await
    }

    async fn with(
        public_door: Box<dyn Door>,
        public: Street,
        host: &str,
        story: Story,
        owners: Vec<PersonId>,
    ) -> Self {
        let (data, data_door) = door();
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let platform = Arc::new(FakePlatform::default());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let served = Arc::default();
        let app = App {
            data,
            platform: Arc::downgrade(&platform),
            ledger: ledger.clone(),
            served: Arc::clone(&served),
        };
        the_main_app(&fleet, app, story.home).await;
        let author = Arc::new(story.author);
        let ports = Ports {
            connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
            live: live.clone(),
            release: live.clone(),
            runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
            ledger: ledger.clone(),
            fleet,
            workspace: platform.clone(),
            dialer: platform.clone(),
            kept: Arc::new(FakeKeptPages::default()),
            releases: Arc::new(story.releases),
            clock: clock.clone(),
            ids: Arc::new(FakeIds::default()),
            ai: Some(Ai {
                model: author.clone(),
                settings: Settings {
                    model: "a-model".to_owned(),
                    max_answer_tokens: 16_000,
                },
                at_once: Ai::AT_ONCE,
                note: None,
            }),
        };
        let mounted = mount(ports, router::Settings::new("http", host), owners, [3; 32]).await;
        let shell = starts(mounted.unwrap(), public_door, data_door);
        Self {
            author,
            served,
            live,
            ledger,
            platform,
            clock,
            public,
            _shell: shell,
        }
    }

    pub fn browser(&self) -> Browser {
        Browser::new(self.public.clone())
    }

    /// They choose their name on the first page, in a browser of their own.
    pub async fn signs_in(&self, name: &str) -> Person {
        let mut browser = self.browser();
        let page = browser.opens(&at("app", "/")).await;
        let page = browser.presses(&page, name, &[]).await;
        let inside = browser.looks_into(&page).await;
        Person { browser, inside }
    }

    /// Whose machine showed the last page of the live app, and from which files.
    pub fn last_served(&self) -> Served {
        self.served.lock().unwrap().last().unwrap().clone()
    }

    /// What the machines of the live app were asked, the oldest first.
    pub fn asked_for(&self) -> Vec<String> {
        let served = self.served.lock().unwrap();
        served.iter().map(|one| one.asked.clone()).collect()
    }

    pub async fn rows(&self) -> Rows {
        Rows {
            people: self.live.everyone(&World::Live).await.unwrap(),
            versions: self.ledger.versions().await.unwrap(),
            open: self.ledger.open_operations().await.unwrap(),
        }
    }

    /// The only wish that there is.
    pub async fn wish(&self) -> VersionRecord {
        let mut versions = self.rows().await.versions;
        assert_eq!(versions.len(), 1, "{versions:?}");
        versions.remove(0)
    }

    /// What each person has in the live database under this wish, past every app and without a trial.
    pub async fn records(&self, wish: &VersionRecord) -> BTreeMap<PersonId, Value> {
        let step = extra(wish.family.as_str(), "step");
        let mut records = BTreeMap::new();
        for (person, _) in self.rows().await.people {
            let found = self.live.record(&World::Live, &person, &step).await;
            if let Some(text) = found.unwrap() {
                records.insert(person, text);
            }
        }
        records
    }

    /// Every machine, point, network and disk.
    pub fn things(&self) -> Vec<String> {
        self.platform.everything()
    }
}

fn starts(mounted: Mounted, public_door: Box<dyn Door>, data_door: Box<dyn Door>) -> Shell {
    let Mounted {
        access,
        sites,
        work,
        ..
    } = mounted;
    let key = Secret::new(DOORMAN.into());
    Shell::start(
        Entrance {
            door: public_door,
            site: Arc::new(Public::new("localhost", sites)),
        },
        Entrance {
            door: data_door,
            site: Arc::new(DataEndpoint::new(key, access, None)),
        },
        work,
        LIMITS,
    )
}

/// The owner's app, and its test school.
async fn the_main_app(fleet: &FakeFleet, app: App, home: &str) {
    let image = format!("small-app@sha256:{}", "c".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let source = AppSource::Image { reference };
    let home = file("pages/home.php", home);
    let inside = Inside {
        files: [(home.path, home.content)].into(),
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(app), inside).unwrap();
    let first = release("release-1");
    let school = fleet.capture_school(&first).await.unwrap();
    fleet.build_base(&first, &source, &school).await.unwrap();
}

/// Somebody at their browser.
pub struct Person {
    pub browser: Browser,
    /// The app in the frame, as they opened it first. The tab stays open.
    pub inside: Page,
}

impl Person {
    /// Our page on `app`, and the app in it.
    pub async fn opens_the_app(&mut self) -> (Page, Page) {
        let ours = self.browser.opens(&at("app", "/")).await;
        let inside = self.browser.looks_into(&ours).await;
        (ours, inside)
    }

    /// Loads the page again whenever it asks for that, until it stays. Also gives every heading on the way.
    pub async fn waits(&mut self, mut page: Page) -> (Vec<String>, Page) {
        let mut headings = vec![page.heading()];
        for _ in 0..100 {
            let Some(seconds) = page.again_after else {
                return (headings, page);
            };
            sleep(Duration::from_secs(seconds)).await;
            page = self
                .browser
                .opens(&format!("http://{}{}", page.host, page.path))
                .await;
            headings.push(page.heading());
            headings.dedup();
        }
        panic!("it never ends: {headings:?}");
    }
}
