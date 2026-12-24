//! Parents before children, and what a child does while it waits.

use crate::stage::{Row, Stage, build_work, in_use, new, old_work, test_work};
use std::collections::BTreeSet;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{How, Part, UpdateState, Verdict, VersionResult};
use yours_testkit::build::version;
use yours_updates::plan::{
    Decision, Event, GoesTo, Refused, Then, TreeError, VersionEvent, Versions,
};

/// Shared, personal, and one more level: two are allowed today, and nothing here counts them.
const FAMILY: [Row<'_>; 3] = [
    ("child", "middle", &["ana"]),
    ("middle", "top", &["ben"]),
    ("top", "main", &["cleo"]),
];

const WAITS: Decision = Decision {
    goes_to: GoesTo::MainApp,
    then: Then::WaitForParent,
};

/// Every tree with up to four versions: each hangs on the main app or on any other version.
#[test]
fn every_small_tree_is_sorted_or_refused() {
    let names = ["d", "a", "c", "b"];
    let (mut sorted, mut refused) = (0, 0);
    for count in 0..=names.len() {
        let names = &names[..count];
        for code in 0..(count + 1).pow(u32::try_from(count).unwrap()) {
            let parent_of = |place: usize| {
                let number = code / (count + 1).pow(u32::try_from(place).unwrap()) % (count + 1);
                names.get(number).copied().unwrap_or("main")
            };
            let rows: Vec<Row<'_>> = (0..count)
                .map(|place| (names[place], parent_of(place), &[] as &[&str]))
                .collect();
            let reaches_main = |mut name: &str| {
                for _ in 0..=count {
                    let row = rows.iter().find(|row| row.0 == name);
                    match row {
                        Some(row) => name = row.1,
                        None => return true,
                    }
                }
                false
            };
            let lost: BTreeSet<_> = names
                .iter()
                .filter(|name| !reaches_main(name))
                .map(|name| version(name))
                .collect();
            match Versions::new(in_use(&rows)) {
                Ok(versions) => {
                    assert!(lost.is_empty(), "{rows:?}");
                    let order = versions.parents_first();
                    let place = |name: &str| order.iter().position(|id| id.as_str() == name);
                    assert_eq!(order.len(), count);
                    for (name, parent, _) in &rows {
                        let own = place(name).unwrap();
                        assert!(place(parent).is_none_or(|parent| parent < own), "{rows:?}");
                    }
                    assert_eq!(versions.parents_first(), order);
                    sorted += 1;
                }
                Err(error) => {
                    assert_eq!(error, TreeError::Circle(lost), "{rows:?}");
                    refused += 1;
                }
            }
        }
    }
    // All rooted trees with 0 to 4 named versions: 1 + 1 + 3 + 16 + 125.
    assert_eq!((sorted, refused), (146, 1 + 6 + 48 + 500));
}

#[test]
fn a_parent_that_is_not_there_is_an_error() {
    let rows = in_use(&[("child", "gone", &["ana"])]);
    let missing = TreeError::ParentMissing(version("child"));
    assert_eq!(Versions::new(rows), Err(missing));
}

/// All that can be done, and nothing that has to wait.
#[test]
fn a_child_is_built_on_the_new_build_of_its_parent() {
    let mut stage = Stage::new(&FAMILY);
    assert_eq!(stage.work(), [build_work("top", None, 1)]);
    stage.is_built("top", 1);
    let parts = [Part::OwnCheck, Part::OwnerChecks, Part::Comparison];
    assert_eq!(stage.work(), [test_work("top", 1, &parts, &["cleo"])]);
    stage.all_pass_but("top", None);
    let parent = Some(new("top", 1));
    assert_eq!(stage.work(), [build_work("middle", parent, 1)]);
    stage.is_built("middle", 1);
    let all = &crate::stage::PARTS;
    assert_eq!(stage.work(), [test_work("middle", 1, all, &["ben"])]);
    stage.all_pass_but("middle", None);
    stage.passes("child", 1);
    assert_eq!(stage.work(), []);
    for id in ["top", "middle", "child"] {
        assert_eq!(stage.goes_to(id), GoesTo::NewVersion);
    }
}

/// The parent is not ready, or the caller names another build of it.
#[test]
fn a_child_does_not_begin_on_anything_else() {
    let mut stage = Stage::new(&FAMILY);
    let begins = |parent| VersionEvent::TryBegins { parent, number: 1 };
    let not_ready = Refused::ParentNotReady;
    stage.refuses_of("top", begins(Some(new("middle", 1))), &not_ready);
    stage.refuses_of("middle", begins(None), &not_ready);
    stage.is_built("top", 1);
    stage.refuses_of("middle", begins(Some(new("top", 1))), &not_ready);
    stage.all_pass_but("top", None);
    for wrong in [None, Some(new("top", 2)), Some(crate::stage::old("top"))] {
        stage.refuses_of("middle", begins(wrong), &not_ready);
    }
    stage.begins("middle", 1);
}

