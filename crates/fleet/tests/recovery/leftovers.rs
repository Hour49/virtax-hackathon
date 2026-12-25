//! What counts as left over, one rule at a time. In each test something else is left over too, so a
//! recovery that does nothing passes none of them.

use crate::scene::{
    Scene, Work, add_operation, begin, made_by, only_the_newest_goes_on, set, things,
    without_points,
};
use crate::stage::{Stage, app, fork_of, play, runtime, settle};
use crate::watch::Loses;
use std::collections::BTreeSet;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::OperationState;
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{Networks, Points, Tag, Which};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_fleet::recover::Thing;
use yours_testkit::build::{file, operation, release, version};
use yours_testkit::platform::{PlatformCall, Strange};

/// A machine of a fork that was undone, as it is when it appears late.
async fn leftover(stage: &Stage) -> BTreeSet<Thing> {
    add_operation(stage, "undone", "fleet/fork", OperationState::Undone, None).await;
    set(stage, "undone").await.things
}

#[test]
fn whatever_an_undone_operation_of_the_fleet_made_goes_away() {
    play(async {
        let scene = Scene::new().await;
        let left = leftover(&scene.stage).await;
        let pass = scene.pass().await;
        assert_eq!(BTreeSet::from_iter(pass.removed), left);
        assert_eq!(pass.kept, []);
        scene.assert_same("after it").await;
        scene.assert_works().await;
    });
}

/// Its machine is gone in the ledger, and here it is again with all that it had.
#[test]
fn a_row_that_is_gone_keeps_nothing() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        add_operation(stage, "old", "fleet/fork", OperationState::Done, None).await;
        let old = set(stage, "old").await;
        let row = MachineRecord {
            world: World::Live,
            purpose: Purpose::App(fork_of("ana")),
            state: MachineState::Gone,
            operation: operation("old"),
            disk: stage.platform.disk(&old.machine).unwrap(),
            network: stage.platform.network(&old.machine).unwrap(),
            last_used: stage.clock.now(),
            sleeps: 0,
            id: old.machine,
        };
        stage.ledger.save_machine(&row).await.unwrap();
        let pass = scene.pass().await;
        assert_eq!(BTreeSet::from_iter(pass.removed), old.things);
    });
}

/// It takes room, an address, a network and a disk, and no list of ours shows it.
#[test]
fn what_does_not_have_our_mark_is_never_touched() {
    play(async {
        let scene = Scene::new().await;
        let (platform, size) = (
            &scene.stage.platform,
            yours_fleet::machines::Settings::default().app,
        );
        let before: BTreeSet<_> = platform.everything().into_iter().collect();
        let yours_core::formats::release::AppSource::Image { reference } = app("a") else {
            unreachable!("it is an image")
        };
        let machine = platform.add_foreign_machine(&reference, size).unwrap();
        platform.add_foreign_point(&machine).unwrap();
        let with: BTreeSet<_> = platform.everything().into_iter().collect();
        assert_eq!(with.len(), before.len() + 4);
        leftover(&scene.stage).await;
        scene.pass().await;
        assert_eq!(BTreeSet::from_iter(platform.everything()), with);
    });
}

/// virtax made two of something, and the answer named one.
#[test]
fn what_is_there_twice_stays_once() {
    for call in [
        PlatformCall::Fork,
        PlatformCall::CopyBootDisk,
        PlatformCall::CreateNetwork,
    ] {
        play(async {
            let scene = Scene::new().await;
            scene.stage.platform.strange.next(call, Strange::Twice);
            let person = scene.stage.lease(&fork_of("ana")).await.unwrap();
            let count = things(&scene.stage).await.len();
            let pass = scene.pass().await;
            let doubles = if call == PlatformCall::Fork { 2 } else { 1 };
            assert_eq!(pass.removed.len(), doubles, "{call:?}: {pass:?}");
            assert_eq!(things(&scene.stage).await.len(), count - doubles);
            scene.assert_same("after it").await;
            // Ana was on it the whole time.
            let ana = scene.stage.lease(&fork_of("ana")).await.unwrap();
            assert_eq!(ana.machine, person.machine);
            scene.stage.assert_clean();
        });
    }
}

#[test]
fn a_clean_point_that_is_there_twice_stays_once() {
    play(async {
        let stage = Stage::empty();
        let twice = Strange::Twice;
        stage.platform.strange.next(PlatformCall::Capture, twice);
        // The school is captured by hand, and is not what this is about.
        let school = stage.school("release-1").await;
        stage.platform.strange.next(PlatformCall::Capture, twice);
        let base = stage.base().await;
        let scene = Scene::on(stage).await;
        let pass = scene.pass().await;
        assert_eq!(pass.removed.len(), 1, "{pass:?}");
        let left = things(&scene.stage).await;
        assert!(left.contains(&Thing::Point(base.clone())));
        assert!(left.contains(&Thing::Point(school)));
        scene.stage.publish("steps", &base).await.unwrap();
        scene.assert_works().await;
    });
}

