//! A school in the middle of an update that is ready to switch, and the programs that work on it.
//!
//! The old release has four wishes. "steps" was built again. "notes" was not, and its old version is
//! safe with the new data. "dark" was not either, and is unsafe. "draft" is only being tried.

use crate::outside::{LetIn, Limit, Pages, Seam, State, Strange};
use std::collections::{BTreeMap, BTreeSet};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::access::PersonAccess;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{BuildHash, Hash, PersonId};
use yours_core::machine::{MachineState, Purpose};
use yours_core::operation::{RunError, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, LiveStore, ReleaseState, Saved,
};
use yours_core::ports::platform::{Points, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{
    Candidate, OldVersionSafety, OldVersionTest, Part, TestedVersion, Tries, Try, UpdateRecord,
    UpdateState, Verdict, WishState,
};
use yours_testkit::build::{
    Visitor, built, extra, file, main_app, operation, person, put, release, school_time, step,
    update, version, wish,
};
use yours_testkit::fleet::{FakeFleet, private};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeOpenYeses;
use yours_updates::pause::OnePause;
use yours_updates::plan::{InUse, Versions, new_update};
use yours_updates::switch::{Ended, Order, Parts, SwitchFailed, Switcher};

pub const SWITCH: &str = "the-switch";

/// Who uses what before the switch, and where they belong after it. Everybody else is on the main
/// app and stays there.
pub const PEOPLE: [(&str, &str, &str); 5] = [
    ("pupil-1", "steps", "steps-2"),
    // Joined after the tests, so nobody knows if the new version finds their records.
    ("pupil-2", "steps", "main"),
    ("pupil-3", "notes", "notes"),
    ("pupil-4", "dark", "main"),
    // Is trying "draft".
    ("pupil-5", "main", "main"),
];

type Access = BTreeMap<PersonId, PersonAccess>;

/// What stays when the program ends.
pub struct Stage {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub fleet: Arc<FakeFleet>,
    pub database: Arc<FakeDatabase>,
    pub yeses: Arc<FakeOpenYeses>,
    pub strange: Arc<Mutex<Option<Strange>>>,
    pub order: Order,
    pub before: Access,
}

/// One run of the program.
pub struct Program {
    pub switcher: Switcher,
    pub one_pause: OnePause,
    pub pages: Arc<Pages>,
    pub places: Arc<Places>,
}

/// A call that can be left in the middle.
pub struct Going<'a, T>(Pin<Box<dyn Future<Output = T> + 'a>>);

impl<'a, T> Going<'a, T> {
    pub fn new(call: impl Future<Output = T> + 'a) -> Self {
        Self(Box::pin(call))
    }

    /// Goes on until it is done, or until it waits for something: the fakes never wait.
    pub fn go_on(&mut self) -> Option<T> {
        match self
            .0
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        }
    }
}

fn build(id: &str) -> BuildHash {
    BuildHash(Hash::of(id.as_bytes()))
}

