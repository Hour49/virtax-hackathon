//! A live school, and the programs that take copies of it.

use crate::outside::{FakeSchools, Limit, OddFleet, Oddity, Pages, Seam, State};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{OperationId, PointId, TestWorldId, UpdateId};
use yours_core::operation::{Operation, OperationState, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, DataError, Gate, LiveStore, ReleaseState, Saved};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Points, Which};
use yours_core::serves::{Serves, World};
use yours_testkit::build::{
    Visitor, extra, main_app, operation, person, put, release, school_time, step, update, wish,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_updates::copy::{Copier, KIND, Parts, Recovered, Taken};
use yours_updates::pause::OnePause;

/// What stays when the program ends.
pub struct Stage {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub database: Arc<FakeDatabase>,
    pub fleet: Arc<FakeFleet>,
    pub strange: Oddity,
    /// The clean point of the main app of `release-1`.
    pub app: PointId,
    /// Everything on the platform before the first copy.
    pub before: BTreeSet<String>,
}

/// One run of the program.
pub struct Program {
    pub copier: Copier,
    pub one_pause: OnePause,
    pub places: Arc<Places>,
    pub connections: Arc<FakeConnections>,
    pub pages: Arc<Pages>,
}

pub fn the_update() -> UpdateId {
    update("update-1")
}

pub fn app(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

pub fn serves() -> Serves {
    main_app("release-1")
}

impl Stage {
    pub fn new() -> Self {
        run(Self::build())
    }

    async fn build() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock)
            .with_live(live.clone())
            .with_database(database.clone());
        for letter in ["a", "b"] {
            let inside = Inside::default();
            fleet
                .add_app(&app(letter), Arc::new(PlainApp), inside)
                .unwrap();
        }
        let first = release("release-1");
        let school = fleet.capture_school(&first).await.unwrap();
        let point = fleet.build_base(&first, &app("a"), &school).await.unwrap();
        let stage = Self {
            before: platform.everything().into_iter().collect(),
            platform,
            ledger,
            live,
            database,
            fleet: Arc::new(fleet),
            strange: Oddity::default(),
            app: point,
        };
        let uses = AccessChange::MoveTo(wish("steps"));
        let (world, who) = (World::Live, person("pupil-1"));
        let moved = stage.live.change_access(&world, &who, &uses, school_time());
        moved.await.unwrap();
        stage.save("kept").unwrap();
        stage
    }

    pub fn start(&self, places: Places) -> Program {
        let places = Arc::new(places);
        fn seam<T>(places: &Arc<Places>, inner: Arc<T>) -> Arc<Seam<T>> {
            let places = places.clone();
            Arc::new(Seam { inner, places })
        }
        let connections = FakeConnections::new(self.platform.clone(), self.live.clone());
        let connections = Arc::new(connections);
        let live = run(self.database.machine()).unwrap();
        connections.starts_with(World::Live, live);
        let pages = Arc::new(Pages::new(self.live.clone()));
        let state = State {
            live: self.live.clone(),
            pages: pages.clone(),
            connections: connections.clone(),
        };
        let fleet = OddFleet {
            fleet: self.fleet.clone(),
            live: self.live.clone(),
            database: self.database.clone(),
            strange: self.strange.clone(),
        };
        let one_pause = OnePause::default();
        let copier = Copier::new(Parts {
            runner: Arc::new(Runner::new(self.ledger.clone(), places.clone())),
            ledger: self.ledger.clone(),
            release: seam(&places, Arc::new(state)),
            pages: seam(&places, pages.clone()),
            points: seam(&places, self.database.clone()),
            database: seam(&places, self.database.clone()),
            fleet: seam(&places, Arc::new(fleet)),
            connections: seam(&places, connections.clone()),
            schools: seam(
                &places,
                Arc::new(FakeSchools(self.platform.clone(), self.database.clone())),
            ),
            limit: Arc::new(Limit(places.clone())),
            one_pause: one_pause.clone(),
        });
        Program {
            copier,
            one_pause,
            places,
            connections,
            pages,
        }
    }

    /// Starts the program again and again until nothing is cut off any more.
    pub fn repair(&self) -> Program {
        for _ in 0..4 {
            let program = self.start(Places::default());
            match run(program.copier.recover()) {
                Ok(Recovered::NotOver { .. }) | Err(_) => {}
                Ok(Recovered::Nothing | Recovered::Ended) => return program,
            }
        }
        panic!("the repair does not end");
    }

    /// "pupil-1" saves this once.
    pub fn save(&self, key: &str) -> Result<Saved, DataError> {
        self.save_in(&World::Live, key)
    }

    pub fn save_in(&self, world: &World, key: &str) -> Result<Saved, DataError> {
        let write = put("steps", key, serde_json::json!(key));
        let access = run(self.live.access(world, &person("pupil-1"))).unwrap();
        let who = Visitor::new("pupil-1").on("steps", "steps", access.unwrap().epoch());
        let who = who.sends(key).in_world(world);
        run(self.live.save(&who.arrive(), step(1), &write, who.now))
    }

    pub fn has(&self, world: &World, key: &str) -> bool {
        let (who, record) = (person("pupil-1"), extra("steps", key));
        run(self.live.record(world, &who, &record))
            .unwrap()
            .is_some()
    }

    pub fn gate(&self) -> Gate {
        run(self.live.gate(&World::Live)).unwrap()
    }

    pub fn left(&self) -> BTreeSet<String> {
        let now: BTreeSet<_> = self.platform.everything().into_iter().collect();
        assert!(now.is_superset(&self.before), "something live is gone");
        now.difference(&self.before).cloned().collect()
    }

    /// The points that a copy made.
    pub fn copies(&self) -> usize {
        let points = run(Points::list(&*self.platform, &Which::AllOurs)).unwrap();
        let made_by = points.into_iter().filter_map(|point| point.tag);
        let is_copy = |id: &OperationId| {
            let plan = run(self.ledger.operation(id)).unwrap();
            plan.is_some_and(|plan| plan.kind == KIND)
        };
        made_by.filter(|tag| is_copy(&tag.operation)).count()
    }

    pub fn is_open(&self, id: &str, kind: &str) -> Operation {
        let plan = Operation {
            id: operation(id),
            kind: kind.to_owned(),
            input: serde_json::json!({}),
            steps: vec![],
            state: OperationState::Open,
        };
        run(self.ledger.add_operation(&plan)).unwrap();
        plan
    }

    /// What has to hold when no copy is running: people can save, and nothing is half done.
    pub fn check(&self, program: &Program) {
        assert_eq!(self.gate(), Gate::Open, "the pause never ends");
        assert!(!program.pages.gate.holds_saves(), "saves are held for ever");
        assert_eq!(*program.pages.refused.lock().unwrap(), [""; 0]);
        assert!(self.has(&World::Live, "kept"));
        self.save("after").unwrap();
        assert_eq!(run(self.ledger.open_operations()).unwrap(), vec![]);
        assert!(
            program.one_pause.take().is_some(),
            "the pause is still taken"
        );
        assert_eq!(self.database.times_back(), 0);
    }

    /// The point holds what was saved before the pause, and nothing from after it.
    pub fn check_point(&self, point: &PointId) {
        let rows = self
            .database
            .rows(point)
            .expect("nobody waited until it was ready");
        assert_eq!(rows.gate(), Gate::Closed, "saves could get into it");
        let world = World::Test(TestWorldId::new("a-look").unwrap());
        self.live.start_from(&rows, world.clone());
        assert!(self.has(&world, "kept"), "a save from before is missing");
        assert!(!self.has(&world, "after"), "a save from after is in it");
        assert_eq!(self.copies(), 1);
    }

    pub fn takes(&self, program: &Program) -> PointId {
        match run(program.copier.take(&the_update(), &operation("copy-1"))) {
            Ok(Taken::Point(point)) => point,
            other => panic!("{other:?}"),
        }
    }

    pub fn base(&self) -> Option<PointId> {
        let base = run(self.ledger.base(&release("release-2"))).unwrap();
        base.map(|base| base.school)
    }
}
