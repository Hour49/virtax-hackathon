//! Others go on while something takes for ever.

use crate::orders::actors::actor;
use crate::orders::in_every_order;
use crate::stage::{Held, Stage, app, fork_of, play, settle, shared};
use crate::watch::Loses;
use tokio::time::Instant;
use yours_core::ids::PointId;
use yours_core::ports::fleet::{Fleet, MadeFor, Retire, WorldCopy};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::Phase;
use yours_core::serves::{Serves, World};
use yours_fleet::machines::Settings;
use yours_testkit::build::{main_app, release, version};
use yours_testkit::platform::{PlatformCall, PlatformFault};

/// What the fleet does for Ana or for nobody. None of it is about the forks of Bea and Cleo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Start,
    Wake,
    PutToSleep,
    RemoveIdle,
    Workspace,
    Publish,
    BuildBase,
    CopyWorld,
    RetireVersion,
    RetireRelease,
    RetireWorlds,
}

const ALL: [Work; 11] = [
    Work::Start,
    Work::Wake,
    Work::PutToSleep,
    Work::RemoveIdle,
    Work::Workspace,
    Work::Publish,
    Work::BuildBase,
    Work::CopyWorld,
    Work::RetireVersion,
    Work::RetireRelease,
    Work::RetireWorlds,
];

fn other() -> Serves {
    let version = version("other");
    Serves::Shared { version }
}

async fn copy(stage: &Stage) -> WorldCopy {
    WorldCopy {
        beside: None,
        made_for: MadeFor::Check(version("other")),
        app: stage.base().await,
        serves: main_app("release-1"),
        database: school(stage).await,
    }
}

async fn school(stage: &Stage) -> PointId {
    stage.school("release-1").await
}

async fn build_second(stage: &Stage) {
    let school = stage.school("release-2").await;
    let (second, app) = (release("release-2"), app("b"));
    let built = stage.fleet.build_base(&second, &app, &school).await;
    built.unwrap();
}

impl Work {
    async fn prepare(self, stage: &Stage) {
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
            Self::RetireVersion => {
                let base = stage.base().await;
                stage.publish("other", &base).await.unwrap();
                stage.visit(&other()).await.unwrap();
            }
            Self::RetireRelease => {
                build_second(stage).await;
                stage.visit(&main_app("release-2")).await.unwrap();
            }
            Self::RetireWorlds => {
                stage.fleet.copy_world(&copy(stage).await).await.unwrap();
            }
            Self::BuildBase => {
                stage.school("release-2").await;
            }
            Self::Start | Self::Workspace | Self::Publish | Self::CopyWorld => {}
        }
    }

    async fn run(self, stage: &Stage) {
        let fleet = &stage.fleet;
        match self {
            Self::Start | Self::Wake => drop(stage.lease(&fork_of("ana")).await),
            Self::PutToSleep | Self::RemoveIdle => drop(fleet.tidy().await),
            Self::Workspace => drop(fleet.workspace(&stage.base().await).await),
            Self::Publish => {
                let base = stage.ledger_base().await;
                drop(stage.publish("child", &base).await);
            }
            Self::BuildBase => build_second(stage).await,
            Self::CopyWorld => drop(fleet.copy_world(&copy(stage).await).await),
            Self::RetireVersion => {
                let what = Retire::Version(version("other"));
                drop(fleet.retire(&what).await);
            }
            Self::RetireRelease => {
                let what = Retire::Release(release("release-2"));
                drop(fleet.retire(&what).await);
            }
            Self::RetireWorlds => {
                let what = Retire::Worlds(MadeFor::Check(version("other")));
                drop(fleet.retire(&what).await);
            }
        }
    }
}

impl Stage {
    async fn ledger_base(&self) -> PointId {
        let base = self.ledger.base(&release("release-1")).await;
        base.unwrap().unwrap().point
    }
}

/// Bea's fork runs, and Cleo has none yet. Neither has to wait, not even for a moment.
async fn others_go_on(stage: &Stage, what: &str) {
    let now = Instant::now();
    let bea = stage.lease(&fork_of("bea")).await;
    assert_eq!(Instant::now(), now, "{what}: a running fork had to wait");
    let cleo = stage.lease(&fork_of("cleo")).await;
    assert_eq!(Instant::now(), now, "{what}: a new fork had to wait");
    assert_ne!(bea.unwrap().machine, cleo.unwrap().machine, "{what}");
}