/// The other packages end their own operations, and find their points through them, also when they are
/// done: the copy that an update is tested on, or a test school.
#[test]
fn an_operation_of_somebody_else_keeps_what_it_made_until_it_is_undone() {
    for state in [
        OperationState::Open,
        OperationState::Undoing,
        OperationState::Done,
        OperationState::Undone,
    ] {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            let left = leftover(stage).await;
            add_operation(stage, "copy", "updates/copy", state, None).await;
            let set = set(stage, "copy").await.things;
            let pass = scene.pass().await;
            assert!(made_by(stage, "undone").await.is_empty(), "{state:?}");
            let still = made_by(stage, "copy").await;
            if state == OperationState::Undone {
                // Its point could be one of the live database.
                assert_eq!(still, &set - &without_points(&set), "{state:?}");
                assert_eq!(BTreeSet::from_iter(pass.kept), still);
            } else {
                assert_eq!(still, set, "{state:?}");
                assert_eq!(BTreeSet::from_iter(pass.removed), left);
            }
        });
    }
}

/// The plan is always in the ledger first. So this is from a ledger that is lost, and only a point could
/// be of the live database: the machine of that is known.
#[test]
fn of_an_operation_that_the_ledger_does_not_know_only_points_stay() {
    play(async {
        let scene = Scene::new().await;
        let set = set(&scene.stage, "nobody").await.things;
        let pass = scene.pass().await;
        let still = made_by(&scene.stage, "nobody").await;
        assert_eq!(BTreeSet::from_iter(pass.removed), without_points(&set));
        assert_eq!(still, &set - &without_points(&set));
        assert!(still.is_subset(&BTreeSet::from_iter(pass.kept)));
    });
}

async fn unreadable_network(stage: &Stage) -> Thing {
    let strange = &stage.platform.strange;
    strange.next(PlatformCall::CreateNetwork, Strange::WrongLabels);
    let tag = Tag {
        operation: operation("unreadable"),
        step: 0,
    };
    Thing::Network(Networks::create(&*stage.platform, &tag).await.unwrap())
}

#[test]
fn what_has_our_mark_and_no_readable_label_goes_when_nothing_is_being_made() {
    play(async {
        let scene = Scene::new().await;
        let network = unreadable_network(&scene.stage).await;
        assert_eq!(scene.pass().await.removed, [network]);
        scene.assert_same("after it").await;
    });
}

/// It could be the point that an update goes back to.
#[test]
fn a_point_without_a_readable_label_stays() {
    play(async {
        let stage = Stage::new().await;
        let wrong = Strange::WrongLabels;
        stage.platform.strange.next(PlatformCall::Capture, wrong);
        let point = set(&stage, "unreadable").await.things.into_iter();
        let point: Vec<_> = point.filter(|one| matches!(one, Thing::Point(_))).collect();
        let scene = Scene::on(stage).await;
        leftover(&scene.stage).await;
        let pass = scene.pass().await;
        assert!(made_by(&scene.stage, "undone").await.is_empty());
        assert_eq!(pass.kept, point);
        assert!(things(&scene.stage).await.contains(&point[0]));
    });
}

/// Nobody can see whose it is. So it waits until all operations are over that were open when it was
/// first seen, and not for the ones that began later: there is always one.
#[test]
fn what_has_no_readable_label_waits_for_the_operations_that_could_have_made_it() {
    play(async {
        let scene = Scene::new().await;
        let stage = &scene.stage;
        let open = OperationState::Open;
        add_operation(stage, "early", "updates/copy", open, None).await;
        let network = unreadable_network(stage).await;
        for _ in 0..2 {
            let pass = scene.pass().await;
            assert_eq!(pass.removed, []);
            assert!(pass.kept.contains(&network));
        }
        add_operation(stage, "later", "updates/copy", open, None).await;
        let done = OperationState::Done;
        let ended = stage.ledger.set_state(&operation("early"), done).await;
        ended.unwrap();
        assert_eq!(scene.pass().await.removed, [network]);
    });
}

