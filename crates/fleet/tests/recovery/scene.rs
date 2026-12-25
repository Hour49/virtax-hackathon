//! The live database, a recovery on top of the stage, and short ways to make a mess.

use crate::stage::{Stage, app, fork_of, settle};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, OperationId, PointId};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepError, StepState};
use yours_core::ports::fleet::{Fleet, MadeFor, Retire, SecondApp, WorldCopy};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{
    Disks, Machines, Networks, PlatformError, Points, Seen, Tag, Which,
};
use yours_core::serves::Serves;
use yours_fleet::machines::Settings;
use yours_fleet::recover::{Pass, Recovery, Thing};
use yours_testkit::build::{epoch, main_app, operation, person, release, version};
use yours_testkit::guest::{Inside, PlainApp};

/// Says which machine it is, or gives no answer.
pub struct Live(pub Mutex<Option<MachineId>>);

impl LiveDatabase for Live {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        Box::pin(async {
            let known = self.0.lock().unwrap().clone();
            known.ok_or_else(|| PlatformError::Unknown {
                why: "a planned lost answer".to_owned(),
            })
        })
    }

    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        unreachable!("the recovery never stops the live database")
    }

    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        unreachable!("the recovery never stops the live database")
    }

    fn go_back<'a>(&'a self, _: &'a PointId, _: &'a Tag) -> Answer<'a, (), StepError> {
        unreachable!("the recovery never goes back")
    }
}

/// The parts of one machine that was made without the fleet.
#[derive(Debug, Clone)]
pub struct Set {
    pub machine: MachineId,
    pub things: BTreeSet<Thing>,
}

pub struct Scene {
    pub stage: Stage,
    pub live: Arc<Live>,
    pub database: Set,
    pub recovery: Arc<Recovery>,
}

impl Scene {
    /// `release-1` and `steps` are built. The live database runs, with a point. The operation that made
    /// it is not in the ledger.
    pub async fn new() -> Self {
        Self::on(Stage::new().await).await
    }

    pub async fn on(stage: Stage) -> Self {
        let database = set(&stage, "the-live-database").await;
        let live = Some(database.machine.clone());
        Self::with(stage, database, Arc::new(Live(Mutex::new(live))))
    }

    fn with(stage: Stage, database: Set, live: Arc<Live>) -> Self {
        let recovery = Recovery::new((*stage.fleet).clone(), live.clone());
        Self {
            recovery: Arc::new(recovery),
            stage,
            live,
            database,
        }
    }

    /// Call it outside of the runtime, as `Stage::restart`.
    pub fn restart(&self) -> Self {
        let (database, live) = (self.database.clone(), self.live.clone());
        Self::with(self.stage.restart(), database, live)
    }

    /// A pass in which everything was looked at.
    pub async fn pass(&self) -> Pass {
        self.pass_after("a pass").await
    }

    pub async fn pass_after(&self, when: &str) -> Pass {
        let pass = self.recovery.pass().await;
        assert_eq!(pass.not_done, [], "{when}");
        pass
    }

    /// virtax and the ledger say the same: each thing of ours has a row that names it, or is of the
    /// live database, and the other way round. Nothing is on its way any more.
    pub async fn assert_same(&self, when: &str) {
        let ledger = &self.stage.ledger;
        let open = ledger.open_operations().await.unwrap();
        assert_eq!(open, [], "{when}");
        let mut known = self.database.things.clone();
        for row in self.stage.rows().await {
            known.insert(Thing::Machine(row.id));
            known.insert(Thing::Disk(row.disk));
            known.insert(Thing::Network(row.network));
        }
        for base in ledger.bases().await.unwrap() {
            known.extend([base.point, base.school].map(Thing::Point));
        }
        for version in ledger.versions().await.unwrap() {
            known.extend(version.build.map(|build| Thing::Point(build.clean_point)));
        }
        // Whoever makes a school or a copy looks after it.
        for point in points(&self.stage).await {
            let tag = point.tag.unwrap();
            let made_by = ledger.operation(&tag.operation).await.unwrap();
            if made_by.is_some_and(|one| !one.kind.starts_with("fleet/")) {
                known.insert(Thing::Point(point.id));
            }
        }
        assert_eq!(things(&self.stage).await, known, "{when}");
    }

    /// The next request gets a machine.
    pub async fn assert_works(&self) {
        self.stage.visit(&fork_of("dora")).await.unwrap();
        self.stage.assert_clean();
    }
}

async fn points(stage: &Stage) -> Vec<Seen<PointId>> {
    let points = Points::list(&*stage.platform, &Which::AllOurs).await;
    points.unwrap()
}