/// Every single call of every piece of work takes for ever, one at a time.
#[test]
fn a_call_that_never_ends_holds_up_nobody_else() {
    for work in ALL {
        let calls = play(async {
            let stage = Stage::new().await;
            work.prepare(&stage).await;
            let before = stage.watch.calls().len();
            work.run(&stage).await;
            settle().await;
            stage.watch.calls().split_off(before)
        });
        assert!(!calls.is_empty(), "{work:?}");
        for (number, call) in calls.iter().enumerate() {
            play(async {
                let stage = Stage::new().await;
                work.prepare(&stage).await;
                let _bea = stage.lease(&fork_of("bea")).await.unwrap();
                // The way to Bea's machine is known, so the calls are the same as above.
                stage.watch.lose(number, Loses::CrashBefore);
                let person = stage.clone();
                let slow = tokio::spawn(async move { work.run(&person).await });
                settle().await;
                let what = format!("{work:?}, `{}` never ends", call.name);
                others_go_on(&stage, &what).await;
                slow.abort();
                stage.assert_clean();
            });
        }
    }
}

/// The health page never answers. It is asked again for 30 seconds.
#[test]
fn a_hostile_fork_that_never_answers_holds_up_nobody_else() {
    for was_asleep in [false, true] {
        play(async {
            let stage = Stage::new().await;
            if was_asleep {
                stage.visit(&fork_of("ana")).await.unwrap();
                stage.put_idle_to_sleep().await;
            }
            let _bea = stage.lease(&fork_of("bea")).await.unwrap();
            stage.lease(&fork_of("cleo")).await.unwrap();
            // Only Ana's machine is asked for its health from here on.
            stage.watch.silence(u32::MAX);
            let person = stage.clone();
            let ana = tokio::spawn(async move { person.lease(&fork_of("ana")).await.is_ok() });
            for _ in 0..10 {
                settle().await;
                let now = Instant::now();
                for name in ["bea", "cleo"] {
                    stage.visit(&fork_of(name)).await.unwrap();
                }
                assert_eq!(Instant::now(), now);
            }
            assert!(!ana.is_finished());
            stage.watch.silence(0);
            assert!(ana.await.unwrap());
            stage.assert_clean();
        });
    }
}

/// A version whose visitor never lets go of the page.
#[test]
fn a_retirement_that_waits_for_a_lease_holds_up_nobody_else() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        Work::RetireVersion.prepare(&stage).await;
        let stuck = stage.lease(&other()).await.unwrap();
        let _bea = stage.lease(&fork_of("bea")).await.unwrap();
        let person = stage.clone();
        let retires = tokio::spawn(async move {
            let what = Retire::Version(version("other"));
            person.fleet.retire(&what).await
        });
        settle().await;
        let now = Instant::now();
        let actors = ["bea", "cleo"].map(|name| {
            let stage = stage.clone();
            actor(name, async move {
                let held = stage.lease(&fork_of(name)).await.unwrap();
                stage.watch.turn(format!("{name} has the answer")).await;
                held.finish();
            })
        });
        order.play(&stage, actors.into()).await;
        assert!(now.elapsed() < Settings::default().answer_within);
        assert!(!retires.is_finished());
        stuck.finish();
        retires.await.unwrap().unwrap();
        stage.assert_clean();
    });
}

/// Two retirements wait for a lease each. Both are told when theirs comes back.
#[test]
fn two_retirements_wait_for_their_own_leases() {
    play(async {
        let stage = Stage::new().await;
        Work::RetireVersion.prepare(&stage).await;
        let mut held: Vec<Held> = Vec::new();
        let mut retire = Vec::new();
        for (serves, id) in [(other(), "other"), (shared(), "steps")] {
            held.push(stage.lease(&serves).await.unwrap());
            let person = stage.clone();
            retire.push(tokio::spawn(async move {
                let what = Retire::Machines(version(id));
                person.fleet.retire(&what).await
            }));
        }
        settle().await;
        let (one, two) = (held.remove(0), held.remove(0));
        two.finish();
        settle().await;
        assert!(retire[1].is_finished(), "its lease is back");
        assert!(!retire[0].is_finished());
        one.finish();
        settle().await;
        assert!(retire[0].is_finished());
        stage.assert_clean();
    });
}

