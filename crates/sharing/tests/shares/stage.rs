//! A school in which three people have the same wish, each in a version of their own, and the programs that
//! work on it. "teacher-1" and "teacher-2" own the app.
//!
//! The checks are fakes. But each run looks first whether the world that it gets is right.

use crate::outside::{Paper, Runs, Seam, Trouble};
use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::access::PersonAccess;
use yours_core::choice::{Address, VersionFacts, Wanted, wanted};
use yours_core::formats::check::{Action, Check, FailureReason, Step};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{BuildHash, FamilyId, Hash, VersionId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::Runner;
use yours_core::ports::fleet::{Fleet, NewBuild, TestWorld};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, Gate, LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::ports::versions::{CheckError, CheckRun, StepRun};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::sharing::{FactoryPart, Outcome, SharedWish};
use yours_core::version::{Approval, Sharing, VersionRecord};
use yours_sharing::alike::Run;
use yours_sharing::approval::{Click, stands};
use yours_sharing::joins::{self, Joins};
use yours_sharing::shares::{Compared, Ports, Problem, Shares};
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{
    Visitor, built, epoch, extra, family, file, person, put, release, school_time, step, version,
    wish,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::sharing::FakeFactory;
use yours_testkit::system::{FakeClock, FakeIds};

/// Each wish and its author. The wish has a family of the same name.
pub const WISHES: [(&str, &str); 3] = [
    ("steps", "pupil-1"),
    ("plan", "pupil-2"),
    ("list", "pupil-3"),
];
pub const OWNER: &str = "teacher-1";
pub const OTHER_OWNER: &str = "teacher-2";

/// What a run of a check shows. Without a plan it passes.
#[derive(Debug, Clone)]
pub enum Shows {
    Passes,
    Fails,
    /// It ended before the last step.
    CutOff,
    Error(CheckError),
}

/// `(version, whose check)`.
type Pair = (VersionId, VersionId);

/// What the tests see of the worlds.
#[derive(Clone)]
struct Eyes {
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    plan: Arc<Mutex<BTreeMap<Pair, Vec<Shows>>>>,
    made: Arc<Mutex<Vec<Pair>>>,
}

impl Eyes {
    fn check(
        &self,
        check: &Check,
        of: Option<&FamilyId>,
        world: &TestWorld,
    ) -> Result<CheckRun, CheckError> {
        let app = run(self.ledger.machine(&world.app)).unwrap().unwrap();
        let Purpose::App(Serves::Shared { version: id }) = app.purpose else {
            panic!("the app machine serves {:?}", app.purpose);
        };
        assert_eq!(of, Some(&family(id.as_str())), "the code writes there");
        assert_eq!(world.beside, None);
        let its = World::Test(world.id.clone());
        let worlds = test_worlds(&self.ledger);
        assert_eq!(worlds, std::slice::from_ref(&its), "one at a time");
        assert_eq!(run(self.live.gate(&its)), Ok(Gate::Open));
        let scene = &check.scenes.as_slice()[0];
        let access = run(self.live.access(&its, &scene.person)).unwrap().unwrap();
        assert_eq!(*access.version(), AppVersion::Wish(id.clone()));
        // Somebody's real records are in the live database and in no copy of the test school.
        let real = extra("steps", "real");
        let found = run(self.live.record(&its, &person("pupil-1"), &real));
        assert_eq!(found, Ok(None), "this is a copy of the live database");

        let Step::Do(Action::Open(path)) = &scene.steps.as_slice()[0] else {
            panic!("the first step opens the page of the wish");
        };
        let check_of = version(path.as_str().trim_start_matches('/'));
        let pair = (id, check_of);
        self.made.lock().unwrap().push(pair.clone());
        let mut plan = self.plan.lock().unwrap();
        let next = plan.get_mut(&pair).filter(|all| !all.is_empty());
        match next.map_or(Shows::Passes, |all| all.remove(0)) {
            Shows::Passes => Ok(check_run(check, &[]).unwrap()),
            Shows::Fails => {
                let fails = [(1, 2, FailureReason::ExpectationFailed)];
                Ok(check_run(check, &fails).unwrap())
            }
            Shows::CutOff => {
                let steps = vec![StepRun::Passed];
                Ok(CheckRun { steps })
            }
            Shows::Error(error) => Err(error),
        }
    }
}

/// The test worlds that still have a machine.
pub fn test_worlds(ledger: &FakeLedger) -> Vec<World> {
    let machines = run(ledger.machines()).unwrap().into_iter();
    let there = machines.filter(|row| row.state != MachineState::Gone);
    let mut worlds: Vec<_> = there.map(|row| row.world).collect();
    worlds.retain(|world| *world != World::Live);
    worlds.sort();
    worlds.dedup();
    worlds
}

/// What stays when the program ends.
pub struct Stage {
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    pub clock: Arc<FakeClock>,
    pub is_slow: Arc<AtomicBool>,
    /// What the factory finds. Without an entry it passes.
    pub factory: Arc<Mutex<BTreeMap<FactoryPart, Option<Outcome>>>>,
    ids: Arc<FakeIds>,
    eyes: Eyes,
}

/// One run of the program.
pub struct Program {
    pub shares: Shares,
    /// Which database each world has. The next program begins without any.
    pub connections: Arc<FakeConnections>,
    pub places: Arc<Places>,
    pub factory: Arc<FakeFactory>,
    pub paper: Arc<Paper>,
}

/// A call that can be left in the middle.
pub struct Going<'a, T>(Pin<Box<dyn Future<Output = T> + 'a>>);

impl<'a, T> Going<'a, T> {
    pub fn new(call: impl Future<Output = T> + 'a) -> Self {
        Self(Box::pin(call))
    }

    /// Goes on until it is done, or until the program ends or waits: the fakes never wait.
    pub fn go_on(&mut self) -> Option<T> {
        let mut context = Context::from_waker(Waker::noop());
        match self.0.as_mut().poll(&mut context) {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        }
    }
}

pub fn hash(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

pub fn ids(wishes: &[&str]) -> Vec<VersionId> {
    wishes.iter().map(|id| version(id)).collect()
}

pub fn click(name: &str, build: &str) -> Click {
    Click {
        by: person(name),
        build: hash(build),
    }
}

/// Opens the page of the wish as its author, and expects it to be there.
fn check_of(id: &str, author: &str) -> Check {
    let steps = serde_json::json!([{ "open": format!("/{id}") }, { "expect_status": 200 }]);
    serde_json::from_value(serde_json::json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": author, "steps": steps }],
    }))
    .unwrap()
}

