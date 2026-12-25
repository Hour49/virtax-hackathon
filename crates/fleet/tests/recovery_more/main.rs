//! What the building of the recovery added to `tests/recovery`, on the same stage and scene.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../recovery/scene.rs"]
mod scene;
#[allow(dead_code)]
#[path = "../machines/stage.rs"]
mod stage;
#[allow(dead_code)]
#[path = "../machines/watch.rs"]
mod watch;

use scene::{Scene, begin};
use stage::{fork_of, play, settle};
use yours_core::machine::MachineState;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::Machines;
use yours_fleet::machines::Settings;
use yours_fleet::recover::{Part, Thing};
use yours_testkit::platform::{PlatformCall, PlatformFault};

/// Somebody removes the machine while the pass asks virtax for it. Then virtax has lost nothing.
#[test]
fn a_machine_that_was_removed_during_the_pass_is_not_called_lost() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        let removed = Machines::remove(&*stage.platform, &machine).await;
        removed.unwrap();
        let before = stage.watch.count("phase");
        let recovery = scene.recovery.clone();
        let passes = begin(stage, 0, async move { recovery.pass().await }).await;
        while stage.watch.count("phase") == before {
            stage.watch.let_go(0);
            settle().await;
        }
        let mut row = stage.row(&machine).await;
        row.state = MachineState::Gone;
        Ledger::save_machine(&*stage.ledger, &row).await.unwrap();
        stage.watch.hold(false);
        let pass = passes.await.unwrap();
        assert_eq!((pass.lost_machines, pass.not_done), (vec![], vec![]));
    });
}

/// Our own removal got no answer from virtax, and is not over. That is not a loss.
#[test]
fn a_machine_that_we_are_removing_ourselves_is_not_called_lost() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        let faults = &stage.platform.faults;
        // The second try gets no answer either.
        faults.next(PlatformCall::RemoveMachine, PlatformFault::LostButDone);
        faults.next(PlatformCall::RemoveMachine, PlatformFault::Lost);
        let pass = scene.recovery.pass().await;
        assert_eq!(pass.lost_machines, []);
        let parts: Vec<_> = pass.not_done.into_iter().map(|one| one.what).collect();
        let this = Part::One(Thing::Machine(machine));
        assert_eq!(parts, [Part::Operations, this]);
        assert_eq!(scene.pass().await.lost_machines, []);
        scene.assert_same("after the next pass").await;
    });
}