/// Each page costs one look into the ledger and one question to the platform.
#[test]
fn a_lease_on_a_machine_that_runs_costs_two_calls() {
    play(async {
        let stage = Stage::new().await;
        for name in ["ana", "bea"] {
            stage.visit(&fork_of(name)).await.unwrap();
        }
        // Another version's machines could not be removed, and that is not Ana's business.
        Work::RetireVersion.prepare(&stage).await;
        let (call, fault) = (PlatformCall::RemoveMachine, PlatformFault::NotNow);
        for _ in 0..2 {
            stage.platform.faults.next(call, fault);
        }
        let what = Retire::Version(version("other"));
        stage.fleet.retire(&what).await.unwrap_err();
        assert_eq!(stage.ledger.open_operations().await.unwrap().len(), 1);
        let before = stage.watch.calls().len();
        stage.visit(&fork_of("ana")).await.unwrap();
        let calls = stage.watch.calls().split_off(before);
        let names: Vec<_> = calls.iter().map(|call| call.name).collect();
        assert_eq!(names, ["read a machine", "phase"]);
    });
}

/// It was woken and the answer got lost, so its health is not known. Only a visitor waits for that.
#[test]
fn the_regular_work_never_waits_for_a_guest() {
    play(async {
        let stage = Stage::new().await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage.put_idle_to_sleep().await;
        let (call, fault) = (PlatformCall::Wake, PlatformFault::LostButDone);
        stage.platform.faults.next(call, fault);
        stage.lease(&fork_of("ana")).await.err().unwrap();
        stage.watch.silence(u32::MAX);
        let now = Instant::now();
        stage.fleet.tidy().await.unwrap();
        assert_eq!(Instant::now(), now);
        stage.put_idle_to_sleep().await;
        assert_eq!(Instant::now(), now);
        let phase = stage.phase(&machine).await;
        assert_eq!(phase, Ok(Phase::Asleep));
        stage.watch.silence(0);
        assert_eq!(stage.visit(&fork_of("ana")).await.unwrap(), machine);
        stage.assert_clean();
    });
}

/// Requests for a test world wait for its retirement, and those for another world do not.
#[test]
fn a_test_world_that_is_retired_holds_up_no_other_world() {
    play(async {
        let stage = Stage::new().await;
        let one = stage.fleet.copy_world(&copy(&stage).await).await.unwrap();
        let mut second = copy(&stage).await;
        second.made_for = MadeFor::Check(version("steps"));
        let two = stage.fleet.copy_world(&second).await.unwrap();
        let app = main_app("release-1");
        let stuck = stage.lease_in(&World::Test(one.id), &app).await.unwrap();
        let person = stage.clone();
        let retires = tokio::spawn(async move {
            let what = Retire::Worlds(MadeFor::Check(version("other")));
            person.fleet.retire(&what).await
        });
        settle().await;
        let now = Instant::now();
        let held = stage.lease_in(&World::Test(two.id), &app).await.unwrap();
        assert_eq!((Instant::now(), &held.machine), (now, &two.app));
        assert!(!retires.is_finished());
        stuck.finish();
        retires.await.unwrap().unwrap();
        stage.assert_clean();
    });
}

/// A test world of the live release never answers, and somebody asks for the base of that release
/// again. A lock lets nobody new in while somebody waits to have it alone.
#[test]
fn asking_for_a_finished_base_again_holds_up_nobody() {
    play(async {
        let stage = Stage::new().await;
        let base = stage.base().await;
        let copy = copy(&stage).await;
        stage.watch.silence(u32::MAX);
        let person = stage.clone();
        let copies = tokio::spawn(async move { person.fleet.copy_world(&copy).await.is_ok() });
        settle().await;
        let person = stage.clone();
        let again = tokio::spawn(async move { person.base().await });
        settle().await;
        assert!(again.is_finished());
        assert_eq!(again.await.unwrap(), base);
        stage.watch.silence(0);
        stage.visit(&main_app("release-1")).await.unwrap();
        assert!(copies.await.unwrap());
        stage.assert_clean();
    });
}

/// The base is there until the last step of its retirement, and it must not be promised any more.
#[test]
fn a_base_that_is_being_retired_is_not_given_out() {
    play(async {
        let stage = Stage::new().await;
        let old = stage.base().await;
        let app_of = main_app("release-1");
        let stuck = stage.lease(&app_of).await.unwrap();
        let person = stage.clone();
        let what = Retire::Release(release("release-1"));
        let retires = tokio::spawn(async move { person.fleet.retire(&what).await });
        settle().await;
        let school = stage.new_school().await;
        let person = stage.clone();
        let again = tokio::spawn(async move {
            let (first, app) = (release("release-1"), app("a"));
            person.fleet.build_base(&first, &app, &school).await
        });
        settle().await;
        assert!(!again.is_finished());
        stuck.finish();
        retires.await.unwrap().unwrap();
        assert_ne!(again.await.unwrap().unwrap(), old);
        stage.assert_clean();
    });
}