impl Stage {
    /// All three wishes are accepted, and their authors use them.
    pub fn new() -> Self {
        run(Self::build())
    }

    async fn build() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let image = ImageRef::new(format!("class-app@sha256:{}", "a".repeat(64))).unwrap();
        let app = AppSource::Image { reference: image };
        fleet
            .add_app(&app, Arc::new(PlainApp), Inside::default())
            .unwrap();
        let first = release("release-1");
        let school = fleet.capture_school(&first).await.unwrap();
        let base = fleet.build_base(&first, &app, &school).await.unwrap();
        let eyes = Eyes {
            ledger: ledger.clone(),
            live: live.clone(),
            plan: Arc::default(),
            made: Arc::default(),
        };
        let stage = Self {
            ledger,
            live,
            fleet,
            platform,
            clock,
            is_slow: Arc::default(),
            factory: Arc::default(),
            ids: Arc::default(),
            eyes,
        };
        for (id, author) in WISHES {
            let new = NewBuild {
                version: version(id),
                parent: base.clone(),
                files: vec![file(&format!("pages/{id}.php"), id)],
            };
            let clean_point = stage.fleet.publish(&new).await.unwrap();
            let mut row = built(id);
            row.author = person(author);
            let build = row.build.as_mut().unwrap();
            build.clean_point = clean_point;
            build.check = check_of(id, author).into();
            stage.ledger.save_version(&row).await.unwrap();
            stage.uses(author, id);
        }
        let visitor = Visitor::new("pupil-1").on("steps", "steps", epoch(2));
        let (visit, tick) = (visitor.arrive(), put("steps", "real", true.into()));
        let saved = stage.live.save(&visit, step(1), &tick, school_time());
        saved.await.unwrap();
        stage
    }

    pub fn uses(&self, name: &str, id: &str) {
        let to = match id {
            "main" => AppVersion::Main,
            id => wish(id),
        };
        let change = AccessChange::MoveTo(to);
        let live = &self.live;
        run(live.change_access(&World::Live, &person(name), &change, school_time())).unwrap();
    }

    pub fn program(&self, places: Places, trouble: Option<Trouble>) -> Program {
        let places = Arc::new(places);
        let paper = Arc::new(Paper::with(trouble));
        fn seam<T>(inner: Arc<T>, places: &Arc<Places>, paper: &Arc<Paper>) -> Arc<Seam<T>> {
            Arc::new(Seam {
                inner,
                places: places.clone(),
                paper: paper.clone(),
            })
        }
        let ledger = seam(self.ledger.clone(), &places, &paper);
        let log: Arc<dyn OperationLog> = ledger.clone();
        let eyes = self.eyes.clone();
        let runs = Runs {
            inner: FakeChecks::new(move |check, wish, world| eyes.check(check, wish, world)),
            clock: self.clock.clone(),
            is_slow: self.is_slow.clone(),
        };
        let (platform, live) = (self.platform.clone(), self.live.clone());
        let connections = Arc::new(FakeConnections::new(platform, live));
        let finds = self.factory.clone();
        let factory = Arc::new(FakeFactory::new(move |_, part| {
            let finds = finds.lock().unwrap();
            finds.get(&part).copied().unwrap_or(Some(Outcome::Passed))
        }));
        let ports = Ports {
            fleet: seam(self.fleet.clone(), &places, &paper),
            connections: seam(connections.clone(), &places, &paper),
            checks: seam(Arc::new(runs), &places, &paper),
            store: self.live.clone(),
            release: self.live.clone(),
            ledger,
            factory: seam(factory.clone(), &places, &paper),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            runner: Arc::new(Runner::new(log, places.clone())),
        };
        Program {
            shares: Shares::new(ports, vec![person(OWNER), person(OTHER_OWNER)]),
            connections,
            places,
            factory,
            paper,
        }
    }

    /// A program without trouble.
    pub fn start(&self) -> Program {
        self.program(Places::default(), None)
    }

    /// The part of a program that lets people join.
    pub fn joins(&self, places: &Arc<Places>, paper: &Arc<Paper>) -> Joins {
        Joins::new(self.for_people(places, paper))
    }

    /// What everything works with that people press themselves.
    pub fn for_people(&self, places: &Arc<Places>, paper: &Arc<Paper>) -> joins::Ports {
        fn seam<T>(inner: &Arc<T>, places: &Arc<Places>, paper: &Arc<Paper>) -> Arc<Seam<T>> {
            Arc::new(Seam {
                inner: inner.clone(),
                places: places.clone(),
                paper: paper.clone(),
            })
        }
        joins::Ports {
            store: seam(&self.live, places, paper),
            release: seam(&self.live, places, paper),
            ledger: seam(&self.ledger, places, paper),
            clock: self.clock.clone(),
        }
    }

    pub fn access(&self, name: &str) -> PersonAccess {
        run(self.live.access(&World::Live, &person(name)))
            .unwrap()
            .unwrap()
    }

    /// The machine that the router chooses for this person at this address, by the rules of `choice`.
    pub fn machine_of(&self, address: Address, name: &str) -> MachineRecord {
        let row = self.access(name);
        let Ok(Wanted::Version(wanted)) = wanted(address, &row, self.clock.now()) else {
            panic!("{name} has no version at {address:?}: {row:?}");
        };
        let row = self.row(wanted.version.as_str());
        let build = row.build.unwrap().hash;
        let approval = run(self.ledger.approval(&build)).unwrap();
        let covers = approval.is_some_and(|approval| approval.covers(&build));
        let is_shared = row.sharing == Sharing::Shared && covers;
        let facts = VersionFacts {
            is_shared,
            cannot_start: false,
        };
        let live = release("release-1");
        let to = wanted.destination(&person(name), facts, &live);
        let lease = run(self.fleet.lease(&World::Live, &to.serves)).unwrap();
        let machine = lease.machine().clone();
        lease.finish();
        run(self.ledger.machine(&machine)).unwrap().unwrap()
    }

    /// A new program goes on until nothing is left to do.
    pub fn repair(&self) -> Program {
        let program = self.start();
        for _ in 0..3 {
            assert_eq!(run(program.shares.tidy()), Ok(()));
        }
        assert_eq!(run(self.ledger.open_operations()), Ok(vec![]));
        assert_eq!(test_worlds(&self.ledger), []);
        program
    }

    /// The next runs of this version against this check show this, one after the other.
    pub fn shows(&self, version_id: &str, check: &str, what: &[Shows]) {
        let pair = (version(version_id), version(check));
        self.eyes.plan.lock().unwrap().insert(pair, what.to_vec());
    }

    /// Every run that was made, in order.
    pub fn made(&self) -> Vec<(VersionId, VersionId)> {
        self.eyes.made.lock().unwrap().clone()
    }

    pub fn compare(&self, wishes: &[&str]) -> Result<Compared, Problem> {
        let program = self.start();
        run(program.shares.compare(&person(OWNER), &ids(wishes)))
    }

    /// "steps" was picked and passed the factory.
    pub fn waiting() -> Self {
        let stage = Self::new();
        stage.compare(&["steps", "plan", "list"]).unwrap();
        run(stage.start().shares.tidy()).unwrap();
        assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner);
        stage
    }

    /// The owner approved it, and its machine runs.
    pub fn shared() -> Self {
        let stage = Self::waiting();
        let program = stage.start();
        let (yes, steps) = (click(OWNER, "steps"), family("steps"));
        assert_eq!(run(program.shares.approve(&yes, &steps)), Ok(()));
        let id = version("steps");
        let serves = Serves::Shared { version: id };
        drop(run(stage.fleet.lease(&World::Live, &serves)).unwrap());
        assert!(stage.has_shared_machine("steps"));
        stage
    }

    pub fn clock_seconds(&self) -> u64 {
        self.clock.now().seconds()
    }

    pub fn row(&self, id: &str) -> VersionRecord {
        run(self.ledger.version(&version(id))).unwrap().unwrap()
    }

    pub fn change(&self, id: &str, change: impl FnOnce(&mut VersionRecord)) {
        let mut row = self.row(id);
        change(&mut row);
        run(self.ledger.save_version(&row)).unwrap();
    }

    /// As it is in the row.
    pub fn sharing(&self, id: &str) -> Sharing {
        self.row(id).sharing
    }

    pub fn wish(&self, id: &str) -> Option<SharedWish> {
        run(self.ledger.shared_wish(&family(id))).unwrap()
    }

    pub fn approval(&self, build: &str) -> Option<Approval> {
        run(self.ledger.approval(&hash(build))).unwrap()
    }

    /// Would the router send people to a shared machine?
    pub fn is_shared(&self, id: &str) -> bool {
        let row = self.row(id);
        stands(&row, self.approval(id).as_ref()) == Sharing::Shared
    }

    pub fn has_shared_machine(&self, id: &str) -> bool {
        let version = version(id);
        let its = Purpose::App(Serves::Shared { version });
        let machines = run(self.ledger.machines()).unwrap();
        machines.iter().any(|row| {
            row.world == World::Live && row.purpose == its && row.state != MachineState::Gone
        })
    }
}

/// The run of this version against this check.
pub fn one_run(id: &str, check: &str, round: u8) -> Run {
    Run {
        version: version(id),
        check_of: version(check),
        family: family(id),
        round,
    }
}
