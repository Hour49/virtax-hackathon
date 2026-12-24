//! The owner at a browser, a ledger that a test fills, and a reader for the map.

use crate::browser::{Browser, MANAGE, Ours, Shown, header, selector};
use control::frame::TestPerson;
use control::manage::map::{MAP, MapPages, Outside, People};
use control::manage::updates::Results;
use control::shell::site::Site;
use scraper::ElementRef;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::Migration;
use yours_core::ids::{DiskId, NetworkId, PersonId, TestWorldId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{Gate, LiveRelease, ReleaseState, StoreError, Switch, SwitchError};
use yours_core::ports::platform::{Capacity, PlatformError, Room as ServerRoom};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, VersionResult};
use yours_testkit::build::{
    built, epoch, family, machine, main_app, operation, person, release, school_time, update,
    version, wish,
};
use yours_testkit::ledger::FakeLedger;
use yours_updates::plan::new_update;
use yours_updates::run::{NotDone, Stands};

pub const OWNER: &str = "teacher-1";
const GIB: u64 = 1 << 30;

#[derive(Clone)]
pub enum Says<T> {
    This(T),
    Fails,
    /// No answer ever comes.
    Hangs,
}

impl<T: Clone> Says<T> {
    async fn answer<E>(&self, error: E) -> Result<T, E> {
        match self {
            Self::This(it) => Ok(it.clone()),
            Self::Fails => Err(error),
            Self::Hangs => std::future::pending().await,
        }
    }
}

/// virtax, the live database and the run of the update, as a test wants them.
pub struct Script {
    pub room: Mutex<Says<ServerRoom>>,
    pub live: Mutex<Says<&'static str>>,
    pub results: Mutex<Says<Vec<Stands>>>,
    pub people: Mutex<Says<Vec<(AppVersion, usize)>>>,
}

/// 3 of 8 GiB are in use.
pub fn server() -> ServerRoom {
    ServerRoom {
        total_bytes: 8 * GIB,
        free_bytes: 5 * GIB,
        declared_bytes: 6 * GIB,
        ratio_percent: 100,
    }
}

const WHY: &str = "the reason is for the log";

impl Capacity for Script {
    fn room(&self) -> Answer<'_, ServerRoom, PlatformError> {
        let says = self.room.lock().unwrap().clone();
        let why = WHY.to_owned();
        Box::pin(async move { says.answer(PlatformError::Unknown { why }).await })
    }
}

impl People for Script {
    fn count(&self) -> Answer<'_, Vec<(AppVersion, usize)>, StoreError> {
        let says = self.people.lock().unwrap().clone();
        let why = WHY.to_owned();
        Box::pin(async move { says.answer(StoreError::Failed { why }).await })
    }
}

impl Results for Script {
    fn results<'a>(&'a self, _: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone> {
        let says = self.results.lock().unwrap().clone();
        let why = WHY.to_owned();
        Box::pin(async move {
            let failed = NotDone::Ledger(LedgerError::Failed { why });
            says.answer(failed).await
        })
    }
}

/// The map asks which release is live, and nothing else.
impl ReleaseState for Script {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        assert_eq!(*world, World::Live);
        let says = self.live.lock().unwrap().clone();
        let why = WHY.to_owned();
        Box::pin(async move {
            let live = says.answer(StoreError::Failed { why }).await?;
            Ok(LiveRelease {
                release: release(live),
                last_switch: None,
            })
        })
    }

    fn gate<'a>(&'a self, _: &'a World) -> Answer<'a, Gate, StoreError> {
        panic!("the map has nothing to do with the gate")
    }

    fn close_gate<'a>(&'a self, _: &'a World) -> Answer<'a, (), StoreError> {
        panic!("the map changes nothing")
    }

    fn open_gate<'a>(&'a self, _: &'a World) -> Answer<'a, (), StoreError> {
        panic!("the map changes nothing")
    }

    fn migrate<'a>(&'a self, _: &'a World, _: &'a [Migration]) -> Answer<'a, (), StoreError> {
        panic!("the map changes nothing")
    }

    fn switch<'a>(&'a self, _: &'a World, _: &'a Switch) -> Answer<'a, (), SwitchError> {
        panic!("the map changes nothing")
    }
}

