//! One call gives no answer. It happened, or not, or it happens later, or the program ends right
//! there. Each test does this to every single call of one piece of work, with a restart after it and
//! without.
//!
//! Here ends this package: a restarted fleet gives out only machines that it can be sure of, and
//! whatever it left behind can be found through the ledger. Finding things that the ledger does not
//! know, late ones and doubles is the work of `recover` (W2-10). `clean_up` plays a small one.

use crate::stage::{Stage, app, fork_of, runtime, settle, shared};
use crate::watch::Loses;
use std::time::Duration;
use yours_core::machine::MachineState;
use yours_core::operation::{OperationState, Resume};
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::ports::guest::Method;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{Disks, Machines, Networks, Phase, Points, Which};
use yours_core::serves::Serves;
use yours_fleet::machines::Settings;
use yours_testkit::build::{main_app, release, version};

/// Plays `work` with every call lost once, in every way. `after` gets a fleet that has to cope.
fn with_every_call_lost(
    prepare: impl AsyncFn(&Stage),
    work: impl AsyncFn(&Stage),
    after: impl AsyncFn(&Stage),
) {
    let calls = {
        let runtime = runtime();
        runtime.block_on(async {
            let stage = Stage::new().await;
            prepare(&stage).await;
            let before = stage.watch.calls().len();
            work(&stage).await;
            settle().await;
            stage.assert_clean();
            stage.watch.calls().split_off(before)
        })
    };
    assert!(!calls.is_empty());
    for (number, call) in calls.iter().enumerate() {
        for how in [
            Loses::NotDone,
            Loses::Done,
            Loses::Late,
            Loses::CrashBefore,
            Loses::CrashAfter,
        ] {
            let makes_sense = match how {
                Loses::NotDone | Loses::CrashBefore => true,
                Loses::Done | Loses::CrashAfter => !call.asks,
                Loses::Late => call.is_making(),
            };
            if !makes_sense {
                continue;
            }
            let is_crash = matches!(how, Loses::CrashBefore | Loses::CrashAfter);
            for restarts in [false, true] {
                if is_crash && !restarts {
                    continue;
                }
                let name = call.name;
                eprintln!("call {number} `{name}`: {how:?}, restarts: {restarts}");
                let first = runtime();
                let stage = first.block_on(async {
                    let mut stage = Stage::new().await;
                    stage.has_late_things = how == Loses::Late;
                    prepare(&stage).await;
                    stage.watch.lose(number, how);
                    // After a crash nothing comes back, so we stop waiting.
                    let work = work(&stage);
                    let ended = tokio::time::timeout(Duration::from_secs(600), work).await;
                    assert!(ended.is_ok() || is_crash, "it never ends");
                    settle().await;
                    stage.assert_clean();
                    stage
                });
                if restarts {
                    drop(first);
                    runtime().block_on(after(&stage.restart()));
                } else {
                    first.block_on(after(&stage));
                }
            }
        }
    }
}

/// What the recovery will do with the parts that this package gives it.
async fn clean_up(stage: &Stage) {
    stage.platform.late_things_appear();
    for operation in stage.ledger.open_operations().await.unwrap() {
        let ended = stage.fleet.resume(&operation.id, Resume::Undo).await;
        ended.unwrap();
    }
    let open = stage.ledger.open_operations().await.unwrap();
    assert_eq!(open, [], "it could not be ended");
    // It goes on with removals that failed.
    stage.fleet.tidy().await.unwrap();
}

/// Everything that exists belongs to a machine or a point that the ledger knows. Whatever came late
/// has the label of an operation that was undone, and the regular cleanup removes that.
async fn assert_nothing_is_left(stage: &Stage) {
    let platform = &*stage.platform;
    let all = Which::AllOurs;
    let rows = stage.rows().await;
    let mut left = Vec::new();
    for one in Machines::list(platform, &all).await.unwrap() {
        if !rows.iter().any(|row| row.id == one.id) {
            left.push((one.id.to_string(), one.tag));
        }
    }
    for one in Disks::list(platform, &all).await.unwrap() {
        if !rows.iter().any(|row| row.disk == one.id) {
            left.push((one.id.to_string(), one.tag));
        }
    }
    for one in Networks::list(platform, &all).await.unwrap() {
        if !rows.iter().any(|row| row.network == one.id) {
            left.push((one.id.to_string(), one.tag));
        }
    }
    if !stage.has_late_things {
        assert_eq!(left, []);
    }
    for (id, tag) in left {
        let operation = tag.unwrap().operation;
        let known = stage.ledger.operation(&operation).await.unwrap();
        let state = known.map(|operation| operation.state);
        assert_eq!(state, Some(OperationState::Undone), "{id} is left behind");
    }
    for row in &rows {
        let phase = platform.phase(&row.id).await;
        assert!(phase.is_ok(), "{} is only in the ledger", row.id);
    }
}

