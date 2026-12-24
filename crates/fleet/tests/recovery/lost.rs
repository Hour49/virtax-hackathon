//! The other direction: the ledger has it, and virtax does not.

use crate::scene::{Scene, operation_of, things};
use crate::stage::{fork_of, play};
use yours_core::machine::MachineState;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Machines, Points};
use yours_fleet::recover::Thing;
use yours_testkit::build::version;

#[test]
fn a_machine_that_virtax_lost_is_gone_in_the_ledger_too() {
    for sleeps in [false, true] {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            let machine = stage.visit(&fork_of("ana")).await.unwrap();
            if sleeps {
                stage.put_idle_to_sleep().await;
            }
            let bea = stage.visit(&fork_of("bea")).await.unwrap();
            let removed = Machines::remove(&*stage.platform, &machine).await;
            removed.unwrap();
            let pass = scene.pass().await;
            assert_eq!(pass.lost_machines, [machine.clone()], "{sleeps}");
            assert_eq!(stage.row(&machine).await.state, MachineState::Gone);
            assert_eq!(stage.row(&bea).await.state, MachineState::Running);
            scene.assert_same("after it").await;
            let new = stage.visit(&fork_of("ana")).await.unwrap();
            assert_ne!(new, machine);
            let (old, new) = (
                operation_of(stage, &machine).await,
                operation_of(stage, &new).await,
            );
            assert_ne!(old, new);
            stage.assert_clean();
        });
    }
}

/// Making the point again needs the wish or the release, and the recovery has neither.
#[test]
fn a_point_that_virtax_lost_is_named_and_its_version_stays_as_it_is() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let steps = version("steps");
        let before = stage.ledger.version(&steps).await.unwrap().unwrap();
        let point = before.build.clone().unwrap().clean_point;
        let removed = Points::remove(&*stage.platform, &point).await;
        removed.unwrap();
        let known = things(stage).await;
        assert!(!known.contains(&Thing::Point(point.clone())));
        for _ in 0..2 {
            assert_eq!(scene.pass().await.lost_points, [point.clone()]);
        }
        let after = stage.ledger.version(&steps).await.unwrap().unwrap();
        assert_eq!(after, before);
        assert_eq!(things(stage).await, known);
    });
}
