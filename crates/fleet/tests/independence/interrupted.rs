//! An operation that did not end still keeps others from its machines, its worlds and its school,
//! also after a restart.

use crate::orders::actors::actor;
use crate::orders::in_every_order;
use crate::stage::{Stage, app, fork_of, play, runtime, settle, shared};
use crate::watch::Loses;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use yours_core::ids::{DiskId, NetworkId, PointId, TestWorldId};
use yours_core::machine::{MachineState, Purpose};
use yours_core::operation::OperationState;
use yours_core::ports::fleet::{
    Fleet, FleetError, MadeFor, NewBuild, Retire, SecondApp, WorldCopy,
};
use yours_core::ports::guest::Workspace;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{Disks, Machines, Networks, Phase};
use yours_core::ports::system::Clock;
use yours_core::serves::{Serves, World};
use yours_testkit::build::{approved, built, file, main_app, release, version};
use yours_testkit::guest::BROKEN;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};

const WHY: &str = "for example after an approval was taken back";

/// How many calls `work` makes on a stage like this.
fn count(prepare: impl AsyncFn(&Stage), work: impl AsyncFn(&Stage)) -> usize {
    play(async {
        let stage = Stage::new().await;
        prepare(&stage).await;
        let before = stage.watch.calls().len();
        work(&stage).await;
        stage.watch.calls().len() - before
    })
}

/// Ends the program right after the call with this number.
fn crash(
    number: usize,
    how: Loses,
    prepare: impl AsyncFn(&Stage),
    work: impl AsyncFn(&Stage),
) -> Stage {
    let first = runtime();
    let stage = first.block_on(async {
        let stage = Stage::new().await;
        prepare(&stage).await;
        stage.watch.lose(number, how);
        let _ended = tokio::time::timeout(Duration::from_secs(600), work(&stage)).await;
        stage
    });
    drop(first);
    stage.restart()
}

/// As soon as the retirement is written down, nobody gets the machine any more.
#[test]
fn a_retirement_that_was_interrupted_still_stops_new_leases() {
    let prepare = async |stage: &Stage| {
        stage.visit(&shared()).await.unwrap();
    };
    let retire = async |stage: &Stage| {
        let what = Retire::Machines(version("steps"));
        drop(stage.fleet.retire(&what).await);
    };
    let mut written = 0;
    for number in 0..count(prepare, retire) {
        let stage = crash(number, Loses::CrashAfter, prepare, retire);
        play(async {
            let open = stage.ledger.open_operations().await.unwrap();
            let old = stage.ledger.machines().await.unwrap().remove(0).id;
            let new = stage.visit(&shared()).await.unwrap();
            if !open.is_empty() {
                written += 1;
                assert_ne!(new, old, "{WHY}");
            }
            stage.assert_clean();
        });
    }
    assert!(written > 3);
}

/// Not even its first step happened, so the machine looks as if nothing was wrong.
#[test]
fn a_retirement_that_changed_nothing_yet_still_stops_new_leases() {
    play(async {
        let stage = Stage::new().await;
        let old = stage.visit(&shared()).await.unwrap();
        for _ in 0..2 {
            stage
                .ledger
                .faults
                .next(LedgerCall::Save, LedgerFault::Fails);
        }
        let what = Retire::Machines(version("steps"));
        stage.fleet.retire(&what).await.unwrap_err();
        assert_eq!(stage.row(&old).await.state, MachineState::Running);
        assert_ne!(stage.visit(&shared()).await.unwrap(), old, "{WHY}");
        stage.assert_clean();
    });
}

/// The same without a restart: it could not end, and the next request finds that out.
#[test]
fn a_retirement_that_failed_still_stops_new_leases() {
    play(async {
        let stage = Stage::new().await;
        let old = stage.visit(&shared()).await.unwrap();
        let fault = PlatformFault::NotNow;
        // It tries twice, and the next request once.
        for _ in 0..3 {
            let call = PlatformCall::RemoveMachine;
            stage.platform.faults.next(call, fault);
        }
        let what = Retire::Machines(version("steps"));
        stage.fleet.retire(&what).await.unwrap_err();
        stage.lease(&shared()).await.err().unwrap();
        assert_ne!(stage.visit(&shared()).await.unwrap(), old);
        stage.assert_clean();
    });
}