/// The label of a new network can't be read. While the fork is being made, and after it, it stays.
#[test]
fn a_fork_keeps_a_network_whose_label_cannot_be_read() {
    let calls = play(async {
        let scene = Scene::new().await;
        let before = scene.stage.watch.calls().len();
        scene.stage.visit(&fork_of("ana")).await.unwrap();
        scene.stage.watch.calls().len() - before
    });
    for number in 0..calls {
        play(async {
            let scene = Scene::new().await;
            let stage = &scene.stage;
            let wrong = Strange::WrongLabels;
            stage
                .platform
                .strange
                .next(PlatformCall::CreateNetwork, wrong);
            let person = stage.clone();
            let starts = begin(
                stage,
                number,
                async move { person.visit(&fork_of("ana")).await },
            );
            let starts = starts.await;
            let recovery = scene.recovery.clone();
            let passes = tokio::spawn(async move { recovery.pass().await });
            only_the_newest_goes_on(stage).await;
            let machine = starts.await.unwrap().unwrap();
            passes.await.unwrap();
            leftover(stage).await;
            scene.pass().await;
            assert!(made_by(stage, "undone").await.is_empty());
            let network = stage.row(&machine).await.network;
            let all = things(stage).await;
            assert!(all.contains(&Thing::Network(network)), "after {number}");
            scene.assert_same("in the end").await;
            stage.assert_clean();
        });
    }
}

/// A new version's clean point, before its record says so.
fn unsaved(also: impl AsyncFn(&Stage, &yours_core::ids::PointId)) -> (Scene, Thing) {
    let first = runtime();
    let (scene, point) = first.block_on(async {
        let scene = Scene::new().await;
        let build = NewBuild {
            version: version("child"),
            parent: scene.stage.base().await,
            files: vec![file("pages/steps.php", "a new page")],
        };
        let point = scene.stage.fleet.publish(&build).await.unwrap();
        leftover(&scene.stage).await;
        // Whoever asked for it is about to save the record.
        let pass = scene.pass().await;
        assert!(!pass.removed.is_empty());
        assert!(
            things(&scene.stage)
                .await
                .contains(&Thing::Point(point.clone()))
        );
        also(&scene.stage, &point).await;
        (scene, Thing::Point(point))
    });
    drop(first);
    (scene.restart(), point)
}

/// The operation of `publish` is done in the ledger, and `publish` has not heard of it yet.
#[test]
fn a_new_versions_point_stays_while_publish_is_about_to_answer() {
    let calls = play(async {
        let scene = Scene::new().await;
        let before = scene.stage.watch.calls().len();
        Work::Publish.run(&scene.stage).await;
        let calls = scene.stage.watch.calls().split_off(before);
        let last = calls.iter().rposition(|one| one.name == "set an operation");
        last.unwrap()
    });
    play(async {
        let scene = Scene::new().await;
        let stage = scene.stage.clone();
        let known = things(&stage).await;
        stage.watch.lose(calls, Loses::CrashAfter);
        let works = tokio::spawn(async move { Work::Publish.run(&stage).await });
        settle().await;
        let stage = &scene.stage;
        assert_eq!(stage.ledger.open_operations().await.unwrap(), []);
        let new = &things(stage).await - &known;
        assert_eq!(new.len(), 1, "{new:?}");
        leftover(stage).await;
        scene.pass().await;
        assert!(made_by(stage, "undone").await.is_empty());
        assert!(things(stage).await.is_superset(&new));
        works.abort();
    });
}

/// Whoever asked for it is gone, and nothing names it.
#[test]
fn a_new_versions_point_that_nobody_saved_goes_after_a_restart() {
    let (scene, point) = unsaved(async |_, _| {});
    play(async {
        assert_eq!(scene.pass().await.removed, [point]);
        scene.assert_same("after it").await;
    });
}

/// The build of a wish goes on after a restart, and has the point as the result of a step.
#[test]
fn a_new_versions_point_stays_while_an_open_operation_names_it() {
    let (scene, point) = unsaved(async |stage, point| {
        let open = OperationState::Open;
        add_operation(stage, "wish", "wishes/accept", open, Some(point)).await;
    });
    play(async {
        // The first pass is at start, when nobody had time to go on with the wish.
        let pass = scene.pass().await;
        assert_eq!(pass.removed, []);
        assert!(things(&scene.stage).await.contains(&point));
        let undone = OperationState::Undone;
        let wish = operation("wish");
        let ended = scene.stage.ledger.set_state(&wish, undone);
        ended.await.unwrap();
        assert_eq!(scene.pass().await.removed, [point]);
    });
}

/// The base of a release has a point and a school that nothing else names.
#[test]
fn the_points_of_a_release_stay_as_long_as_its_row() {
    play(async {
        let scene = Scene::new().await;
        leftover(&scene.stage).await;
        scene.pass().await;
        let ledger = &scene.stage.ledger;
        let base = ledger.base(&release("release-1")).await.unwrap().unwrap();
        let points = Points::list(&*scene.stage.platform, &Which::AllOurs).await;
        let points: Vec<_> = points.unwrap().into_iter().map(|one| one.id).collect();
        assert!(points.contains(&base.point) && points.contains(&base.school));
        scene.assert_same("after it").await;
    });
}
