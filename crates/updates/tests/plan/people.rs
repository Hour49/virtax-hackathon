//! Where everyone goes at the switch.

use crate::stage::{Stage, new, records};
use yours_core::ports::live::{LiveStore, ReleaseState, Switch};
use yours_core::serves::{AppVersion, World};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, Verdict};
use yours_testkit::build::{operation, person, release, school_time, version, wish};
use yours_testkit::live::FakeLive;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_updates::plan::people;

/// One person for each way that a version can go.
fn a_mixed_update() -> Stage {
    let mut stage = Stage::new(&[
        ("passes", "main", &["ana", "ben"]),
        ("fails-safe", "main", &["cleo"]),
        ("fails", "main", &["dora"]),
        ("waits", "fails-safe", &["emil"]),
        ("asks", "main", &["finn"]),
        ("unsure", "main", &["gus"]),
    ]);
    stage.passes("passes", 1);
    stage.fails("fails-safe", 1);
    stage.fails("fails", 1);
    stage.looks_different("asks", 1);
    stage.is_built("unsure", 1);
    stage.all_pass_but("unsure", Some(Part::OwnCheck));
    stage.finds("unsure", Part::OwnCheck, Verdict::Unsure);
    for id in ["fails-safe", "waits", "asks"] {
        stage.old_is(id, Safe);
    }
    for id in ["fails", "unsure"] {
        stage.old_is(id, Unsafe);
    }
    stage
}

#[test]
fn everyone_is_named_once_and_in_order() {
    let stage = a_mixed_update();
    let row = |name: &str, uses: AppVersion| (person(name), uses);
    let before = [
        row("zoe", AppVersion::Main),
        row("ana", wish("passes")),
        row("cleo", wish("fails-safe")),
        row("dora", wish("fails")),
        row("emil", wish("waits")),
        row("ben", wish("passes")),
        row("finn", wish("asks")),
        row("gus", wish("unsure")),
        // Nobody tested this one: it was accepted after the copy.
        row("hans", wish("brand-new")),
    ];
    let after = [
        row("zoe", AppVersion::Main),
        row("ana", wish("passes-1")),
        row("cleo", wish("fails-safe")),
        row("dora", AppVersion::Main),
        row("emil", wish("waits")),
        row("ben", wish("passes-1")),
        row("finn", wish("asks")),
        row("gus", AppVersion::Main),
        row("hans", AppVersion::Main),
    ];
    assert_eq!(people(&stage.record, &stage.versions, &before), after);
    assert_eq!(people(&stage.record, &stage.versions, &[]), []);
}

/// Their own records were not looked for in the new build. The others go on.
#[test]
fn whoever_joined_after_the_tests_stays_behind() {
    for (safety, goes_to) in [(Safe, wish("passes")), (Unsafe, AppVersion::Main)] {
        let mut stage = a_mixed_update();
        stage.old_is("passes", safety);
        assert_eq!(stage.sends("late", &wish("passes")), goes_to);
        assert_eq!(stage.sends("ana", &wish("passes")), wish("passes-1"));
        let build = new("passes", 1);
        let unsure = records(&build, "late", Verdict::Unsure);
        stage.of("passes", unsure);
        assert_eq!(stage.sends("late", &wish("passes")), goes_to);
        let found = records(&build, "late", Verdict::Passed);
        stage.of("passes", found);
        assert_eq!(stage.sends("late", &wish("passes")), wish("passes-1"));
    }
}

/// Somebody who joined late has lost records. That is about them: the version still passes for those
/// that it was tested for.
#[test]
fn lost_records_of_a_late_person_stop_only_them() {
    let mut stage = a_mixed_update();
    stage.old_is("passes", Safe);
    let lost = records(&new("passes", 1), "late", Verdict::Failed);
    stage.of("passes", lost);
    assert_eq!(stage.sends("late", &wish("passes")), wish("passes"));
    assert_eq!(stage.sends("ana", &wish("passes")), wish("passes-1"));
}

/// The live database accepts the list: nobody is missing, and everyone has a new epoch.
#[test]
fn the_list_fits_the_switch() {
    let live = FakeLive::new(School::invented(), release("release-1"));
    let mut stage = Stage::new(&[("steps", "main", &["pupil-1"])]);
    stage.passes("steps", 1);
    let world = World::Live;
    run(async {
        let ana = person("pupil-1");
        let to = yours_core::ports::live::AccessChange::MoveTo(wish("steps"));
        let moved = live.change_access(&world, &ana, &to, school_time());
        moved.await.unwrap();
        live.close_gate(&world).await.unwrap();
        let before = live.everyone(&world).await.unwrap();
        let rows: Vec<_> = before
            .iter()
            .map(|(person, access)| (person.clone(), access.version().clone()))
            .collect();
        let switch = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: people(&stage.record, &stage.versions, &rows),
        };
        live.switch(&world, &switch).await.unwrap();
        let after = live.everyone(&world).await.unwrap();
        for ((name, before), (_, after)) in before.iter().zip(&after) {
            assert!(after.epoch() > before.epoch());
            let is_ana = *name == ana;
            let goes_to = if is_ana {
                AppVersion::Wish(version("steps-1"))
            } else {
                AppVersion::Main
            };
            assert_eq!(*after.version(), goes_to, "{name}");
        }
    });
}