async fn build(stage: &Stage, id: &str, school: &PointId) -> Result<PointId, FleetError> {
    let app = app("b");
    stage.fleet.build_base(&release(id), &app, school).await
}

/// Both can look before one of them has written anything down.
#[test]
fn two_releases_at_once_never_get_one_school() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let school = stage.school("release-2").await;
        let got = Arc::new(Mutex::new(Vec::new()));
        let actors = ["release-2", "release-3"].map(|id| {
            let (stage, got, school) = (stage.clone(), got.clone(), school.clone());
            actor(id, async move {
                let built = build(&stage, id, &school).await;
                got.lock().unwrap().push(built.err());
            })
        });
        order.play(&stage, actors.into()).await;
        let mut got = got.lock().unwrap().clone();
        got.sort_by_key(Option::is_some);
        assert_eq!(got, [None, Some(FleetError::OtherBase)]);
    });
}

/// The first one was interrupted, and its row may not be there yet.
#[test]
fn a_base_that_was_interrupted_keeps_its_school() {
    let nothing = async |_: &Stage| {};
    let work = async |stage: &Stage| {
        let school = stage.school("release-2").await;
        drop(build(stage, "release-2", &school).await);
    };
    let (mut kept, mut free) = (0, 0);
    for number in 0..count(nothing, work) {
        for how in [Loses::CrashBefore, Loses::CrashAfter] {
            let stage = crash(number, how, nothing, work);
            play(async {
                let school = stage.school("release-2").await;
                let second = build(&stage, "release-3", &school).await;
                let bases = stage.ledger.bases().await.unwrap();
                let owners = bases.iter().filter(|base| base.school == school);
                let owners: Vec<_> = owners.map(|base| base.release.as_str()).collect();
                match second {
                    Ok(_) => {
                        free += 1;
                        assert_eq!(owners, ["release-3"]);
                        let first = build(&stage, "release-2", &school).await;
                        assert_eq!(first, Err(FleetError::OtherBase));
                    }
                    Err(error) => {
                        kept += 1;
                        assert_eq!(error, FleetError::OtherBase);
                        assert_eq!(owners, ["release-2"]);
                    }
                }
                stage.assert_clean();
            });
        }
    }
    assert!(kept > 0 && free > 0, "{kept} {free}");
}

async fn copy(stage: &Stage) -> WorldCopy {
    WorldCopy {
        beside: None,
        made_for: MadeFor::Check(version("steps")),
        app: stage.base().await,
        serves: main_app("release-1"),
        database: stage.school("release-1").await,
    }
}

/// Cleo's fork is not in the ledger yet when the version is retired.
#[test]
fn a_fork_that_is_just_starting_goes_with_its_version() {
    let start = async |stage: &Stage| {
        stage.visit(&fork_of("cleo")).await.unwrap();
    };
    for number in 0..count(async |_| {}, start) {
        play(async {
            let stage = Stage::new().await;
            let person = stage.clone();
            let start = async move {
                person.visit(&fork_of("cleo")).await.unwrap();
            };
            let starts = begin(&stage, number, start).await;
            let what = Retire::Machines(version("steps"));
            let person = stage.clone();
            let retires = tokio::spawn(async move { person.fleet.retire(&what).await });
            only_the_newest_goes_on(&stage).await;
            starts.await.unwrap();
            retires.await.unwrap().unwrap();
            assert_eq!(stage.rows().await, [], "after {number} calls");
            stage.assert_clean();
        });
    }
}

/// The version `steps` beside the main app.
async fn copy_for_two(stage: &Stage) -> WorldCopy {
    let row = stage.ledger.version(&version("steps")).await;
    let steps = row.unwrap().unwrap().build.unwrap().clean_point;
    WorldCopy {
        beside: Some(SecondApp {
            app: steps,
            serves: shared(),
        }),
        ..copy(stage).await
    }
}

