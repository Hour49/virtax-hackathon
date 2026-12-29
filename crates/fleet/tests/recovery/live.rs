//! Nothing of the live database is ever removed, whatever its labels say. Losing it loses everything that
//! people saved.

use crate::scene::{Scene, add_operation, made_by, set, things, without_points};
use crate::stage::{Stage, play};
use std::collections::BTreeSet;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::OperationState;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Machines, Networks, Tag};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_fleet::recover::{Part, Thing};
use yours_testkit::build::operation;
use yours_testkit::platform::{PlatformCall, Strange};

const SWITCH: &str = "updates/switch";

async fn fleets_leftover(stage: &Stage) {
    add_operation(stage, "undone", "fleet/fork", OperationState::Undone, None).await;
    set(stage, "undone").await;
}

/// After a switch that was undone, the live database runs in a machine that this switch made.
#[test]
fn it_stays_whatever_became_of_the_operation_that_made_it() {
    for state in [
        None,
        Some(OperationState::Done),
        Some(OperationState::Undone),
    ] {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            if let Some(state) = state {
                add_operation(stage, "the-live-database", SWITCH, state, None).await;
            }
            fleets_leftover(stage).await;
            scene.pass().await;
            assert!(made_by(stage, "undone").await.is_empty());
            let still = made_by(stage, "the-live-database").await;
            assert_eq!(still, scene.database.things, "{state:?}");
        });
    }
}

/// The one before it had its own operation, and is of no use any more. Only its point stays, because
/// nobody can tell whose it is.
#[test]
fn the_machine_that_it_had_before_goes_away() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let undone = OperationState::Undone;
        add_operation(stage, "an-older-switch", SWITCH, undone, None).await;
        let old = set(stage, "an-older-switch").await.things;
        let pass = scene.pass().await;
        assert_eq!(BTreeSet::from_iter(pass.removed), without_points(&old));
        assert!(things(stage).await.is_superset(&scene.database.things));
    });
}

/// Then anything could be it that the fleet did not make itself.
#[test]
fn without_an_answer_only_what_the_fleet_made_is_removed() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let machine = scene.live.0.lock().unwrap().take();
        let undone = OperationState::Undone;
        add_operation(stage, "the-live-database", SWITCH, undone, None).await;
        let other = set(stage, "nobody").await.things;
        fleets_leftover(stage).await;

        let pass = scene.recovery.pass().await;
        let parts: Vec<_> = pass.not_done.into_iter().map(|one| one.what).collect();
        assert_eq!(parts, [Part::LiveDatabase]);
        assert!(made_by(stage, "undone").await.is_empty());
        assert_eq!(made_by(stage, "nobody").await, other);
        let still = made_by(stage, "the-live-database").await;
        assert_eq!(still, scene.database.things);
        assert!(BTreeSet::from_iter(pass.kept).is_superset(&other));

        *scene.live.0.lock().unwrap() = machine;
        scene.pass().await;
        let still = made_by(stage, "nobody").await;
        assert_eq!(still, &other - &without_points(&other));
    });
}

/// Its machine is known, but not which disk and which network it has.
#[test]
fn if_its_own_labels_cannot_be_read_nothing_without_labels_is_removed() {
    play(async {
        let stage = Stage::new().await;
        for call in [PlatformCall::CreateNetwork, PlatformCall::CreateMachine] {
            stage.platform.strange.next(call, Strange::WrongLabels);
        }
        let scene = Scene::on(stage).await;
        let stage = &scene.stage;
        fleets_leftover(stage).await;
        for _ in 0..2 {
            scene.pass().await;
            assert!(made_by(stage, "undone").await.is_empty());
            assert!(things(stage).await.is_superset(&scene.database.things));
        }
    });
}

/// Its disk and its network can carry a label that says "undone", and nobody can tell that they are its.
#[test]
fn if_the_label_of_its_machine_cannot_be_read_only_what_the_fleet_made_is_removed() {
    play(async {
        let stage = Stage::new().await;
        let undone = OperationState::Undone;
        add_operation(&stage, "the-live-database", SWITCH, undone, None).await;
        let wrong = Strange::WrongLabels;
        stage
            .platform
            .strange
            .next(PlatformCall::CreateMachine, wrong);
        let scene = Scene::on(stage).await;
        let stage = &scene.stage;
        fleets_leftover(stage).await;
        let pass = scene.pass().await;
        assert!(made_by(stage, "undone").await.is_empty());
        assert!(things(stage).await.is_superset(&scene.database.things));
        // Its machine is known, and the rest is not explained.
        let network = scene.database.things.iter();
        let mut network = network.filter(|one| matches!(one, Thing::Network(_)));
        assert!(network.all(|one| pass.kept.contains(one)), "{pass:?}");
    });
}

/// The ledger can have it as the database of the live world. That is a reason to spare its disk and its
/// network, and never one to make it `Gone`.
#[test]
fn its_row_in_the_ledger_counts_and_is_never_changed() {
    for is_there in [true, false] {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            // Its network and disk carry other labels than its machine.
            let tag = Tag {
                operation: operation("somebody"),
                step: 0,
            };
            let network = Networks::create(&*stage.platform, &tag).await.unwrap();
            let machine = scene.database.machine.clone();
            let row = MachineRecord {
                world: World::Live,
                purpose: Purpose::Database,
                state: MachineState::Running,
                operation: operation("the-live-database"),
                disk: stage.platform.disk(&machine).unwrap(),
                network: network.clone(),
                last_used: stage.clock.now(),
                sleeps: 0,
                id: machine.clone(),
            };
            stage.ledger.save_machine(&row).await.unwrap();
            if !is_there {
                Machines::remove(&*stage.platform, &machine).await.unwrap();
            }
            fleets_leftover(stage).await;
            let pass = scene.recovery.pass().await;
            assert!(made_by(stage, "undone").await.is_empty());
            assert_eq!(stage.row(&machine).await, row);
            let all = things(stage).await;
            assert!(all.contains(&Thing::Network(network)), "{is_there}");
            assert!(all.contains(&Thing::Disk(row.disk)), "{is_there}");
            // If it is gone, somebody has to hear of it.
            let what = Part::One(Thing::Machine(machine));
            let is_said = pass.not_done.iter().any(|one| one.what == what);
            assert_eq!(is_said, !is_there, "{:?}", pass.not_done);
        });
    }
}

/// In a way back, the old machine goes first, and its disk stays until the new one runs (`LiveMachine`). Until then there
/// is no live database, and its row says `Retiring`.
#[test]
fn its_disk_stays_while_a_way_back_is_not_over() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let machine = scene.live.0.lock().unwrap().take().unwrap();
        let row = MachineRecord {
            world: World::Live,
            purpose: Purpose::Database,
            state: MachineState::Retiring,
            operation: operation("the-live-database"),
            disk: stage.platform.disk(&machine).unwrap(),
            network: stage.platform.network(&machine).unwrap(),
            last_used: stage.clock.now(),
            sleeps: 0,
            id: machine.clone(),
        };
        stage.ledger.save_machine(&row).await.unwrap();
        Machines::remove(&*stage.platform, &machine).await.unwrap();
        scene.recovery.pass().await;
        assert!(things(stage).await.contains(&Thing::Disk(row.disk.clone())));
        assert_eq!(stage.row(&machine).await, row);
    });
}
