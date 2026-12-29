//! Wishes on the fakes that passed their check, and the program, which can be started again.

use super::outside::{Outside, Through, Trouble};
use crate::accept::{Ports, Problem, Stands, Trials};
use crate::build::{self, Builder, Checked, End, NewWish, NotYet, Settings};
use crate::versions::Machines;
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use yours_core::access::{PersonAccess, Role};
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::{Check, FailureReason};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{Hash, MachineId, PersonId, PointId, VersionId};
use yours_core::operation::{NoHook, Operation, Runner};
use yours_core::ports::fleet::{Fleet, TestWorld};
use yours_core::ports::guest::{Dialer, Limits, Method, PageRequest, Workspace};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, DataError, LiveStore, ReleaseState, Saved, Switch};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::NewRelease;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{
    Visitor, extra, family, file, operation, person, put, release, school_time, step, version, wish,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, private};
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::orders::Order;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;

/// The family of the wish `steps`. It is no ID that stands anywhere else.
pub const FAMILY: &str = "f7c2";
/// How long a trial lasts.
pub const WEEK: u64 = 7 * 24 * 3600;
pub const NOTHING: [&str; 0] = [];

/// The new page is what the check looks for. It does not notice the change to the old one.
pub const CHANGE: &str = "CHANGE 1
NEW pages/steps.php
CONTENT
My steps
One
END
FILE pages/home.php
SEARCH
home
REPLACE
my home
END
DONE
";

/// Whose wish `steps` is.
pub fn ana() -> PersonId {
    person("pupil-1")
}

pub fn steps() -> VersionId {
    version("steps")
}

/// Another wish of Ana.
pub fn plans() -> VersionId {
    version("plans")
}

/// What a pupil asks for, and what the AI answers.
#[derive(Clone)]
pub struct Idea {
    pub id: &'static str,
    pub family: &'static str,
    pub author: &'static str,
    pub parent: AppVersion,
    /// They stand nowhere else, so the fake AI finds its answers by them.
    pub words: &'static str,
    /// The page that the check opens.
    pub page: &'static str,
    pub change: String,
}

impl Idea {
    pub fn steps() -> Self {
        Self {
            id: "steps",
            family: FAMILY,
            author: "pupil-1",
            parent: AppVersion::Main,
            words: "I want to see the steps.",
            page: "My steps",
            change: CHANGE.to_owned(),
        }
    }

    /// Another wish of the same pupil.
    pub fn plans() -> Self {
        Self {
            id: "plans",
            family: "a81d",
            words: "I want to make plans.",
            page: "My plans",
            change: "CHANGE 1\nNEW pages/plans.php\nCONTENT\nMy plans\nOne\nEND\nDONE\n".to_owned(),
            ..Self::steps()
        }
    }

    fn answers(&self) -> [Recording; 3] {
        let Self { page, author, .. } = self;
        let check = json!({
            "version": 1,
            "names": { "links": [page], "headings": [page], "labels": [], "records": [] },
            "scenes": [{ "as": author, "steps": [
                { "open": "/" },
                { "follow": { "link": page } },
                { "expect_text": { "target": { "heading": page }, "contains": "One" } },
            ] }],
        });
        let check = json!({ "says": format!("The test opens {page}."), "check": check });
        // The second one looks for a link that isn't there.
        let card = |says: &str, link: &str| {
            json!({ "says": says, "scenes": [{ "as": author, "steps": [
                { "open": "/" },
                { "follow": { "link": link } },
                { "expect_text": { "target": { "heading": page }, "contains": "One" } },
            ] }] })
        };
        let cards = [
            card("It has One.", page),
            card("It has a second page.", "Another page"),
            card("It is a page of its own.", page),
        ];
        let cards = json!({ "cards": cards }).to_string();
        [
            Recording::new("wish-check", &check.to_string()).about(self.words),
            Recording::new("wish-code", &self.change).about(self.words),
            Recording::new("wish-cards", &cards).about(self.words),
        ]
    }
}

/// Every file of an app, by its path.
type Files = BTreeMap<String, Hash>;

fn hashes(files: Vec<SourceFile>) -> Files {
    let files = files.into_iter();
    files
        .map(|file| (file.path.to_string(), Hash::of(&file.content)))
        .collect()
}