/// Its machine in a test world counts too, also when it is the second one there and not in the ledger yet.
#[test]
fn a_second_app_that_is_just_starting_goes_with_its_version() {
    let start = async |stage: &Stage| {
        let copy = copy_for_two(stage).await;
        stage.fleet.copy_world(&copy).await.unwrap();
    };
    for number in 0..count(async |_| {}, start) {
        play(async {
            let stage = Stage::new().await;
            let copy = copy_for_two(&stage).await;
            let person = stage.clone();
            let start = async move {
                person.fleet.copy_world(&copy).await.unwrap();
            };
            let starts = begin(&stage, number, start).await;
            let what = Retire::Machines(version("steps"));
            let person = stage.clone();
            let retires = tokio::spawn(async move { person.fleet.retire(&what).await });
            only_the_newest_goes_on(&stage).await;
            starts.await.unwrap();
            retires.await.unwrap().unwrap();
            let rows = stage.rows().await;
            let its = rows
                .iter()
                .find(|row| row.purpose == Purpose::App(shared()));
            assert_eq!(its, None, "after {number} calls");
            stage.assert_clean();
        });
    }
}

/// Begins `work` and holds it back after this many calls.
pub async fn begin(
    stage: &Stage,
    calls: usize,
    work: impl Future<Output = ()> + Send + 'static,
) -> JoinHandle<()> {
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

/// One of them stops after any number of calls, the other one does all that it can, and then the
/// first one goes on. The watch says if a row went back to an earlier state.
fn overlap(prepare: impl AsyncFn(&Stage), first: impl Fn(TestWorldId) -> Retire) {
    let made = async || {
        let stage = Stage::new().await;
        let world = stage.fleet.copy_world(&copy(&stage).await).await.unwrap();
        prepare(&stage).await;
        (stage, first(world.id))
    };
    let retire = async |stage: Stage, what: Retire| {
        stage.fleet.retire(&what).await.unwrap();
    };
    let calls = play(async {
        let (stage, what) = made().await;
        let before = stage.watch.calls().len();
        retire(stage.clone(), what).await;
        stage.watch.calls().len() - before
    });
    for number in 0..calls {
        play(async {
            let (stage, what) = made().await;
            let one = begin(&stage, number, retire(stage.clone(), what)).await;
            let what = Retire::Worlds(MadeFor::Check(version("steps")));
            let two = tokio::spawn(retire(stage.clone(), what));
            only_the_newest_goes_on(&stage).await;
            one.await.unwrap();
            two.await.unwrap();
            assert_eq!(stage.rows().await, []);
            stage.assert_clean();
        });
    }
}

#[test]
fn retiring_a_release_and_the_world_that_runs_it_at_once() {
    overlap(async |_| {}, |_| Retire::Release(release("release-1")));
}

/// Only its database is left.
#[test]
fn retiring_a_world_twice_at_once() {
    let without_app = async |stage: &Stage| {
        let what = Retire::Release(release("release-1"));
        stage.fleet.retire(&what).await.unwrap();
        assert_eq!(stage.rows().await.len(), 1);
    };
    overlap(without_app, Retire::World);
}

/// "It covers each `copy_world` that had begun before this call", at whatever call that one is.
#[test]
fn a_world_that_is_just_being_copied_goes_too() {
    let calls = count(
        async |_| {},
        async |stage| {
            stage.fleet.copy_world(&copy(stage).await).await.unwrap();
        },
    );
    for number in 0..calls {
        play(async {
            let stage = Stage::new().await;
            let what = copy(&stage).await;
            let before = stage.platform.everything();
            let person = stage.clone();
            let copies = async move {
                person.fleet.copy_world(&what).await.unwrap();
            };
            let copies = begin(&stage, number, copies).await;
            let person = stage.clone();
            let retires = tokio::spawn(async move {
                let what = Retire::Worlds(MadeFor::Check(version("steps")));
                person.fleet.retire(&what).await
            });
            only_the_newest_goes_on(&stage).await;
            copies.await.unwrap();
            retires.await.unwrap().unwrap();
            assert_eq!(stage.platform.everything(), before, "after {number} calls");
            assert_eq!(stage.rows().await, []);
            stage.assert_clean();
        });
    }
}

/// "Done when everything of it is gone": something that cannot be undone yet is not gone.
#[test]
fn retiring_worlds_says_when_something_is_left() {
    let begin = async |stage: &Stage| {
        drop(stage.fleet.copy_world(&copy(stage).await).await);
    };
    let calls = play(async {
        let stage = Stage::new().await;
        let before = stage.watch.calls().len();
        begin(&stage).await;
        stage.watch.calls().split_off(before)
    });
    let fork = calls.iter().position(|call| call.name == "fork").unwrap();
    let stage = crash(fork, Loses::CrashAfter, async |_| {}, begin);
    play(async {
        let what = Retire::Worlds(MadeFor::Check(version("steps")));
        let call = PlatformCall::RemoveDisk;
        stage.platform.faults.next(call, PlatformFault::NotNow);
        stage.fleet.retire(&what).await.unwrap_err();
        stage.fleet.retire(&what).await.unwrap();
        // The points of the main app, its school and `steps`.
        assert_eq!(stage.platform.everything().len(), 3);
        let open = stage.ledger.open_operations().await.unwrap();
        assert!(open.iter().all(|one| one.state == OperationState::Undone));
        stage.assert_clean();
    });
}

/// It was woken and the answer got lost, so its health is only asked for later. The app in it is
/// broken, and a new machine would work.
#[test]
fn a_machine_that_was_woken_and_is_broken_gets_replaced() {
    for serves in [main_app("release-1"), shared(), fork_of("ana")] {
        play(async {
            let stage = Stage::new().await;
            let old = stage.visit(&serves).await.unwrap();
            let broken = file("pages/home.php", BROKEN);
            let platform = &*stage.platform;
            platform.write(&old, &[broken]).await.unwrap();
            Machines::sleep(platform, &old).await.unwrap();
            let (call, fault) = (PlatformCall::Wake, PlatformFault::LostButDone);
            platform.faults.next(call, fault);
            stage.visit(&serves).await.unwrap_err();
            let error = stage.visit(&serves).await.unwrap_err();
            assert!(matches!(error, FleetError::CannotStart { .. }), "{error:?}");
            assert_eq!(stage.row(&old).await.state, MachineState::Gone);
            assert_ne!(stage.visit(&serves).await.unwrap(), old);
            stage.assert_clean();
        });
    }
}

/// "Only the machine of a test world is not replaced. There the answer is `CannotStart`"
/// (`Fleet::lease`).
#[test]
fn a_broken_machine_of_a_test_world_stays() {
    for loses in [false, true] {
        play(async {
            let stage = Stage::new().await;
            let world = stage.fleet.copy_world(&copy(&stage).await).await.unwrap();
            let broken = file("pages/home.php", BROKEN);
            let platform = &*stage.platform;
            platform.write(&world.app, &[broken]).await.unwrap();
            Machines::sleep(platform, &world.app).await.unwrap();
            let (serves, inside) = (main_app("release-1"), World::Test(world.id));
            if loses {
                let (call, fault) = (PlatformCall::Wake, PlatformFault::LostButDone);
                platform.faults.next(call, fault);
                stage.lease_in(&inside, &serves).await.err().unwrap();
            }
            for _ in 0..2 {
                let error = stage.lease_in(&inside, &serves).await.err();
                let is_broken = matches!(error, Some(FleetError::CannotStart { .. }));
                assert!(is_broken, "{error:?}");
            }
            assert_eq!(stage.phase(&world.app).await, Ok(Phase::Running));
            stage.assert_clean();
        });
    }
}

/// The router read "approved" just before the owner took it back.
#[test]
fn no_shared_machine_starts_after_the_approval_was_taken_back() {
    play(async {
        let stage = Stage::new().await;
        stage.visit(&shared()).await.unwrap();
        let yes = approved(&built("steps")).unwrap();
        let now = stage.clock.now();
        stage.ledger.take_back(&yes.build, now).await.unwrap();
        let what = Retire::Machines(version("steps"));
        stage.fleet.retire(&what).await.unwrap();
        let late = stage.visit(&shared()).await;
        assert_eq!(late, Err(FleetError::NotBuilt));
        assert_eq!(stage.rows().await, []);
        // Private forks and the test of an update need no approval.
        stage.visit(&fork_of("ana")).await.unwrap();
        let mut world = copy(&stage).await;
        world.serves = shared();
        stage.fleet.copy_world(&world).await.unwrap();
        stage.ledger.approve(&yes).await.unwrap();
        stage.visit(&shared()).await.unwrap();
        stage.assert_clean();
    });
}

#[test]
fn a_shared_machine_needs_a_record_and_an_approval() {
    play(async {
        let stage = Stage::new().await;
        let build = NewBuild {
            version: version("new"),
            parent: stage.base().await,
            files: vec![],
        };
        let mut record = built("new");
        record.build.as_mut().unwrap().clean_point = stage.fleet.publish(&build).await.unwrap();
        let version = version("new");
        let serves = Serves::Shared { version };
        let no = Err(FleetError::NotBuilt);
        assert_eq!(stage.visit(&serves).await, no, "no record");
        stage.ledger.save_version(&record).await.unwrap();
        assert_eq!(stage.visit(&serves).await, no, "never approved");
        let yes = approved(&record).unwrap();
        stage.ledger.approve(&yes).await.unwrap();
        stage.visit(&serves).await.unwrap();
        stage.assert_clean();
    });
}

/// How often the platform refuses. More than everybody together asks for it.
const OFTEN: usize = 50;

fn refuse(stage: &Stage, call: PlatformCall) {
    for _ in 0..OFTEN {
        stage.platform.faults.next(call, PlatformFault::Refused);
    }
}

/// Asks for things that are not there until it no longer refuses.
async fn works_again(stage: &Stage) {
    let platform = &*stage.platform;
    let disk = DiskId::new("nothing").unwrap();
    let network = NetworkId::new("nothing").unwrap();
    while platform.faults.left() > 0 {
        drop(Disks::remove(platform, &disk).await);
        drop(Networks::remove(platform, &network).await);
    }
}

/// The machine is gone, and only its disk or its network can't be removed yet.
#[test]
fn what_is_left_of_a_removed_machine_holds_up_nobody() {
    for call in [PlatformCall::RemoveDisk, PlatformCall::RemoveNetwork] {
        for restarts in [false, true] {
            let first = runtime();
            let (stage, before) = first.block_on(async {
                let stage = Stage::new().await;
                let before = stage.platform.everything();
                let old = stage.visit(&fork_of("ana")).await.unwrap();
                stage.platform.break_machine(&old).unwrap();
                refuse(&stage, call);
                let new = stage.visit(&fork_of("ana")).await.unwrap();
                assert_eq!(stage.visit(&fork_of("ana")).await, Ok(new));
                assert_eq!(stage.row(&old).await.state, MachineState::Gone);
                (stage, before)
            });
            drop(first);
            let stage = if restarts { stage.restart() } else { stage };
            play(async {
                let left = stage.platform.faults.left();
                stage.visit(&fork_of("ana")).await.unwrap();
                let tried = left - stage.platform.faults.left();
                assert!(tried <= usize::from(restarts), "not for every page");
                // It stays open, and the regular work says so and tries again.
                stage.fleet.tidy().await.unwrap_err();
                assert_eq!(stage.ledger.open_operations().await.unwrap().len(), 1);
                works_again(&stage).await;
                stage.fleet.tidy().await.unwrap();
                assert_eq!(stage.ledger.open_operations().await.unwrap(), []);
                let what = Retire::Machines(version("steps"));
                stage.fleet.retire(&what).await.unwrap();
                assert_eq!(stage.platform.everything(), before);
                stage.assert_clean();
            });
        }
    }
}

/// "Done when everything of it is gone" (`Fleet::retire`).
#[test]
fn a_retirement_says_when_a_disk_is_left_and_repeating_it_tries_again() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        stage.visit(&fork_of("ana")).await.unwrap();
        refuse(&stage, PlatformCall::RemoveDisk);
        let what = Retire::Machines(version("steps"));
        for _ in 0..2 {
            let left = stage.platform.faults.left();
            stage.fleet.retire(&what).await.unwrap_err();
            assert!(stage.platform.faults.left() < left);
        }
        works_again(&stage).await;
        stage.fleet.retire(&what).await.unwrap();
        assert_eq!(stage.platform.everything(), before);
        stage.assert_clean();
    });
}

/// Its machines are gone, but its point is not. A new fork must not start from it.
#[test]
fn a_version_that_is_half_retired_starts_no_fork() {
    for call in [PlatformCall::RemoveDisk, PlatformCall::RemovePoint] {
        play(async {
            let stage = Stage::new().await;
            stage.visit(&fork_of("ana")).await.unwrap();
            refuse(&stage, call);
            let what = Retire::Version(version("steps"));
            stage.fleet.retire(&what).await.unwrap_err();
            stage.visit(&fork_of("ana")).await.unwrap_err();
            assert_eq!(stage.rows().await, []);
            stage.assert_clean();
        });
    }
}
