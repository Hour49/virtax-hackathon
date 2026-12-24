//! A pass runs beside people's requests. It holds up nobody, and takes nothing away that is just being
//! made.

use crate::scene::{ALL, Scene, Work, add_operation, begin, made_by, only_the_newest_goes_on, set};
use crate::stage::{Stage, fork_of, play, settle};
use crate::watch::Loses;
use std::time::Duration;
use tokio::time::Instant;
use yours_core::ids::MachineId;
use yours_core::operation::OperationState;
use yours_core::ports::platform::Machines;
use yours_fleet::recover::Pass;

/// Something for the pass to do in each of its parts.
async fn mess(stage: &Stage) -> MachineId {
    add_operation(stage, "undone", "fleet/fork", OperationState::Undone, None).await;
    set(stage, "undone").await;
    let lost = stage.visit(&fork_of("lost")).await.unwrap();
    let removed = Machines::remove(&*stage.platform, &lost).await;
    removed.unwrap();
    lost
}

fn calls_of(work: impl AsyncFn(&Scene)) -> usize {
    play(async {
        let scene = Scene::new().await;
        scene.stage.visit(&fork_of("bea")).await.unwrap();
        mess(&scene.stage).await;
        let before = scene.stage.watch.calls().len();
        work(&scene).await;
        scene.stage.watch.calls().len() - before
    })
}

fn calls_of_a_pass() -> usize {
    let calls = calls_of(async |scene| drop(scene.pass().await));
    assert!(calls > 10, "{calls}");
    calls
}

/// Bea's fork runs, and Cleo has none yet. Neither waits, not even for a moment. `tidy` comes first and
/// has its own tests: it holds the name of the one fork that it looks at.
#[test]
fn a_pass_that_never_ends_holds_up_nobody() {
    let tidy = calls_of(async |scene| scene.stage.fleet.tidy().await.unwrap());
    let all = calls_of_a_pass();
    assert!(all > tidy + 10, "{all}, {tidy}");
    for number in tidy..all {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            stage.visit(&fork_of("bea")).await.unwrap();
            mess(stage).await;
            stage.watch.lose(number, Loses::CrashBefore);
            let recovery = scene.recovery.clone();
            let slow = tokio::spawn(async move { recovery.pass().await });
            settle().await;
            let now = Instant::now();
            for name in ["bea", "cleo"] {
                let visit = stage.visit(&fork_of(name)).await;
                let call = stage.watch.calls().pop();
                assert!(visit.is_ok(), "{name}, call {number}: {visit:?}, {call:?}");
                assert_eq!(Instant::now(), now, "{name}, call {number}");
            }
            slow.abort();
            stage.assert_clean();
        });
    }
}

/// The result of a work that nothing disturbed. Each name stands for one machine or one record.
async fn worked(work: Work, stage: &Stage) {
    match work {
        Work::Start | Work::Wake => {
            stage.visit(&fork_of("ana")).await.unwrap();
        }
        Work::Publish => {
            let base = stage.base().await;
            stage.publish("child", &base).await.unwrap();
        }
        Work::PutToSleep
        | Work::RemoveIdle
        | Work::Workspace
        | Work::BuildBase
        | Work::CopyWorld
        | Work::CopyWorldForTwo
        | Work::RetireMachines
        | Work::RetireOldForks
        | Work::RetireVersion
        | Work::RetireRelease
        | Work::RetireWorlds => work.run(stage).await,
    }
}

/// Only what virtax lost is called lost. While something is retired, its row can name a point that is
/// gone.
fn assert_says_the_truth(pass: &Pass, work: Work, lost: &MachineId, when: &str) {
    let mut machines = pass.lost_machines.iter();
    assert!(machines.all(|one| one == lost), "{when}: {pass:?}");
    if !matches!(work, Work::RetireVersion | Work::RetireRelease) {
        assert_eq!(pass.lost_points, [], "{when}");
    }
}

async fn assert_all_right(scene: &Scene, when: &str) {
    scene.pass().await;
    let left = made_by(&scene.stage, "undone").await;
    assert!(left.is_empty(), "{when}");
    scene.assert_same(when).await;
    scene.assert_works().await;
}

