//! The program ends at every place of every work, or an answer gets lost there. One pass after it, virtax
//! and the ledger say the same.

use crate::scene::{ALL, Scene, Work};
use crate::stage::{runtime, settle};
use crate::watch::{Call, Loses};
use std::time::Duration;

fn calls_of(work: Work) -> Vec<Call> {
    runtime().block_on(async {
        let scene = Scene::new().await;
        work.prepare(&scene.stage).await;
        let before = scene.stage.watch.calls().len();
        work.run(&scene.stage).await;
        scene.stage.watch.calls().split_off(before)
    })
}

/// Loses the call with this number. If the program does not end there, it ends when the work is over.
fn cut_off(work: Work, number: usize, how: Loses) -> Scene {
    let first = runtime();
    let scene = first.block_on(async {
        let scene = Scene::new().await;
        work.prepare(&scene.stage).await;
        scene.stage.watch.lose(number, how);
        // After a crash nothing comes back, so we stop waiting.
        let limit = Duration::from_secs(600);
        let _ended = tokio::time::timeout(limit, work.run(&scene.stage)).await;
        settle().await;
        scene
    });
    drop(first);
    scene.restart()
}

fn after_a_cut_at_every_call(works: &[Work], ways: &[Loses]) {
    for work in works {
        let calls = calls_of(*work);
        assert!(!calls.is_empty(), "{work:?}");
        for (number, call) in calls.iter().enumerate() {
            for how in ways {
                if *how == Loses::Late && !call.is_making() {
                    continue;
                }
                let when = format!("{work:?}, call {number} `{}`: {how:?}", call.name);
                let scene = cut_off(*work, number, *how);
                runtime().block_on(async {
                    if *how == Loses::Late {
                        // An empty list is no proof. A machine that no list shows can still hold
                        // its disk, and then the pass says that it could not end the operation.
                        scene.recovery.pass().await;
                    } else {
                        scene.pass_after(&when).await;
                        scene.assert_same(&when).await;
                    }
                    scene.stage.platform.late_things_appear();
                    scene.pass_after(&when).await;
                    scene
                        .assert_same(&format!("{when}, once it is there"))
                        .await;
                    let nothing = scene.pass_after(&when).await;
                    assert_eq!(nothing.removed, [], "{when}");
                    scene.assert_works().await;
                });
            }
        }
    }
}

#[test]
fn one_pass_after_a_crash_at_any_place_nothing_is_left() {
    after_a_cut_at_every_call(&ALL, &[Loses::CrashBefore, Loses::CrashAfter]);
}

#[test]
fn what_appears_late_is_removed_when_it_shows_up() {
    after_a_cut_at_every_call(&ALL, &[Loses::Late]);
}

#[test]
fn a_lost_answer_leaves_nothing_behind() {
    after_a_cut_at_every_call(&ALL, &[Loses::NotDone, Loses::Done]);
}