/// A clone is the same stage.
#[derive(Clone)]
pub struct Stage {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub fleet: Arc<FakeFleet>,
    /// What the program gets as its fleet, and for the files in the machines.
    pub machines: Arc<Machines>,
    pub clock: Arc<FakeClock>,
    pub model: Arc<FakeModel>,
    /// Empty at first: then nobody knows the owner's checks.
    pub releases: Arc<FakeReleases>,
    /// Every call of the program goes through it.
    pub outside: Arc<Outside>,
    /// The clean point of the main app.
    pub base: PointId,
    /// The app machine of each run of a check, with all files that were in it.
    tested: Arc<Mutex<Vec<(MachineId, Files)>>>,
    before: Vec<String>,
    /// These two keep nothing in memory between two calls, so a restart changes nothing about them.
    runner: Arc<Runner>,
    builder: Arc<OnceLock<Arc<Builder>>>,
}

impl Stage {
    /// `release-1` is live, and the wish `steps` has passed its check. Nobody has tried it yet.
    pub fn new() -> Self {
        Self::ready(1)
    }

    /// `plans` has passed its check too. It is another wish of Ana.
    pub fn with_plans() -> Self {
        Self::ready(2)
    }

    /// The first half is the same every time, so it runs once, and the other stages get its rows.
    fn ready(wishes: usize) -> Self {
        static ROWS: OnceLock<[(Operation, VersionRecord); 2]> = OnceLock::new();
        static SCHOOL: OnceLock<School> = OnceLock::new();
        let school = SCHOOL.get_or_init(School::invented);
        let new = || Self::with(school.clone(), &[Idea::steps(), Idea::plans()]);
        let rows = ROWS.get_or_init(|| {
            let stage = new();
            [Idea::steps(), Idea::plans()].map(|idea| {
                stage.build(&idea);
                let operation = run(stage.ledger.operation(&operation(idea.id)));
                (operation.unwrap().unwrap(), stage.record(idea.id))
            })
        });
        let stage = new();
        for (operation, record) in rows.iter().take(wishes) {
            run(stage.ledger.add_operation(operation)).unwrap();
            run(stage.ledger.save_version(record)).unwrap();
        }
        stage
    }