fn app(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

fn migrations() -> Vec<Migration> {
    let all = ["due-times", "teacher-only"].map(|id| {
        let sha256 = Hash::of(id.as_bytes());
        let path = "migrations/001.sql";
        serde_json::from_value(serde_json::json!({ "id": id, "path": path, "sha256": sha256 }))
    });
    all.into_iter().map(Result::unwrap).collect()
}

fn uses(id: &str) -> AppVersion {
    if id == "main" {
        AppVersion::Main
    } else {
        wish(id)
    }
}

/// The last try of a version, and whether its old build is safe.
fn tested(id: &str, own_check: Verdict, old: Option<OldVersionSafety>) -> TestedVersion {
    let new = format!("{id}-2");
    let mut found: BTreeMap<_, _> = [Part::OwnerChecks, Part::Comparison]
        .map(|part| (part, Verdict::Passed))
        .into();
    found.insert(Part::OwnCheck, own_check);
    let tester = PEOPLE.iter().find(|(_, uses, _)| *uses == id).unwrap().0;
    TestedVersion {
        tries: Some(Tries {
            parent: None,
            number: 3,
            last: Try::Built(Candidate {
                version: version(&new),
                build: build(&new),
                how: None,
                found,
                records_of: [(person(tester), Verdict::Passed)].into(),
                had_in_the_copy: [].into(),
                owner: None,
                not_seen: Default::default(),
            }),
        }),
        old_version: old.map(|safety| OldVersionTest {
            build: build(id),
            safety,
        }),
        ..TestedVersion::default()
    }
}

fn versions() -> Versions {
    let all = ["steps", "notes", "dark"].map(|id| {
        let people = PEOPLE.iter().filter(|(_, uses, _)| *uses == id);
        let info = InUse {
            parent: AppVersion::Main,
            build: build(id),
            // As it was when the tests ran: "pupil-2" was not there yet.
            people: people.take(1).map(|(name, ..)| person(name)).collect(),
        };
        (version(id), info)
    });
    Versions::new(all.into()).unwrap()
}

fn ready() -> UpdateRecord {
    let failed = |id, safety| (version(id), tested(id, Verdict::Failed, Some(safety)));
    UpdateRecord {
        state: UpdateState::Ready,
        versions: [
            (version("steps"), tested("steps", Verdict::Passed, None)),
            failed("notes", OldVersionSafety::Safe),
            failed("dark", OldVersionSafety::Unsafe),
        ]
        .into(),
        ..new_update(
            update("update-1"),
            release("release-1"),
            release("release-2"),
        )
    }
}

impl Stage {
    pub fn new() -> Self {
        run(Self::build())
    }

    async fn build() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock);
        let mut points = Vec::new();
        for (id, letter) in [("release-1", "a"), ("release-2", "b")] {
            let (app, release) = (app(letter), release(id));
            let inside = Inside::default();
            fleet.add_app(&app, Arc::new(PlainApp), inside).unwrap();
            let school = fleet.capture_school(&release).await.unwrap();
            points.push(fleet.build_base(&release, &app, &school).await.unwrap());
        }
        for (id, parent) in [
            ("steps", &points[0]),
            ("notes", &points[0]),
            ("dark", &points[0]),
            ("draft", &points[0]),
            ("steps-2", &points[1]),
        ] {
            let build = NewBuild {
                version: version(id),
                parent: parent.clone(),
                files: vec![file("pages/wish.php", id)],
            };
            fleet.publish(&build).await.unwrap();
        }
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = database.unwrap();
        let mut draft = built("draft");
        draft.author = person("pupil-5");
        draft.state = WishState::Trying;
        ledger.save_version(&draft).await.unwrap();
        let stage = Self {
            yeses: Arc::new(FakeOpenYeses::new(live.clone(), ledger.clone())),
            platform,
            ledger,
            live,
            fleet: Arc::new(fleet),
            database: Arc::new(database),
            strange: Arc::default(),
            order: Order {
                update: update("update-1"),
                operation: operation(SWITCH),
                versions: versions(),
                migrations: migrations(),
            },
            before: Access::new(),
        };
        stage.ledger.save_update(&ready()).await.unwrap();
        stage.people_come().await;
        Self {
            before: stage.access(),
            ..stage
        }
    }

    async fn people_come(&self) {
        for (name, id, _) in PEOPLE {
            if id != "main" {
                self.change(name, AccessChange::MoveTo(wish(id))).unwrap();
            }
        }
        let until = school_time().plus(3600);
        let version = version("draft");
        self.change(
            "pupil-5",
            AccessChange::StartTrial {
                version,
                until,
                copies: None,
            },
        )
        .unwrap();
        self.lease(&main_app("release-1")).await;
        for (id, access) in self.access() {
            if let AppVersion::Wish(version) = access.version() {
                self.lease(&private(version, &id, access.epoch())).await;
            }
            if let Some(trial) = access.stored_trial() {
                self.lease(&private(&trial.version, &id, trial.epoch)).await;
            }
        }
        assert_eq!(self.saves("pupil-1", "kept"), Ok(()));
    }

    async fn lease(&self, serves: &Serves) {
        drop(self.fleet.lease(&World::Live, serves).await.unwrap());
    }

    pub fn change(&self, name: &str, change: AccessChange) -> Result<PersonAccess, ChangeError> {
        let (world, person) = (World::Live, person(name));
        run(self
            .live
            .change_access(&world, &person, &change, school_time()))
    }

    pub fn access(&self) -> Access {
        run(self.live.everyone(&World::Live))
            .unwrap()
            .into_iter()
            .collect()
    }

    /// A page that this person opens now. The form is the name of what it saves.
    pub fn visitor(&self, name: &str, form: &str) -> Visitor {
        let access = self.access()[&person(name)].clone();
        let live = run(self.live.live(&World::Live)).unwrap();
        let mut visitor = Visitor::new(name).sends(form);
        visitor.release = live.release;
        visitor.epoch = access.epoch();
        match access.version() {
            AppVersion::Main => visitor,
            // A rebuilt version has the same wish.
            AppVersion::Wish(id) => {
                let family = id.as_str().trim_end_matches("-2");
                visitor.on(id.as_str(), family, access.epoch())
            }
        }
    }

    pub fn save(&self, who: &Visitor, key: &str) -> Result<Saved, DataError> {
        let write = put("steps", key, serde_json::json!(key));
        run(self.live.save(&who.arrive(), step(1), &write, who.now))
    }

    fn saves(&self, name: &str, key: &str) -> Result<(), DataError> {
        self.save(&self.visitor(name, key), key).map(|_| ())
    }

    pub fn has(&self, name: &str, key: &str) -> bool {
        let (person, record) = (person(name), extra("steps", key));
        let found = self.live.record(&World::Live, &person, &record);
        // A plain read. Whoever asks first makes sure that nothing is on its way any more.
        run(found).unwrap().is_some()
    }

    /// The program that is running when the switch begins.
    pub fn program(&self, places: Places) -> Program {
        self.start(places, FakeGate::default())
    }

    /// The program after a restart: its gate for pages is closed.
    pub fn restart(&self, places: Places) -> Program {
        let gate = FakeGate::default();
        run(gate.close());
        self.start(places, gate)
    }

    fn start(&self, places: Places, gate: FakeGate) -> Program {
        let places = Arc::new(places);
        let pages = Arc::new(Pages {
            gate,
            live: self.live.clone(),
            let_in: Mutex::default(),
        });
        let database = Arc::new(Seam {
            inner: self.database.clone(),
            places: places.clone(),
        });
        let log: Arc<dyn OperationLog> = self.ledger.clone();
        let state = State {
            live: self.live.clone(),
            database: self.database.clone(),
            strange: self.strange.clone(),
        };
        let one_pause = OnePause::default();
        let switcher = Switcher::new(Parts {
            runner: Arc::new(Runner::new(log, places.clone())),
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: Arc::new(Seam {
                inner: Arc::new(state),
                places: places.clone(),
            }),
            pages: Arc::new(Seam {
                inner: pages.clone(),
                places: places.clone(),
            }),
            points: database.clone(),
            database,
            fleet: Arc::new(Seam {
                inner: self.fleet.clone(),
                places: places.clone(),
            }),
            yeses: Arc::new(Seam {
                inner: self.yeses.clone(),
                places: places.clone(),
            }),
            limit: Arc::new(Limit(places.clone())),
            one_pause: one_pause.clone(),
        });
        Program {
            switcher,
            one_pause,
            pages,
            places,
        }
    }

    /// Starts the program again and again until it says that the switch is over.
    pub fn repair(&self) -> Program {
        for _ in 0..4 {
            let program = self.restart(Places::default());
            match run(program.switcher.recover()) {
                Ok(Some(Ended::NotOver { .. })) | Err(_) => {}
                Ok(None | Some(Ended::NewRelease | Ended::OldRelease { .. })) => return program,
                Ok(Some(ended @ Ended::PutOff { .. })) => panic!("a repair says {ended:?}"),
            }
        }
        panic!("the repair does not end");
    }

    pub fn record(&self) -> UpdateRecord {
        run(self.ledger.update(&update("update-1")))
            .unwrap()
            .unwrap()
    }

    /// The new release, if the switch happened.
    pub fn is_switched(&self) -> bool {
        let live = run(self.live.live(&World::Live)).unwrap();
        let ours = live.last_switch == Some(operation(SWITCH));
        let expected = if ours { "release-2" } else { "release-1" };
        assert_eq!(live.release, release(expected));
        ours
    }

    /// The app machines of the live world that are not gone.
    pub fn machines(&self) -> Vec<Serves> {
        let rows = run(self.ledger.machines()).unwrap().into_iter();
        let there = rows.filter(|row| row.state != MachineState::Gone && row.world == World::Live);
        let apps = there.filter_map(|row| match row.purpose {
            Purpose::App(serves) => Some(serves),
            Purpose::Database | Purpose::Workspace { .. } => None,
        });
        apps.collect()
    }

    pub fn ways_back(&self) -> usize {
        let ours = run(Points::list(&*self.platform, &Which::AllOurs)).unwrap();
        let its = |tag: Option<Tag>| tag.is_some_and(|tag| tag.operation == operation(SWITCH));
        ours.into_iter()
            .filter(|point| its(point.tag.clone()))
            .count()
    }

    pub fn times_back(&self) -> usize {
        self.database.times_back()
    }

    /// Everything that has to hold when the switch is over, one way or the other. The answer is
    /// `true` for the new release.
    pub fn check(&self, program: &Program) -> bool {
        let switched = self.is_switched();
        let world = World::Live;

        let access = self.access();
        for (id, before) in &self.before {
            let row = PEOPLE.iter().find(|(name, ..)| person(name) == *id);
            let to = uses(row.map_or("main", |(.., to)| to));
            let expected = if switched {
                before.move_to(to).unwrap()
            } else {
                before.clone()
            };
            assert_eq!(access[id], expected, "{id}");
        }
        assert_eq!(access.len(), self.before.len());

        let changes = self.live.migrations(&world).unwrap();
        let all: Vec<_> = migrations().into_iter().map(|one| one.id).collect();
        assert_eq!(changes, if switched { all } else { vec![] });

        assert!(
            !self.database.stands_still(),
            "nothing in the live database runs"
        );
        assert!(!program.pages.gate.is_closed(), "pages wait for ever");
        assert_eq!(run(self.live.gate(&world)), Ok(Gate::Open));
        for let_in in program.pages.let_in.lock().unwrap().iter() {
            let release = release(if switched { "release-2" } else { "release-1" });
            let saves = Gate::Open;
            assert_eq!(*let_in, LetIn { release, saves });
        }

        assert!(self.has("pupil-1", "kept"), "a save is lost");
        assert_eq!(self.saves("pupil-1", "after"), Ok(()));

        let record = self.record();
        // The program ended before the update knew of the switch. It can be tried again.
        if record.state != UpdateState::Ready || record.switch.is_some() || switched {
            let state = if switched {
                UpdateState::Done
            } else {
                UpdateState::Stopped
            };
            assert_eq!(record.state, state);
            assert_eq!(record.switch, Some(operation(SWITCH)));
        }
        assert_eq!(run(self.ledger.open_operations()).unwrap(), vec![]);
        assert_eq!(self.ways_back(), 0, "the point is still there");
        self.check_machines(switched);
        switched
    }

    fn check_machines(&self, switched: bool) {
        let machines: BTreeSet<_> = self.machines().into_iter().collect();
        let old: Vec<Serves> = self
            .before
            .iter()
            .flat_map(|(id, access)| {
                let trial = access.stored_trial();
                let trial = trial.map(|trial| private(&trial.version, id, trial.epoch));
                let own = match access.version() {
                    AppVersion::Main => None,
                    AppVersion::Wish(version) => Some(private(version, id, access.epoch())),
                };
                own.into_iter().chain(trial)
            })
            .chain([main_app("release-1")])
            .collect();
        for serves in &old {
            assert_eq!(machines.contains(serves), !switched, "{serves:?}");
        }
        let base = run(self.ledger.base(&release("release-1"))).unwrap();
        assert_eq!(base.is_some(), !switched, "the base of the old release");
        // It is made ready before the switch. If there is none, the run of the update removes it when it
        // clears up, because the switch can be tried again (`tests/run`).
        let is_new = machines.contains(&main_app("release-2"));
        assert!(is_new || !switched, "there is no app to go to");
    }
}

/// How a switch in one program ended. `None`: the program ended first.
pub fn outcome(answer: Option<Result<Ended, SwitchFailed>>) -> Option<Ended> {
    match answer {
        None | Some(Err(SwitchFailed::Run(RunError::Stopped))) => None,
        Some(Ok(ended)) => Some(ended),
        Some(Err(error)) => panic!("{error}"),
    }
}