pub struct MapRoom {
    pub ours: Arc<Ours>,
    pub pages: Arc<MapPages>,
    pub ledger: Arc<FakeLedger>,
    pub script: Arc<Script>,
}

impl MapRoom {
    /// `release-1` is live, and the ledger is empty.
    pub async fn new() -> Self {
        Self::with(&[OWNER]).await
    }

    pub async fn with(owners: &[&str]) -> Self {
        let owners: Vec<PersonId> = owners.iter().map(|id| person(id)).collect();
        let script = Arc::new(Script {
            room: Mutex::new(Says::This(server())),
            live: Mutex::new(Says::This("release-1")),
            results: Mutex::new(Says::This(vec![])),
            people: Mutex::new(Says::This(vec![])),
        });
        let ledger = Arc::new(FakeLedger::default());
        let mut pages = None;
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
                let outside = Outside {
                    frame: frame.clone(),
                    ledger: ledger.clone(),
                    release: script.clone(),
                    capacity: script.clone(),
                    people: script.clone(),
                    results: Some(script.clone()),
                    clock: stage.clock.clone(),
                };
                let site = Arc::new(MapPages::new(outside, owners));
                pages = Some(site.clone());
                Some(site)
            },
        )
        .await;
        Self {
            ours,
            pages: pages.unwrap(),
            ledger,
            script,
        }
    }

    pub async fn person(&self, id: &str) -> Browser {
        let mut browser = self.ours.browser();
        browser.signs_in(id).await;
        browser
    }

    pub async fn page(&self) -> Shown {
        self.page_at(MAP).await
    }

    pub async fn page_at(&self, path: &str) -> Shown {
        let page = self.person(OWNER).await.open(MANAGE, path).await;
        assert_eq!(page.status, 200, "{}", page.html);
        page
    }

    /// After how many seconds the page loads itself again. Nothing: it does not.
    pub async fn again(&self, path: &str) -> (u16, String) {
        let mut owner = self.person(OWNER).await;
        owner.open(MANAGE, path).await;
        let answer = self.pages.answer(owner.get(MANAGE, path)).await;
        (answer.status().as_u16(), header(&answer, "refresh"))
    }

    pub async fn adds(&self, row: &VersionRecord) {
        self.ledger.save_version(row).await.unwrap();
    }

    pub async fn adds_machine(&self, row: &MachineRecord) {
        self.ledger.save_machine(row).await.unwrap();
    }

    /// An update from `release-1` to `release-2`, and how its versions stand.
    pub async fn updates(&self, state: UpdateState, stands: Vec<Stands>) {
        let record = UpdateRecord {
            state,
            ..new_update(update("first"), release("release-1"), release("release-2"))
        };
        self.ledger.save_update(&record).await.unwrap();
        *self.script.results.lock().unwrap() = Says::This(stands);
    }

    pub fn is_live(&self, release: &'static str) {
        *self.script.live.lock().unwrap() = Says::This(release);
    }
}

/// `built`, on another wish.
pub fn on(id: &str, parent: &str) -> VersionRecord {
    VersionRecord {
        parent: wish(parent),
        ..built(id)
    }
}

/// What an update made of `old`: the same wish, for `release-2`.
pub fn again(old: &VersionRecord, id: &str) -> VersionRecord {
    let mut new = VersionRecord {
        id: version(id),
        ..old.clone()
    };
    if let Some(build) = &mut new.build {
        build.release = release("release-2");
    }
    new
}

/// The same wish before anything was built.
pub fn without_build(row: &VersionRecord) -> VersionRecord {
    VersionRecord {
        build: None,
        ..row.clone()
    }
}

pub fn stands(id: &str, result: Option<VersionResult>, tries: u8) -> Stands {
    Stands {
        version: version(id),
        result,
        tries,
        failures: Default::default(),
        not_seen: Default::default(),
        asks: None,
    }
}

pub fn test_world() -> World {
    World::Test(TestWorldId::new("world-1").unwrap())
}