/// The person gets an answer from a machine of their own, before and after the cleanup.
async fn ana_is_answered(stage: &Stage) {
    for is_clean in [false, true] {
        let held = match stage.lease(&fork_of("ana")).await {
            Ok(held) => held,
            // The first one may still say that it does not know. The next one has to know.
            Err(_) if !is_clean => stage.lease(&fork_of("ana")).await.unwrap(),
            Err(error) => panic!("{error:?}"),
        };
        let page = stage.page(&held.machine, Method::Get, "").await;
        assert_eq!(page, "the page of steps");
        held.finish();
        if !is_clean {
            clean_up(stage).await;
        }
    }
    assert_eq!(stage.rows().await.len(), 1, "one person, one fork");
    assert_nothing_is_left(stage).await;
    stage.assert_clean();
}

#[test]
fn making_a_fork() {
    with_every_call_lost(
        async |_| {},
        async |stage| {
            if let Ok(held) = stage.lease(&fork_of("ana")).await {
                held.finish();
            }
        },
        ana_is_answered,
    );
}

#[test]
fn going_to_sleep() {
    with_every_call_lost(
        async |stage| {
            stage.visit(&fork_of("ana")).await.unwrap();
            stage
                .clock
                .pass(Settings::default().costs.times(0).sleep_after.as_secs());
        },
        async |stage| drop(stage.fleet.tidy().await),
        ana_is_answered,
    );
}

#[test]
fn waking_up() {
    with_every_call_lost(
        async |stage| {
            stage.visit(&fork_of("ana")).await.unwrap();
            stage.put_idle_to_sleep().await;
        },
        async |stage| {
            if let Ok(held) = stage.lease(&fork_of("ana")).await {
                held.finish();
            }
        },
        ana_is_answered,
    );
}

/// Nobody knows if it is asleep, so nobody gets it before the platform was asked.
#[test]
fn a_machine_that_may_be_asleep_is_looked_up() {
    for how in [Loses::NotDone, Loses::Done] {
        runtime().block_on(async {
            let stage = Stage::new().await;
            let machine = stage.visit(&fork_of("ana")).await.unwrap();
            stage
                .clock
                .pass(Settings::default().costs.times(0).sleep_after.as_secs());
            let calls = {
                let other = Stage::new().await;
                other.visit(&fork_of("ana")).await.unwrap();
                let before = other.watch.calls().len();
                other
                    .clock
                    .pass(Settings::default().costs.times(0).sleep_after.as_secs());
                other.fleet.tidy().await.unwrap();
                other.watch.calls().split_off(before)
            };
            let sleep = calls.iter().position(|call| call.name == "sleep");
            stage.watch.lose(sleep.unwrap(), how);
            drop(stage.fleet.tidy().await);
            let held = stage.lease(&fork_of("ana")).await.unwrap();
            assert_eq!(held.machine, machine, "{how:?}: it is not lost");
            stage.assert_clean();
        });
    }
}

#[test]
fn retiring() {
    with_every_call_lost(
        async |stage| {
            stage.visit(&shared()).await.unwrap();
            stage.visit(&fork_of("ana")).await.unwrap();
        },
        async |stage| {
            let what = Retire::Version(version("steps"));
            if stage.fleet.retire(&what).await.is_ok() {
                assert_eq!(stage.rows().await, [], "it said that all is gone");
            }
        },
        async |stage| {
            let what = Retire::Version(version("steps"));
            stage.fleet.retire(&what).await.unwrap();
            clean_up(stage).await;
            assert_eq!(stage.rows().await, []);
            assert_nothing_is_left(stage).await;
            let points = Points::list(&*stage.platform, &Which::AllOurs).await;
            assert_eq!(points.unwrap().len(), 2, "the main app's and its school");
            stage.lease(&shared()).await.err().unwrap();
            stage.assert_clean();
        },
    );
}

/// Above all between taking the point and writing it down: then only the operation knows it.
#[test]
fn building_a_base() {
    let next = || release("release-2");
    with_every_call_lost(
        async |_| {},
        async |stage| {
            let school = stage.school("release-2").await;
            drop(stage.fleet.build_base(&next(), &app("b"), &school).await);
        },
        async |stage| {
            clean_up(stage).await;
            let school = stage.school("release-2").await;
            let point = stage.fleet.build_base(&next(), &app("b"), &school).await;
            let point = point.unwrap();
            let again = stage.fleet.build_base(&next(), &app("b"), &school).await;
            assert_eq!(again, Ok(point));
            stage.visit(&main_app("release-2")).await.unwrap();
            stage.fleet.retire(&Retire::Release(next())).await.unwrap();
            assert_points(stage, 0).await;
        },
    );
}