    /// The AI knows these ideas, and nobody has asked for one yet.
    pub fn with(school: School, ideas: &[Idea]) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let live = Arc::new(FakeLive::new(school, release("release-1")));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let reference = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
        let source = AppSource::Image { reference };
        let files = [
            file("pages/home.php", "home\n"),
            file("pages/tasks.php", "tasks\n"),
        ];
        let inside = Inside {
            files: files.map(|file| (file.path, file.content)).into(),
            ..Inside::default()
        };
        fleet.add_app(&source, Arc::new(PlainApp), inside).unwrap();
        let base = run(async {
            let one = release("release-1");
            let school = fleet.capture_database().await.unwrap();
            fleet.build_base(&one, &source, &school).await.unwrap()
        });
        let answers = ideas.iter().flat_map(Idea::answers);
        let outside = Arc::<Outside>::default();
        let log = Arc::new(Through(ledger.clone(), outside.clone()));
        Self {
            runner: Arc::new(Runner::new(log, Arc::new(NoHook))),
            builder: Arc::default(),
            before: platform.everything(),
            machines: Machines::new(&fleet, &platform, &ledger),
            platform,
            ledger,
            live,
            fleet,
            clock,
            model: Arc::new(FakeModel::new(answers.chain([Recording::okay()]).collect())),
            releases: Arc::default(),
            outside,
            base,
            tested: Arc::default(),
        }
    }

    /// The live release has one check of the owner: a teacher follows this link.
    pub fn owner_follows(&self, link: &str) {
        let check = json!({
            "version": 1,
            "names": { "links": [link], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "teacher-1", "steps": [
                { "open": "/" },
                { "follow": { "link": link } },
            ] }],
        });
        let reference = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
        self.releases.add(NewRelease {
            id: release("release-1"),
            previous: None,
            app: AppSource::Image { reference },
            migrations: vec![],
            owner_checks: vec![serde_json::from_value(check).unwrap()],
            contract: 1.try_into().unwrap(),
            keeps: vec![],
            renames: vec![],
            label_renames: vec![],
            endless_pages: [].into(),
        });
    }

    /// The first half of a wish, up to where it ends or waits.
    pub fn ask(&self, idea: &Idea) -> Result<End, NotYet> {
        run(self.builder().start(NewWish {
            version: version(idea.id),
            family: family(idea.family),
            author: person(idea.author),
            role: Role::Pupil,
            words: Text::new(idea.words).unwrap(),
            parent: idea.parent.clone(),
            at: school_time(),
        }))
    }

    /// The first half of a wish. The calls that it needs do not count.
    pub fn build(&self, idea: &Idea) -> Checked {
        let ended = self.ask(idea);
        self.outside.forget();
        match ended {
            Ok(End::Checked(checked)) => *checked,
            other => panic!("the first half of a wish (#38) has to work: {other:?}"),
        }
    }

    /// What the first half says about a wish that has ended.
    pub fn checked(&self, id: &str) -> Checked {
        let ended = run(self.builder().go_on(&version(id)));
        self.outside.forget();
        match ended {
            Ok(End::Checked(checked)) => *checked,
            other => panic!("{other:?}"),
        }
    }

    fn through<T>(&self, fake: &Arc<T>) -> Arc<Through<T>> {
        Arc::new(Through(fake.clone(), self.outside.clone()))
    }

    fn ports(&self) -> Ports {
        Ports {
            fleet: self.through(&self.machines),
            workspace: self.through(&self.machines),
            store: self.through(&self.live),
            release: self.through(&self.live),
            ledger: self.through(&self.ledger),
            clock: self.clock.clone(),
            runner: self.runner.clone(),
        }
    }

    pub fn builder(&self) -> Arc<Builder> {
        let new = || Arc::new(self.new_builder(&self.ports()));
        self.builder.get_or_init(new).clone()
    }

    fn new_builder(&self, ports: &Ports) -> Builder {
        let (platform, tested) = (self.platform.clone(), self.tested.clone());
        // A run finds the page if one of the files has its name.
        let judge = move |check: &Check, _: Option<&_>, world: &TestWorld| {
            let files = run(platform.read_all(&world.app)).unwrap();
            let found = (world.app.clone(), hashes(files.clone()));
            tested.lock().unwrap().push(found);
            let page = check.names.links.as_slice()[0].as_str();
            let is_there = |content: &[u8]| String::from_utf8_lossy(content).contains(page);
            let fails = match files.iter().any(|file| is_there(&file.content)) {
                true => vec![],
                false => vec![(1, 2, FailureReason::NotFound)],
            };
            Ok(check_run(check, &fails).unwrap())
        };
        let ports = build::Ports {
            model: self.model.clone(),
            checks: Arc::new(FakeChecks::new(judge)),
            fleet: ports.fleet.clone(),
            connections: Arc::new(FakeConnections::new(
                self.platform.clone(),
                self.live.clone(),
            )),
            workspace: ports.workspace.clone(),
            dialer: self.platform.clone(),
            store: ports.store.clone(),
            release: ports.release.clone(),
            ledger: ports.ledger.clone(),
            releases: self.releases.clone(),
            clock: ports.clock.clone(),
            runner: ports.runner.clone(),
        };
        let settings = Settings {
            model: "a-model".to_owned(),
            max_answer_tokens: 16_000,
        };
        Builder::new(ports, settings).unwrap()
    }

    /// The program from its start on. A second one is the program after a restart.
    pub fn program(&self) -> Trials {
        Trials::new(self.ports(), self.builder())
    }

    pub fn row(&self, who: &PersonId) -> PersonAccess {
        run(self.live.access(&World::Live, who)).unwrap().unwrap()
    }

    pub fn record(&self, id: &str) -> VersionRecord {
        run(self.ledger.version(&version(id))).unwrap().unwrap()
    }

    /// Every machine, disk, network and point that was not there before the first wish.
    pub fn left(&self) -> Vec<String> {
        let mut all = self.platform.everything();
        all.retain(|one| !self.before.contains(one));
        all
    }

    /// The fork that the router opens for Ana: the one of their trial, or of the version that they use.
    pub fn their_fork(&self) -> Serves {
        let row = self.row(&ana());
        match (row.stored_trial(), row.version()) {
            (Some(trial), _) => private(&trial.version, &ana(), trial.epoch),
            (None, AppVersion::Wish(version)) => private(version, &ana(), row.epoch()),
            (None, AppVersion::Main) => panic!("they use the main app"),
        }
    }

    pub fn opens(&self, serves: &Serves, path: &str) -> String {
        let request = PageRequest {
            method: Method::Get,
            path: path.to_owned(),
            headers: vec![],
            body: vec![],
        };
        let limits = Limits {
            time: Duration::from_secs(1),
            bytes: 1 << 20,
        };
        let lease = run(self.fleet.lease(&World::Live, serves)).unwrap();
        let page = run(self.platform.send(lease.machine(), &request, limits)).unwrap();
        lease.finish();
        String::from_utf8(page.body).unwrap()
    }

    /// Every file in this machine.
    pub fn files(&self, serves: &Serves) -> Files {
        let lease = run(self.fleet.lease(&World::Live, serves)).unwrap();
        let files = run(self.platform.read_all(lease.machine())).unwrap();
        lease.finish();
        hashes(files)
    }

    /// The last run of a check: the clean point that its app was started from, and every file that was in it.
    pub fn last_tested(&self) -> (PointId, Files) {
        let tested = self.tested.lock().unwrap();
        let (app, files) = tested.last().unwrap().clone();
        let worlds = self.machines.worlds();
        let its = worlds.into_iter().find(|world| world.app == app);
        (its.unwrap().from, files)
    }

    /// A page of `steps` that Ana has open now. A save from it can also arrive much later.
    pub fn page(&self) -> Visitor {
        let row = self.row(&ana());
        let trial = row.stored_trial().map(|trial| trial.epoch);
        Visitor::new("pupil-1").on("steps", FAMILY, trial.unwrap_or(row.epoch()))
    }

    /// Ana ticks a step on this page. Each tick is a form of its own.
    pub fn ticks(&self, page: &Visitor, key: &str) -> Result<Saved, DataError> {
        let page = page.clone().sends(key).at(self.clock.now());
        let write = put(FAMILY, key, json!(true));
        run(self.live.save(&page.arrive(), step(1), &write, page.now))
    }

    /// Does this tick count for good?
    pub fn has_tick(&self, key: &str) -> bool {
        let tick = extra(FAMILY, key);
        let tick = run(self.live.record(&World::Live, &ana(), &tick));
        tick.unwrap().is_some()
    }

    /// The rows of everybody else.
    pub fn others(&self) -> Vec<(PersonId, PersonAccess)> {
        let mut all = run(self.live.everyone(&World::Live)).unwrap();
        all.retain(|(person, _)| *person != ana());
        all
    }

    /// The number of the only call with this name.
    pub fn number_of(&self, name: &str) -> usize {
        let calls = self.outside.calls();
        let mut found = calls.iter().enumerate().filter(|(_, one)| **one == name);
        let (number, _) = found.next().unwrap();
        assert_eq!(found.next(), None, "{name} is there twice: {calls:?}");
        number
    }

    /// The commit of this call is still on its way when its answer is lost.
    pub fn is_late_at(&self, number: usize) {
        let live = self.live.clone();
        let late = move || live.faults.next(LiveCall::ChangeAccess, LiveFault::Late);
        self.outside.before(number, late);
    }

    /// Ana says yes to their trial. The live database has it, and the ledger doesn't.
    pub fn lose_the_record_of_a_yes(&self, how: Trouble) {
        let save = {
            let stage = tried();
            run(stage.program().yes(&ana(), &steps())).unwrap();
            stage.number_of("replace_version")
        };
        self.outside.trouble(save, how);
        let told = run(self.program().yes(&ana(), &steps()));
        assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
        assert_eq!(*self.row(&ana()).version(), wish("steps"));
        assert_eq!(self.record("steps").state, WishState::Trying);
    }

    /// `release-2` goes live, and everybody is on its main app.
    pub fn update(&self) {
        run(async {
            let people = self.live.everyone(&World::Live).await.unwrap();
            let people = people.into_iter();
            let switch = Switch {
                operation: operation("the-switch"),
                from: release("release-1"),
                to: release("release-2"),
                people: people
                    .map(|(person, _)| (person, AppVersion::Main))
                    .collect(),
            };
            self.live.close_gate(&World::Live).await.unwrap();
            self.live.switch(&World::Live, &switch).await.unwrap();
            self.live.open_gate(&World::Live).await.unwrap();
        });
    }

    /// Ana uses another version from now on, whoever decided that.
    pub fn move_ana(&self) {
        let to = AccessChange::MoveTo(wish("another"));
        let now = school_time();
        run(self.live.change_access(&World::Live, &ana(), &to, now)).unwrap();
    }

    /// Ana tries `steps`, and the ledger and the platform say the same: there is one clean point, and
    /// its record names it.
    pub fn is_trying(&self, why: &str) {
        let row = self.row(&ana());
        let trial = row.stored_trial().map(|trial| trial.version.clone());
        assert_eq!(trial, Some(steps()), "{why}");
        self.is_kept(WishState::Trying, why);
    }

    /// The record of `steps` has this state and its build, and nothing is there that nobody knows.
    pub fn is_kept(&self, state: WishState, why: &str) {
        let record = self.record("steps");
        assert_eq!(record.state, state, "{why}");
        let build = record.build.unwrap_or_else(|| panic!("no build: {why}"));
        let mut points = self.left();
        points.retain(|one| one.starts_with("point"));
        assert_eq!(points, [build.clean_point.to_string()], "{why}");
        self.is_quiet(why);
    }

    /// Nothing of `steps` is left. The ledger says why.
    pub fn is_ended(&self, state: WishState, why: &str) {
        let row = self.row(&ana());
        assert_eq!(row.stored_trial(), None, "{why}");
        assert_ne!(*row.version(), wish("steps"), "{why}");
        let record = self.record("steps");
        assert_eq!((record.state, record.build), (state, None), "{why}");
        assert_eq!(self.left(), NOTHING, "{why}");
        self.is_quiet(why);
    }

    /// What the program has begun and not ended.
    pub fn open(&self) -> Vec<Operation> {
        run(self.ledger.open_operations()).unwrap()
    }

    fn is_quiet(&self, why: &str) {
        let open = self.open();
        assert!(open.is_empty(), "{why}: {open:?}");
    }
}