/// Last used when the school's clock began.
pub fn row(id: &str, world: World, purpose: Purpose, state: MachineState) -> MachineRecord {
    MachineRecord {
        id: machine(id),
        world,
        purpose,
        state,
        operation: operation("operation-1"),
        disk: DiskId::new(format!("disk-of-{id}")).unwrap(),
        network: NetworkId::new(format!("network-of-{id}")).unwrap(),
        last_used: school_time(),
        sleeps: 0,
    }
}

/// The own machine of `pupil-1` for this version.
pub fn fork(id: &str, of: &str, state: MachineState) -> MachineRecord {
    let serves = Serves::Private {
        version: version(of),
        person: person("pupil-1"),
        epoch: epoch(2),
    };
    row(id, World::Live, Purpose::App(serves), state)
}

pub fn shared(id: &str, of: &str, state: MachineState) -> MachineRecord {
    let version = version(of);
    let serves = Purpose::App(Serves::Shared { version });
    row(id, World::Live, serves, state)
}

pub fn main_machine(id: &str, release: &str, state: MachineState) -> MachineRecord {
    row(id, World::Live, Purpose::App(main_app(release)), state)
}

/// One wish in the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub parent: String,
    pub stage: String,
    pub result: String,
    pub machines: Vec<String>,
    pub is_new: bool,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

/// The wishes of one tree by their number. A wish that is there twice fails here.
pub fn marks(page: &Shown, tree: &str) -> BTreeMap<u32, Mark> {
    let html = page.parsed();
    let wishes = selector(&format!("svg[data-map=\"{tree}\"] g[data-wish]"));
    let mut found = BTreeMap::new();
    for one in html.select(&wishes) {
        let word = |name: &str| one.attr(name).unwrap_or_default().to_owned();
        let place = word("transform");
        let place = place
            .strip_prefix("translate(")
            .and_then(|rest| rest.strip_suffix(')'));
        let (x, y) = place.unwrap().split_once([' ', ',']).unwrap();
        let machines = selector("[data-machine]");
        let machines = one.select(&machines);
        let mut machines: Vec<_> = machines
            .map(|one| one.attr("data-machine").unwrap().to_owned())
            .collect();
        machines.sort();
        let circle = one.select(&selector("circle")).next().unwrap();
        let mark = Mark {
            parent: word("data-parent"),
            stage: word("data-stage"),
            result: word("data-result"),
            machines,
            is_new: one.attr("data-new").is_some(),
            x: x.trim().parse().unwrap(),
            y: y.trim().parse().unwrap(),
            size: circle.attr("r").unwrap().parse().unwrap(),
        };
        let number = word("data-wish").parse().unwrap();
        assert!(
            found.insert(number, mark).is_none(),
            "wish {number} is there twice"
        );
    }
    found
}

pub fn has_tree(page: &Shown, tree: &str) -> bool {
    !page
        .all(&format!("svg[data-map=\"{tree}\"]"), "data-map")
        .is_empty()
}

/// Did the live release change?
pub fn is_new(page: &Shown, tree: &str) -> bool {
    let tree = format!("svg[data-map=\"{tree}\"][data-new]");
    !page.all(&tree, "data-map").is_empty()
}

/// The words of the only element that fits. `None`: there is none.
pub fn says(page: &Shown, what: &str) -> Option<String> {
    let html = page.parsed();
    let what = selector(what);
    let mut found = html.select(&what);
    let words = |one: ElementRef<'_>| {
        let words: Vec<_> = one.text().flat_map(str::split_whitespace).collect();
        words.join(" ")
    };
    let first = found.next().map(words);
    assert!(found.next().is_none(), "it is there twice");
    first
}

pub fn wish_says(page: &Shown, number: u32) -> String {
    says(page, &format!("#wish-{number}")).unwrap()
}

pub fn number(page: &Shown, name: &str) -> Option<String> {
    says(page, &format!("[data-number=\"{name}\"]"))
}

/// Awake, asleep, on the way, without an answer.
pub fn counts(page: &Shown) -> [u32; 4] {
    ["awake", "asleep", "moving", "no-answer"].map(|name| {
        let number = number(page, name);
        number.map_or(0, |number| number.parse().unwrap())
    })
}