/// While the parent is tried again, and after we gave it up. The levels below wait too.
#[test]
fn everyone_below_a_failed_version_waits() {
    let mut stage = Stage::new(&FAMILY);
    for number in 1..=3 {
        stage.fails("top", number);
        for id in ["middle", "child"] {
            assert_eq!(stage.result(id), Some(VersionResult::ParentFailed));
            assert_eq!(stage.decision(id), WAITS);
        }
    }
    assert_eq!(stage.decision("top").then, Then::TellOwnerAndUser);
    // Their old versions can still be safe, so that is all there is to do.
    let old = [old_work("top"), old_work("middle"), old_work("child")];
    assert_eq!(stage.work(), old);
    stage.old_is("child", Safe);
    assert_eq!(stage.goes_to("child"), GoesTo::OldVersion);
    assert_eq!(stage.decision("child").then, Then::WaitForParent);
    assert_eq!(stage.goes_to("middle"), GoesTo::MainApp);
}

/// The second try of the parent is fine, also when that is after the switch.
#[test]
fn a_child_goes_on_when_its_parent_passes_later() {
    for state in [UpdateState::Migrated, UpdateState::Done] {
        let mut stage = Stage::new(&FAMILY);
        stage.fails("top", 1);
        for id in ["top", "middle", "child"] {
            stage.old_is(id, Unsafe);
        }
        stage.goes_on_to(state);
        assert_eq!(stage.work(), [build_work("top", None, 2)]);
        stage.passes("top", 2);
        assert_eq!(stage.result("middle"), None);
        assert_eq!(stage.result("child"), None);
        stage.passes("middle", 1);
        stage.passes("child", 1);
        assert_eq!(stage.goes_to("child"), GoesTo::NewVersion);
    }
}

/// The owner is asked about the parent. A yes lets the child begin, a no keeps it waiting.
#[test]
fn a_child_waits_for_the_owners_answer_about_its_parent() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    assert_eq!(stage.decision("middle"), WAITS);
    assert_eq!(stage.decision("child"), WAITS);
    let mut no = stage.clone();
    no.owner_says("top", false);
    assert_eq!(no.decision("middle"), WAITS);
    stage.owner_says("top", true);
    assert_eq!(stage.result("middle"), None);
    stage.passes("middle", 1);
    assert_eq!(stage.goes_to("middle"), GoesTo::NewVersion);
}

/// The child passed on a build of its parent that nobody uses any more. Its result is old, and its
/// tries begin again, because the failures were not its own.
#[test]
fn a_child_is_built_again_when_its_parent_is() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    stage.owner_says("top", true);
    for number in 1..=2 {
        stage.fails("middle", number);
    }
    stage.passes("middle", 3);
    stage.passes("child", 1);
    // The owner looks again, and changes their mind.
    stage.owner_says("top", false);
    for id in ["middle", "child"] {
        assert_eq!(stage.decision(id), WAITS);
    }
    stage.passes("top", 2);
    assert_eq!(stage.result("middle"), None);
    assert_eq!(stage.result("child"), None);
    let late = VersionEvent::Found {
        build: new("middle", 3),
        part: Part::OwnCheck,
        verdict: Verdict::Passed,
    };
    stage.refuses_of("middle", late, &Refused::OtherBuild);
    let work = build_work("middle", Some(new("top", 2)), 1);
    assert!(stage.work().contains(&work), "{:?}", stage.work());
    stage.begins("middle", 1);
    let built = VersionEvent::Built {
        number: 1,
        version: version("middle-4"),
        build: crate::stage::hash("middle, on the second top"),
        how: How::Rebuilt,
    };
    stage.of("middle", built);
    stage.all_pass_but("middle", None);
    assert_eq!(stage.goes_to("middle"), GoesTo::NewVersion);
    // The child has the same story one level down.
    assert_eq!(stage.result("child"), None);
}

/// The parent got another build while the child was being built. What comes out is for a parent that
/// is gone.
#[test]
fn a_build_on_an_old_parent_is_refused() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    stage.owner_says("top", true);
    stage.begins("middle", 1);
    stage.owner_says("top", false);
    stage.passes("top", 2);
    let not_ready = Refused::ParentNotReady;
    stage.refuses_of("middle", crate::stage::built("middle", 1), &not_ready);
    let unusable = VersionEvent::NotUsable { number: 1 };
    stage.refuses_of("middle", unusable, &not_ready);
    let work = build_work("middle", Some(new("top", 2)), 1);
    assert!(stage.work().contains(&work), "{:?}", stage.work());
}

/// Other branches don't wait for a failed one.
#[test]
fn a_failure_stays_in_its_branch() {
    let mut stage = Stage::new(&[
        ("a", "main", &["ana"]),
        ("a-child", "a", &["ben"]),
        ("b", "main", &["cleo"]),
        ("b-child", "b", &["dora"]),
    ]);
    stage.fails("a", 1);
    stage.passes("b", 1);
    stage.passes("b-child", 1);
    assert_eq!(stage.goes_to("b-child"), GoesTo::NewVersion);
    assert_eq!(stage.decision("a-child"), WAITS);
    let event = Event::Tested {
        without_the_owner: false,
    };
    // Only the old versions of the failed branch are still untested.
    let left = vec![version("a"), version("a-child")];
    stage.refuses(&event, &Refused::StillTesting(left));
}