type Part<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// Two parts of the program at the same time. `order` says whose call goes next.
pub fn both<A, B>(
    stage: &Stage,
    order: &mut Order,
    one: impl Future<Output = A>,
    other: impl Future<Output = B>,
) -> (A, B) {
    let (mut first, mut second) = (None, None);
    let turns = &stage.outside.turns;
    turns.hold(true);
    {
        let parts: [Part<'_>; 2] = [
            Box::pin(async { first = Some(one.await) }),
            Box::pin(async { second = Some(other.await) }),
        ];
        let parts = RefCell::new(parts.map(Some));
        let settle = async |_: bool| {
            let mut context = Context::from_waker(Waker::noop());
            for part in parts.borrow_mut().iter_mut() {
                let polled = part.as_mut().map(|part| part.as_mut().poll(&mut context));
                if polled == Some(Poll::Ready(())) {
                    *part = None;
                }
            }
        };
        let is_over = || parts.borrow().iter().all(Option::is_none);
        run(order.play(turns, is_over, settle));
    }
    turns.hold(false);
    (first.unwrap(), second.unwrap())
}

/// Ana tries `steps`. The calls that it took do not count.
pub fn tried() -> Stage {
    let stage = Stage::new();
    let stands = run(stage.program().start(&ana(), &steps()));
    assert!(matches!(stands, Ok(Stands::Trying(_))), "{stands:?}");
    stage.outside.forget();
    stage
}

/// The names of the calls of a start that nothing disturbs.
pub fn calls_of_a_start() -> Vec<&'static str> {
    let stage = Stage::new();
    run(stage.program().start(&ana(), &steps())).unwrap();
    stage.outside.calls()
}

/// Plays the program until it answers, or until it ends in the middle. The fakes never wait, so
/// whoever waits has crashed.
pub fn play<T>(work: impl Future<Output = T>) -> Option<T> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}
