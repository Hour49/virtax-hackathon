//! One thing fails, and the rest goes on. What was not looked at is in the result.

use crate::scene::{Scene, add_operation, made_by, set, things};
use crate::stage::{fork_of, play};
use crate::watch::Loses;
use std::collections::BTreeSet;
use yours_core::machine::MachineState;
use yours_core::operation::OperationState;
use yours_core::ports::platform::Machines;
use yours_fleet::recover::{Part, Thing};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};

/// Two sets that are left over, a machine that virtax lost, and Bea's, which is fine.
async fn mess() -> Scene {
    let scene = Scene::new().await;
    let stage = &scene.stage;
    let lost = stage.visit(&fork_of("ana")).await.unwrap();
    stage.visit(&fork_of("bea")).await.unwrap();
    let removed = Machines::remove(&*stage.platform, &lost).await;
    removed.unwrap();
    for id in ["first", "second"] {
        add_operation(stage, id, "fleet/fork", OperationState::Undone, None).await;
        set(stage, id).await;
    }
    scene
}

fn is_kind(thing: &Thing, list: PlatformCall) -> bool {
    match thing {
        Thing::Machine(_) => list == PlatformCall::ListMachines,
        Thing::Disk(_) => list == PlatformCall::ListDisks,
        Thing::Network(_) => list == PlatformCall::ListNetworks,
        Thing::Point(_) => list == PlatformCall::ListPoints,
    }
}

/// "Nothing left" would be a lie.
#[test]
fn a_list_that_fails_is_named_and_the_others_are_worked_on() {
    for (list, part) in [
        (PlatformCall::ListMachines, Part::Machines),
        (PlatformCall::ListDisks, Part::Disks),
        (PlatformCall::ListNetworks, Part::Networks),
        (PlatformCall::ListPoints, Part::Points),
    ] {
        play(async {
            let scene = mess().await;
            let stage = &scene.stage;
            let left = made_by(stage, "first").await;
            stage.platform.faults.next(list, PlatformFault::Lost);
            let pass = scene.recovery.pass().await;
            let named = pass.not_done.iter().any(|one| one.what == part);
            assert!(named, "{part:?} is not in {:?}", pass.not_done);
            for thing in left {
                let is_there = things(stage).await.contains(&thing);
                if is_kind(&thing, list) {
                    assert!(is_there, "{thing:?} was never listed");
                } else if list != PlatformCall::ListMachines || matches!(thing, Thing::Point(_)) {
                    assert!(!is_there, "{part:?} failed, and {thing:?} is left");
                }
            }
            scene.pass().await;
            scene.assert_same("after the next pass").await;
            scene.assert_works().await;
        });
    }
}

#[test]
fn one_thing_that_cannot_be_removed_does_not_stop_the_rest() {
    for call in [
        PlatformCall::RemoveMachine,
        PlatformCall::RemoveDisk,
        PlatformCall::RemoveNetwork,
        PlatformCall::RemovePoint,
    ] {
        play(async {
            let scene = mess().await;
            let stage = &scene.stage;
            let faults = &stage.platform.faults;
            faults.next(call, PlatformFault::Refused);
            let pass = scene.recovery.pass().await;
            assert_eq!(faults.left(), 0);
            assert!(!pass.not_done.is_empty(), "{call:?}");
            // At most the one, and what a machine that stays still holds.
            let mut still = made_by(stage, "first").await;
            still.extend(made_by(stage, "second").await);
            let most = if call == PlatformCall::RemoveMachine {
                3
            } else {
                1
            };
            assert!(still.len() <= most, "{call:?}: {still:?}");
            for thing in &still {
                let what = Part::One(thing.clone());
                let is_named = pass.not_done.iter().any(|one| one.what == what);
                assert!(is_named, "{thing:?} is left and not named");
                assert!(!pass.removed.contains(thing));
            }
            scene.pass().await;
            scene.assert_same("after the next pass").await;
        });
    }
}

/// Whatever call of a pass gets no answer: what is known stays, and the next pass does what is left. The
/// result says that something was not done, unless a second try did it.
#[test]
fn any_call_without_an_answer_shows_and_harms_nothing() {
    let calls = play(async {
        let scene = mess().await;
        let before = scene.stage.watch.calls().len();
        scene.pass().await;
        scene.stage.watch.calls().split_off(before)
    });
    assert!(calls.len() > 10, "{}", calls.len());
    for (number, call) in calls.iter().enumerate() {
        play(async {
            let scene = mess().await;
            let stage = &scene.stage;
            let mut left = made_by(stage, "first").await;
            left.extend(made_by(stage, "second").await);
            let known = &things(stage).await - &left;
            stage.watch.lose(number, Loses::NotDone);
            let pass = scene.recovery.pass().await;
            let when = format!("call {number} `{}`", call.name);
            if pass.not_done.is_empty() {
                scene.assert_same(&when).await;
            }
            let ana: BTreeSet<_> = parts_of_the_lost(&scene).await;
            let gone = &(&known - &things(stage).await) - &ana;
            assert!(gone.is_empty(), "{when}: {gone:?}");
            scene.pass().await;
            scene.assert_same(&when).await;
            scene.assert_works().await;
        });
    }
}

/// The disk and the network of the machine that virtax lost.
async fn parts_of_the_lost(scene: &Scene) -> BTreeSet<Thing> {
    use yours_core::ports::ledger::Ledger;
    let rows = scene.stage.ledger.machines().await.unwrap();
    let first = rows.into_iter().next().unwrap();
    [Thing::Disk(first.disk), Thing::Network(first.network)].into()
}

/// Then nothing can be told from anything.
#[test]
fn without_the_ledger_nothing_is_removed() {
    for fault in [LedgerFault::Fails, LedgerFault::Damaged] {
        play(async {
            let scene = mess().await;
            let stage = &scene.stage;
            let before = things(stage).await;
            for _ in 0..50 {
                stage.ledger.faults.next(LedgerCall::Read, fault);
                stage.ledger.faults.next(LedgerCall::ReadOperation, fault);
            }
            let removals = stage.watch.count("remove a machine");
            let pass = scene.recovery.pass().await;
            assert!(pass.not_done.iter().any(|one| one.what == Part::Ledger));
            assert_eq!(pass.removed, []);
            assert_eq!(things(stage).await, before);
            assert_eq!(stage.watch.count("remove a machine"), removals);
        });
    }
}

/// `tidy` fails on one fork, and what is left over is removed all the same.
#[test]
fn an_operation_that_cannot_end_is_named_and_the_rest_is_compared() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage.platform.break_machine(&machine).unwrap();
        let mut row = stage.row(&machine).await;
        row.state = MachineState::Unknown;
        yours_core::ports::ledger::Ledger::save_machine(&*stage.ledger, &row)
            .await
            .unwrap();
        add_operation(stage, "first", "fleet/fork", OperationState::Undone, None).await;
        set(stage, "first").await;
        stage
            .platform
            .faults
            .next(PlatformCall::Phase, PlatformFault::Lost);
        let pass = scene.recovery.pass().await;
        let parts: Vec<_> = pass.not_done.into_iter().map(|one| one.what).collect();
        assert_eq!(parts, [Part::Operations]);
        assert!(made_by(stage, "first").await.is_empty());
        scene.pass().await;
        scene.assert_same("after the next pass").await;
    });
}