/// Everything with our mark that a list shows now.
pub async fn things(stage: &Stage) -> BTreeSet<Thing> {
    listed(stage, |_| true).await
}

/// Everything that carries the label of this operation.
pub async fn made_by(stage: &Stage, id: &str) -> BTreeSet<Thing> {
    let id = operation(id);
    listed(stage, |tag| {
        tag.is_some_and(|tag: &Tag| tag.operation == id)
    })
    .await
}

async fn listed(stage: &Stage, fits: impl Fn(Option<&Tag>) -> bool) -> BTreeSet<Thing> {
    fn all<Id>(
        seen: Result<Vec<Seen<Id>>, PlatformError>,
        fits: &impl Fn(Option<&Tag>) -> bool,
        thing: fn(Id) -> Thing,
    ) -> Vec<Thing> {
        let seen = seen.unwrap().into_iter();
        let seen = seen.filter(|one| fits(one.tag.as_ref()));
        seen.map(|one| thing(one.id)).collect()
    }
    let (platform, ours) = (&*stage.platform, &Which::AllOurs);
    let machines = all(Machines::list(platform, ours).await, &fits, Thing::Machine);
    let disks = all(Disks::list(platform, ours).await, &fits, Thing::Disk);
    let networks = all(Networks::list(platform, ours).await, &fits, Thing::Network);
    let points = all(Points::list(platform, ours).await, &fits, Thing::Point);
    [machines, disks, networks, points]
        .into_iter()
        .flatten()
        .collect()
}

/// A machine with its disk, its network and a point, all with the label of this operation. The ledger
/// does not hear of it.
pub async fn set(stage: &Stage, id: &str) -> Set {
    let platform = &*stage.platform;
    let reference = ImageRef::new(format!("database@sha256:{}", "d".repeat(64))).unwrap();
    platform.add_image(&reference, Arc::new(PlainApp), Inside::default());
    let tag = |step| Tag {
        operation: operation(id),
        step,
    };
    let network = Networks::create(platform, &tag(0)).await.unwrap();
    let size = Settings::default().app;
    let machine = Machines::create(platform, &reference, size, &network, &tag(1)).await;
    let machine = machine.unwrap();
    platform.arrived(&machine).await.unwrap();
    let point = platform.capture(&machine, &tag(2)).await.unwrap();
    platform.ready(&point).await.unwrap();
    let disk = platform.disk(&machine).unwrap();
    let things = [
        Thing::Machine(machine.clone()),
        Thing::Disk(disk),
        Thing::Network(network),
        Thing::Point(point),
    ];
    Set {
        machine,
        things: things.into(),
    }
}

pub fn without_points(things: &BTreeSet<Thing>) -> BTreeSet<Thing> {
    let things = things.iter().cloned();
    things
        .filter(|one| !matches!(one, Thing::Point(_)))
        .collect()
}

/// The ledger has an operation with this ID, in this state. `made` is the result of its one step.
pub async fn add_operation(
    stage: &Stage,
    id: &str,
    kind: &str,
    state: OperationState,
    made: Option<&PointId>,
) {
    let step = made.map(|point| PlannedStep {
        name: "point".to_owned(),
        state: StepState::Done(point.as_str().into()),
    });
    let operation = Operation {
        id: operation(id),
        kind: kind.to_owned(),
        input: serde_json::Value::Null,
        steps: step.into_iter().collect(),
        state,
    };
    stage.ledger.add_operation(&operation).await.unwrap();
}

pub async fn operation_of(stage: &Stage, machine: &MachineId) -> OperationId {
    stage.row(machine).await.operation
}

/// What the fleet does. `prepare` makes what `run` needs, and `run` may be cut off at any place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Start,
    Wake,
    PutToSleep,
    RemoveIdle,
    Workspace,
    Publish,
    BuildBase,
    CopyWorld,
    /// With two app machines.
    CopyWorldForTwo,
    RetireMachines,
    RetireOldForks,
    RetireVersion,
    RetireRelease,
    RetireWorlds,
}

pub const ALL: [Work; 14] = [
    Work::Start,
    Work::Wake,
    Work::PutToSleep,
    Work::RemoveIdle,
    Work::Workspace,
    Work::Publish,
    Work::BuildBase,
    Work::CopyWorld,
    Work::CopyWorldForTwo,
    Work::RetireMachines,
    Work::RetireOldForks,
    Work::RetireVersion,
    Work::RetireRelease,
    Work::RetireWorlds,
];