/// The work stops after any number of calls, the pass does all that it can, and the work goes on.
#[test]
fn a_whole_pass_in_the_middle_of_any_work_takes_nothing_away() {
    for work in ALL {
        let calls = play(async {
            let scene = Scene::new().await;
            work.prepare(&scene.stage).await;
            let before = scene.stage.watch.calls().len();
            worked(work, &scene.stage).await;
            scene.stage.watch.calls().len() - before
        });
        for number in 0..calls {
            play(async {
                let scene = Scene::new().await;
                let stage = &scene.stage;
                work.prepare(stage).await;
                let lost = mess(stage).await;
                let person = stage.clone();
                let works = begin(stage, number, async move { worked(work, &person).await }).await;
                let recovery = scene.recovery.clone();
                let passes = tokio::spawn(async move { recovery.pass().await });
                only_the_newest_goes_on(stage).await;
                works.await.unwrap();
                let when = format!("{work:?}, after {number} calls");
                assert_says_the_truth(&passes.await.unwrap(), work, &lost, &when);
                assert_all_right(&scene, &when).await;
            });
        }
    }
}

/// The pass stops after any number of calls, so what it has read is old when it goes on.
#[test]
fn any_work_in_the_middle_of_a_pass_is_not_taken_away() {
    let calls = calls_of_a_pass();
    for work in ALL {
        for number in 0..calls {
            play(async {
                let scene = Scene::new().await;
                let stage = &scene.stage;
                work.prepare(stage).await;
                let lost = mess(stage).await;
                let recovery = scene.recovery.clone();
                let passes = begin(stage, number, async move { recovery.pass().await }).await;
                let person = stage.clone();
                let works = tokio::spawn(async move { worked(work, &person).await });
                only_the_newest_goes_on(stage).await;
                works.await.unwrap();
                let when = format!("{work:?}, {number} calls of the pass");
                assert_says_the_truth(&passes.await.unwrap(), work, &lost, &when);
                assert_all_right(&scene, &when).await;
            });
        }
    }
}

/// The pass has seen what a work made so far, and stops. The work ends, and then the pass goes on. What it
/// saw as half-made is finished now.
#[test]
fn a_work_that_ends_in_the_middle_of_a_pass_keeps_what_it_made() {
    let tidy = calls_of(async |scene| scene.stage.fleet.tidy().await.unwrap());
    let all = calls_of_a_pass();
    for work in [Work::Start, Work::Publish] {
        // The parts of a fork are there from the third call on.
        for before in [4, 8, 12, 16] {
            for number in tidy..all {
                play(async {
                    let scene = Scene::new().await;
                    let stage = &scene.stage;
                    let lost = mess(stage).await;
                    let person = stage.clone();
                    let works = begin(stage, before, async move { worked(work, &person).await });
                    let works = works.await;
                    let recovery = scene.recovery.clone();
                    let passes = tokio::spawn(async move { recovery.pass().await });
                    settle().await;
                    for _ in 0..number {
                        if stage.watch.waiting().len() > 1 {
                            stage.watch.let_go(1);
                            settle().await;
                        }
                    }
                    // Now the work goes on alone, as long as it can. Its next call waits behind
                    // the pass.
                    stage.watch.let_go(0);
                    settle().await;
                    while stage.watch.waiting().len() > 1 {
                        stage.watch.let_go(1);
                        settle().await;
                    }
                    stage.watch.hold(false);
                    works.await.unwrap();
                    let when = format!("{work:?}, {before} calls, {number} of the pass");
                    assert_says_the_truth(&passes.await.unwrap(), work, &lost, &when);
                    assert_all_right(&scene, &when).await;
                });
            }
        }
    }
}

/// A guest that never answers holds up its own work. The pass leaves that alone and does the rest.
#[test]
fn a_work_that_never_ends_holds_up_no_pass() {
    let visit = async |stage: &Stage| drop(stage.visit(&fork_of("lost")).await);
    let calls = calls_of(async |scene| visit(&scene.stage).await);
    assert!(calls > 10, "{calls}");
    for number in 0..calls {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            stage.visit(&fork_of("bea")).await.unwrap();
            mess(stage).await;
            stage.watch.lose(number, Loses::CrashBefore);
            let person = stage.clone();
            let works = tokio::spawn(async move { visit(&person).await });
            settle().await;
            let limit = Duration::from_secs(60);
            let pass = tokio::time::timeout(limit, scene.recovery.pass()).await;
            assert!(pass.is_ok(), "call {number}");
            assert!(made_by(stage, "undone").await.is_empty(), "call {number}");
            works.abort();
        });
    }
}