/// If only the last answer was lost, the point stands and nobody has its ID. No version names it, so
/// the recovery removes it: that is the one more.
#[test]
fn publishing_a_version() {
    with_every_call_lost(
        async |_| {},
        async |stage| {
            let base = stage.ledger.base(&release("release-1")).await;
            let base = base.unwrap().unwrap().point;
            drop(stage.publish("child", &base).await);
        },
        async |stage| {
            clean_up(stage).await;
            let base = stage.base().await;
            stage.publish("child", &base).await.unwrap();
            let version = version("child");
            let serves = Serves::Shared {
                version: version.clone(),
            };
            stage.visit(&serves).await.unwrap();
            stage.fleet.retire(&Retire::Version(version)).await.unwrap();
            assert_points(stage, 1).await;
        },
    );
}

/// The points of the main app, its school and `steps`, and `more`.
async fn assert_points(stage: &Stage, more: usize) {
    assert_nothing_is_left(stage).await;
    let points = Points::list(&*stage.platform, &Which::AllOurs).await;
    let mut known = 0;
    for point in points.unwrap() {
        let operation = point.tag.unwrap().operation;
        let operation = stage.ledger.operation(&operation).await.unwrap().unwrap();
        let is_late = stage.has_late_things && operation.state == OperationState::Undone;
        known += usize::from(!is_late);
    }
    assert!((3..=3 + more).contains(&known), "{known} points");
    stage.assert_clean();
}

/// The machines are still there, but which of them can be trusted? The ledger has to say it.
#[test]
fn a_restart_keeps_every_person_on_a_machine_of_their_own() {
    let first = runtime();
    let (stage, open) = first.block_on(async {
        let stage = Stage::new().await;
        for name in ["ana", "bea"] {
            let machine = stage.visit(&fork_of(name)).await.unwrap();
            stage
                .page(&machine, Method::Post, &format!(" of {name}"))
                .await;
        }
        stage.put_idle_to_sleep().await;
        let open = stage.lease(&fork_of("cleo")).await.unwrap();
        (stage, open.machine.clone())
    });
    drop(first);
    let stage = stage.restart();
    runtime().block_on(async {
        for name in ["bea", "ana"] {
            let held = stage.lease(&fork_of(name)).await.unwrap();
            let page = stage.page(&held.machine, Method::Get, "").await;
            assert_eq!(page, format!("the page of steps of {name}"));
        }
        stage.visit(&fork_of("cleo")).await.unwrap();
        clean_up(&stage).await;
        let rows = stage.rows().await;
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|row| row.state != MachineState::Unknown));
        let old = stage.row(&open).await.state;
        assert!(matches!(old, MachineState::Running | MachineState::Gone));
        assert_nothing_is_left(&stage).await;
        stage.assert_clean();
    });
}

/// Nobody asks for this fork again, so only the regular work can finish what it began.
#[test]
fn removing_an_idle_fork() {
    with_every_call_lost(
        async |stage| {
            stage.visit(&fork_of("ana")).await.unwrap();
            stage
                .clock
                .pass(Settings::default().costs.times(0).remove_after.as_secs());
        },
        async |stage| drop(stage.fleet.tidy().await),
        async |stage| {
            stage.fleet.tidy().await.unwrap();
            assert_eq!(stage.rows().await, []);
            assert_nothing_is_left(stage).await;
            stage.assert_clean();
        },
    );
}

/// Otherwise the forks from before a restart would keep their room for ever.
#[test]
fn a_restarted_fleet_takes_care_of_forks_that_nobody_visits() {
    let first = runtime();
    let (stage, machine) = first.block_on(async {
        let stage = Stage::with_room_for(1).await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        (stage, machine)
    });
    drop(first);
    let second = runtime();
    let stage = stage.restart();
    second.block_on(async {
        stage.visit(&fork_of("bea")).await.unwrap();
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep));
        stage.assert_clean();
    });
    drop(second);
    let stage = stage.restart();
    runtime().block_on(async {
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        stage.fleet.tidy().await.unwrap();
        assert_eq!(stage.rows().await, []);
        assert_nothing_is_left(&stage).await;
        stage.assert_clean();
    });
}
