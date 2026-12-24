//! Requests that meet each other, and a machine that is going to sleep.

use crate::orders::actors::{Actor, actor};
use crate::orders::in_every_order;
use crate::stage::{Held, Stage, fork_of, play, settle};
use std::sync::{Arc, Mutex};
use yours_core::ids::MachineId;
use yours_core::machine::MachineState;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::platform::{Machines, Phase, Which};
use yours_fleet::machines::Settings;

type Got = Arc<Mutex<Vec<MachineId>>>;

/// A request that uses its machine for a while, and must get one.
fn request(name: &'static str, stage: &Stage, got: &Got) -> Actor {
    let (stage, got) = (stage.clone(), got.clone());
    actor(name, async move {
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        stage.watch.turn(format!("{name} has its answer")).await;
        let phase = stage.phase(&held.machine).await;
        assert_eq!(phase, Ok(Phase::Running), "{name} is still being answered");
        got.lock().unwrap().push(held.machine.clone());
        held.finish();
    })
}

fn tidy(stage: &Stage) -> Actor {
    let stage = stage.clone();
    actor("the regular work", async move {
        stage.fleet.tidy().await.unwrap();
    })
}

async fn forks(stage: &Stage) -> usize {
    let all = Machines::list(&*stage.platform, &Which::AllOurs).await;
    all.unwrap().len()
}

/// The worst mistake: a machine sleeps while somebody's request is in it.
#[test]
fn a_request_and_going_to_sleep_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage
            .clock
            .pass(Settings::default().costs.times(0).sleep_after.as_secs());
        let got = Got::default();
        let actors = vec![tidy(&stage), request("the request", &stage, &got)];
        order.play(&stage, actors).await;
        assert_eq!(*got.lock().unwrap(), [machine], "it was not replaced");
        assert!(stage.watch.count("sleep") <= 1);
        assert!(stage.watch.count("wake") <= 1);
        assert_eq!(forks(&stage).await, 1);
        // Whatever happened, the next request is answered.
        stage.visit(&fork_of("ana")).await.unwrap();
        stage.assert_clean();
    });
}

/// The first lease is open from the start, the second one comes at any time.
#[test]
fn the_last_of_two_leases_decides() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        let got = Got::default();
        let first = actor("the end of the first", async move { held.finish() });
        let second = request("the second", &stage, &got);
        order.play(&stage, vec![tidy(&stage), first, second]).await;
        stage.visit(&fork_of("ana")).await.unwrap();
        assert_eq!(forks(&stage).await, 1);
        stage.assert_clean();
    });
}

/// It was idle for so long that it is removed, and just then the person comes back.
#[test]
fn a_request_and_the_removal_of_an_idle_fork_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        stage.visit(&fork_of("ana")).await.unwrap();
        stage.put_idle_to_sleep().await;
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        let got = Got::default();
        let actors = vec![tidy(&stage), request("the request", &stage, &got)];
        order.play(&stage, actors).await;
        assert_eq!(forks(&stage).await, 1);
        let states: Vec<_> = stage.rows().await.iter().map(|row| row.state).collect();
        assert_eq!(states, [MachineState::Running]);
        stage.assert_clean();
    });
}

#[test]
fn one_sleeping_fork_is_woken_once_for_everybody() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage.put_idle_to_sleep().await;
        let got = Got::default();
        let names = ["the first", "the second", "the third"];
        let actors = names.map(|name| request(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        assert_eq!(*got.lock().unwrap(), vec![machine; 3]);
        assert_eq!(stage.watch.count("wake"), 1);
    });
}

#[test]
fn a_missing_fork_is_made_once_for_everybody() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let before = stage.watch.count("fork");
        let got = Got::default();
        let names = ["the first", "the second"];
        let actors = names.map(|name| request(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        let got = got.lock().unwrap().clone();
        assert_eq!(got[0], got[1]);
        assert_eq!(stage.watch.count("fork") - before, 1);
        assert_eq!(forks(&stage).await, 1);
    });
}

/// The lease itself says whose machine it is: see `Stage::lease_in`.
#[test]
fn two_people_at_once_never_get_the_same_machine() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let got = Got::default();
        let actors = ["ana", "bea"].map(|name| {
            let (stage, got) = (stage.clone(), got.clone());
            actor(name, async move {
                let held = stage.lease(&fork_of(name)).await.unwrap();
                got.lock().unwrap().push(held.machine.clone());
                held.finish();
            })
        });
        order.play(&stage, actors.into()).await;
        let got = got.lock().unwrap().clone();
        assert_ne!(got[0], got[1]);
    });
}

#[test]
fn fifty_requests_share_one_wake() {
    play(async {
        let stage = Stage::new().await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage.put_idle_to_sleep().await;
        let requests: Vec<_> = (0..50)
            .map(|_| {
                let stage = stage.clone();
                tokio::spawn(async move { stage.lease(&fork_of("ana")).await })
            })
            .collect();
        let mut all: Vec<Held> = Vec::new();
        for request in requests {
            all.push(request.await.unwrap().unwrap());
        }
        assert!(all.iter().all(|held| held.machine == machine));
        assert_eq!(stage.watch.count("wake"), 1);
        stage.assert_clean();
    });
}

/// The browser is closed at any moment. Nothing may be left behind, and no lease stays open.
#[test]
fn a_request_that_is_cancelled_at_any_moment_leaves_no_lease_and_no_second_fork() {
    for was_asleep in [false, true] {
        // More calls than any start needs. It ends when the request ended before it was cancelled.
        for calls in 0..500 {
            let is_over = play(async {
                let stage = Stage::new().await;
                if was_asleep {
                    stage.visit(&fork_of("ana")).await.unwrap();
                    stage.put_idle_to_sleep().await;
                }
                stage.watch.hold(true);
                let person = stage.clone();
                let request = tokio::spawn(async move { person.lease(&fork_of("ana")).await });
                for _ in 0..calls {
                    settle().await;
                    if !stage.watch.waiting().is_empty() {
                        stage.watch.let_go(0);
                    }
                }
                settle().await;
                let is_over = request.is_finished();
                request.abort();
                drop(request.await);
                stage.watch.hold(false);
                settle().await;

                let machine = stage.visit(&fork_of("ana")).await.unwrap();
                // A start that nobody waited for is finished or taken back, not doubled.
                assert_eq!(stage.rows().await.len(), 1, "after {calls} calls");
                stage.put_idle_to_sleep().await;
                assert_eq!(
                    stage.phase(&machine).await,
                    Ok(Phase::Asleep),
                    "a lease is still open after {calls} calls"
                );
                stage.assert_clean();
                is_over
            });
            if is_over {
                break;
            }
            assert!(calls < 499, "the request never ended");
        }
    }
}

/// What is not built has no machine, also when many ask.
#[test]
fn a_request_for_what_was_not_built_starts_nothing() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        let nobody = yours_testkit::build::main_app("release-9");
        let lease = stage.lease(&nobody).await;
        assert_eq!(lease.err(), Some(FleetError::NotBuilt));
        assert_eq!(stage.platform.everything(), before);
        stage.assert_clean();
    });
}
