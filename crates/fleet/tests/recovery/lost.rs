//! The other direction: the ledger has it, and virtax does not.

use crate::scene::{Scene, begin, operation_of, things};
use crate::stage::{fork_of, play, settle};
use std::collections::BTreeSet;
use std::slice::from_ref;
use tokio::time::Instant;
use yours_core::machine::MachineState;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Machines, Points};
use yours_fleet::recover::{NotDone, Part, Thing};
use yours_testkit::build::{release, version};
use yours_testkit::platform::{PlatformCall, PlatformFault};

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
            assert_eq!(pass.lost_machines, from_ref(&machine), "{sleeps}");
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

/// Whoever is on it waits for nothing any more, so nobody waits for them.
#[test]
fn an_open_lease_on_a_machine_that_virtax_lost_holds_up_no_pass() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let ana = stage.lease(&fork_of("ana")).await.unwrap();
        let removed = Machines::remove(&*stage.platform, &ana.machine).await;
        removed.unwrap();
        let before = Instant::now();
        assert_eq!(scene.pass().await.lost_machines, from_ref(&ana.machine));
        assert_eq!(Instant::now(), before);
        ana.finish();
        scene.assert_same("after it").await;
    });
}

/// A list is old when the ledger is read. So a machine that it does not show is asked, and only a clear
/// answer counts.
#[test]
fn a_machine_that_is_newer_than_the_list_is_not_lost() {
    for has_answer in [true, false] {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            let before = stage.watch.count("list disks");
            let recovery = scene.recovery.clone();
            let passes = begin(stage, 0, async move { recovery.pass().await }).await;
            while stage.watch.count("list disks") == before {
                stage.watch.let_go(0);
                settle().await;
            }
            let person = stage.clone();
            let starts = tokio::spawn(async move { person.visit(&fork_of("ana")).await });
            settle().await;
            while stage.watch.waiting().len() > 1 {
                stage.watch.let_go(1);
                settle().await;
            }
            let machine = starts.await.unwrap().unwrap();
            if !has_answer {
                let faults = &stage.platform.faults;
                faults.next(PlatformCall::Phase, PlatformFault::Lost);
            }
            stage.watch.hold(false);
            let pass = passes.await.unwrap();
            assert_eq!(stage.platform.faults.left(), 0, "nobody asked");
            assert_eq!(pass.lost_machines, []);
            assert_eq!(stage.row(&machine).await.state, MachineState::Running);
            let parts: Vec<_> = pass.not_done.into_iter().map(|one| one.what).collect();
            let unclear = Part::One(Thing::Machine(machine));
            assert_eq!(parts, if has_answer { vec![] } else { vec![unclear] });
        });
    }
}

/// Without a test school, no wish of this release can be checked.
#[test]
fn the_points_of_a_release_that_virtax_lost_are_named() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let base = stage.ledger.base(&release("release-1")).await;
        let base = base.unwrap().unwrap();
        for point in [&base.point, &base.school] {
            let removed = Points::remove(&*stage.platform, point).await;
            removed.unwrap();
        }
        let faults = &stage.platform.faults;
        faults.next(PlatformCall::PointReady, PlatformFault::Lost);
        // One does not say how it is, and the other is lost.
        let pass = scene.recovery.pass().await;
        let [
            NotDone {
                what: Part::One(Thing::Point(unclear)),
                ..
            },
        ] = pass.not_done.as_slice()
        else {
            panic!("{pass:?}")
        };
        let mut both = pass.lost_points.clone();
        both.push(unclear.clone());
        let expected = BTreeSet::from([base.point, base.school]);
        assert_eq!(both.len(), 2);
        assert_eq!(BTreeSet::from_iter(both), expected);
        let lost = scene.pass().await.lost_points;
        assert_eq!(BTreeSet::from_iter(lost), expected);
    });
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
            assert_eq!(scene.pass().await.lost_points, from_ref(&point));
        }
        let after = stage.ledger.version(&steps).await.unwrap().unwrap();
        assert_eq!(after, before);
        assert_eq!(things(stage).await, known);
    });
}