/// Past the watch, so that no call of it gets lost.
async fn first_base(stage: &Stage) -> PointId {
    let base = stage.ledger.base(&release("release-1")).await;
    base.unwrap().unwrap().point
}

async fn copy(stage: &Stage) -> WorldCopy {
    WorldCopy {
        beside: None,
        made_for: MadeFor::Check(version("steps")),
        app: first_base(stage).await,
        serves: main_app("release-1"),
        database: stage.school("release-1").await,
    }
}

/// The version `steps` beside the main app.
async fn copy_for_two(stage: &Stage) -> WorldCopy {
    let row = stage.ledger.version(&version("steps")).await;
    let build = row.unwrap().unwrap().build.unwrap();
    let steps = Serves::Shared {
        version: version("steps"),
    };
    WorldCopy {
        beside: Some(SecondApp {
            app: build.clean_point,
            serves: steps,
        }),
        ..copy(stage).await
    }
}

async fn second_base(stage: &Stage) {
    let school = stage.school("release-2").await;
    let (second, app) = (release("release-2"), app("b"));
    drop(stage.fleet.build_base(&second, &app, &school).await);
}

impl Work {
    pub async fn prepare(self, stage: &Stage) {
        let settings = Settings::default();
        match self {
            Self::Wake => {
                stage.visit(&fork_of("ana")).await.unwrap();
                stage.put_idle_to_sleep().await;
            }
            Self::PutToSleep => {
                stage.visit(&fork_of("ana")).await.unwrap();
                stage
                    .clock
                    .pass(settings.costs.times(0).sleep_after.as_secs());
            }
            Self::RemoveIdle => {
                stage.visit(&fork_of("ana")).await.unwrap();
                stage
                    .clock
                    .pass(settings.costs.times(0).remove_after.as_secs());
            }
            Self::RetireMachines | Self::RetireOldForks => {
                stage.visit(&fork_of("ana")).await.unwrap();
            }
            Self::RetireVersion => {
                stage.publish("other", &stage.base().await).await.unwrap();
            }
            Self::RetireRelease => {
                second_base(stage).await;
                stage.visit(&main_app("release-2")).await.unwrap();
            }
            Self::RetireWorlds => {
                stage.fleet.copy_world(&copy(stage).await).await.unwrap();
            }
            Self::BuildBase => {
                stage.school("release-2").await;
            }
            Self::Start
            | Self::Workspace
            | Self::Publish
            | Self::CopyWorld
            | Self::CopyWorldForTwo => {}
        }
    }

    pub async fn run(self, stage: &Stage) {
        let fleet = &stage.fleet;
        let retire = async |what: Retire| drop(fleet.retire(&what).await);
        match self {
            Self::Start | Self::Wake => drop(stage.visit(&fork_of("ana")).await),
            Self::PutToSleep | Self::RemoveIdle => drop(fleet.tidy().await),
            Self::Workspace => drop(fleet.workspace(&first_base(stage).await).await),
            Self::Publish => {
                drop(stage.publish("child", &first_base(stage).await).await);
            }
            Self::BuildBase => second_base(stage).await,
            Self::CopyWorld => drop(fleet.copy_world(&copy(stage).await).await),
            Self::CopyWorldForTwo => {
                drop(fleet.copy_world(&copy_for_two(stage).await).await);
            }
            Self::RetireMachines => retire(Retire::Machines(version("steps"))).await,
            Self::RetireOldForks => {
                let now = [(person("ana"), epoch(3))];
                retire(Retire::OldForks(now.into())).await;
            }
            Self::RetireVersion => retire(Retire::Version(version("other"))).await,
            Self::RetireRelease => retire(Retire::Release(release("release-2"))).await,
            Self::RetireWorlds => {
                retire(Retire::Worlds(MadeFor::Check(version("steps")))).await;
            }
        }
        // The end of a workspace goes on by itself.
        settle().await;
    }
}

/// Begins `work` and holds it back after this many calls.
pub async fn begin<T: Send + 'static>(
    stage: &Stage,
    calls: usize,
    work: impl Future<Output = T> + Send + 'static,
) -> tokio::task::JoinHandle<T> {
    stage.watch.hold(true);
    let work = tokio::spawn(work);
    for _ in 0..calls {
        settle().await;
        if !stage.watch.waiting().is_empty() {
            stage.watch.let_go(0);
        }
    }
    settle().await;
    work
}

/// What waits longest keeps waiting until nobody else can do anything. Then all go on.
pub async fn only_the_newest_goes_on(stage: &Stage) {
    settle().await;
    while stage.watch.waiting().len() > 1 {
        stage.watch.let_go(1);
        settle().await;
    }
    stage.watch.hold(false);
}
