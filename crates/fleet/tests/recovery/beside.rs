//! A pass runs beside people's requests. It holds up nobody, and takes nothing away that is just being
//! made.

use crate::scene::{ALL, Scene, Work, add_operation, begin, made_by, only_the_newest_goes_on, set};
use crate::stage::{Stage, fork_of, play, settle};
use crate::watch::Loses;
use tokio::time::Instant;
use yours_core::operation::OperationState;
use yours_core::ports::platform::Machines;

/// Something for the pass to do in each of its parts.
async fn mess(stage: &Stage) {
    add_operation(stage, "undone", "fleet/fork", OperationState::Undone, None).await;
    set(stage, "undone").await;
    let lost = stage.visit(&fork_of("lost")).await.unwrap();
    let removed = Machines::remove(&*stage.platform, &lost).await;
    removed.unwrap();
}

fn calls_of_a_pass() -> usize {
    let calls = play(async {
        let scene = Scene::new().await;
        mess(&scene.stage).await;
        let before = scene.stage.watch.calls().len();
        scene.pass().await;
        scene.stage.watch.calls().len() - before
    });
    assert!(calls > 10, "{calls}");
    calls
}

/// Bea's fork runs, and Cleo has none yet. Neither waits, not even for a moment.
#[test]
fn a_pass_that_never_ends_holds_up_nobody() {
    for number in 0..calls_of_a_pass() {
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
                stage.visit(&fork_of(name)).await.unwrap();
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
        | Work::RetireMachines
        | Work::RetireVersion
        | Work::RetireRelease
        | Work::RetireWorlds => work.run(stage).await,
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
                mess(stage).await;
                let person = stage.clone();
                let works = begin(stage, number, async move { worked(work, &person).await }).await;
                let recovery = scene.recovery.clone();
                let passes = tokio::spawn(async move { recovery.pass().await });
                only_the_newest_goes_on(stage).await;
                works.await.unwrap();
                passes.await.unwrap();
                assert_all_right(&scene, &format!("{work:?}, after {number} calls")).await;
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
                mess(stage).await;
                let recovery = scene.recovery.clone();
                let passes = begin(stage, number, async move { recovery.pass().await }).await;
                let person = stage.clone();
                let works = tokio::spawn(async move { worked(work, &person).await });
                only_the_newest_goes_on(stage).await;
                passes.await.unwrap();
                works.await.unwrap();
                assert_all_right(&scene, &format!("{work:?}, {number} calls of the pass")).await;
            });
        }
    }
}
