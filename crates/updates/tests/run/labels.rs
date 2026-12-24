//! A release calls a label something else, and each build is tested by the check that fits its own release (spec 05, "A
//! label that the release calls something else"). What comes before a try is in `labels_proof`.

use crate::crash::{at_every_place, first};
use crate::stage::{
    BROKEN, GOOD, Now, Program, Stage, Wish, Without, a_wish, is_missing, no_answer,
};
use std::sync::atomic::Ordering;
use yours_core::formats::check::{Check, FailureReason, SavedCheck};
use yours_core::ids::BuildHash;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::versions::{CheckError, CheckRun};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Build, UpdateState};
use yours_testkit::answers::check_run;
use yours_testkit::build::{looks_for, release, renamed};
use yours_testkit::run;
use yours_updates::plan::MOST_GOES;

/// Its old version is safe, so a look at who uses what shows whether it came along.
pub const fn steps(tries: &'static [&'static str]) -> Wish {
    a_wish("steps", &["pupil-1"], tries, Some(Safe))
}

/// Somebody else, who has to come along whatever happens to `steps`.
pub const OTHER: Wish = a_wish("good", &["pupil-2"], &[GOOD], Some(Unsafe));

pub fn has(check: &Check, label: &str) -> bool {
    let steps = serde_json::to_string(&check.scenes).unwrap();
    steps.contains(&format!("\"label\":\"{label}\""))
}

/// How a check that looks for "Colour" ends in the new app that its wish is not in. One that looks for "Shade", or for
/// no label, ends there as it should.
pub fn with_the_old_text(
    check: &Check,
    ends: impl FnOnce() -> Result<CheckRun, CheckError>,
) -> Result<CheckRun, CheckError> {
    if has(check, "Colour") {
        ends()
    } else {
        is_missing(check)
    }
}

/// The third step looks for it, and the app has "Shade" there.
pub fn is_gone(check: &Check) -> Result<CheckRun, CheckError> {
    let fails = &[(1, 3, FailureReason::NotFound)];
    with_the_old_text(check, || Ok(check_run(check, fails).unwrap()))
}

/// The new release calls "Colour" now "Shade", and the checks of these wishes look for it in their third step.
pub fn school(wishes: &[Wish], look_for_it: &[&str]) -> Stage {
    let stage = Stage::new(wishes);
    stage.renames(&[("Colour", "Shade")]);
    for id in look_for_it {
        let check = stage.version(id).build.unwrap().check;
        stage.has_check(id, looks_for(&check, "Colour"));
    }
    answers(&stage, is_gone);
    stage
}

pub fn answers(stage: &Stage, without: Without) {
    *stage.without.lock().unwrap() = without;
}

/// The plain new app is tested, and no version is built yet.
pub fn before_the_versions(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Migrated {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

fn new_build(stage: &Stage, id: &str) -> Build {
    let new = stage.candidate(id).unwrap().version;
    stage.version(new.as_str()).build.unwrap()
}

fn old_check(stage: &Stage, id: &str) -> SavedCheck {
    stage.version(id).build.unwrap().check
}

/// Everything that is asked, in its order. Only the question before the try and the old worlds have the old text.
#[test]
fn every_build_is_tested_by_the_check_of_its_own_release() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let expected = [
        "the owner's check on main",
        "the new app with itself",
        "check of steps for Colour without it, in main",
        "check of steps for Shade on steps",
        "check of steps for Shade without it, in main",
        "the owner's check on steps",
        "comparison of steps with main: old for Colour, new for Shade",
        "records of pupil-1 in steps",
    ];
    assert_eq!(stage.asked(), expected);
}

#[test]
fn a_try_is_ordered_with_the_new_text_and_its_build_keeps_it() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let old = stage.version("steps").build;
    let expected = renamed(&old_check(&stage, "steps"), "Colour", "Shade");
    let program = before_the_versions(&stage);
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0].check, expected);
    assert_eq!(new_build(&stage, "steps").check, expected);
    assert_eq!(orders[0].old.build, old);
    let still = stage.version("steps").build;
    assert_eq!(still, old, "the old one is still for its release");
}

/// With the old text, a right version would fail here.
#[test]
fn a_new_build_is_asked_its_own_check_with_the_new_text() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    stage.updates();
    assert_eq!(stage.times_asked("check of steps for Shade on steps"), 1);
    assert_eq!(stage.times_asked("check of steps for Colour on steps"), 0);
}

/// Only the first of the three looks for the label, so nothing else can show that a check came from an old row.
#[test]
fn the_checks_of_its_parents_are_those_of_the_new_ones() {
    let on = |id, parent, people| Wish {
        parent,
        ..a_wish(id, people, &[GOOD], Some(Safe))
    };
    let wishes = [
        on("first", "main", &["pupil-1"]),
        on("second", "first", &["pupil-2"]),
        on("third", "second", &["pupil-3"]),
    ];
    let stage = school(&wishes, &["first"]);
    let program = stage.updates();
    assert!(stage.check(&program));
    for on in ["second", "third"] {
        let asked = |label| stage.times_asked(&format!("check of first for {label} on {on}"));
        assert_eq!((asked("Shade"), asked("Colour")), (1, 0), "on {on}");
    }
}

/// With the old text in the new worlds, neither of them could send the form, and a broken version would count as "the
/// same". With the new text in the old ones, right versions would fail.
#[test]
fn the_comparison_gets_the_check_of_each_side() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    stage.updates();
    let asked = stage.asked().into_iter();
    let compared: Vec<_> = asked.filter(|one| one.starts_with("comparison")).collect();
    let expected = "comparison of steps with main: old for Colour, new for Shade";
    assert_eq!(compared, [expected]);
}

/// The list says what is new since the release before. An older check can mean another field with the same text.
#[test]
fn a_version_that_is_on_an_older_release_keeps_its_text() {
    let stage = school(&[steps(&[GOOD]), OTHER], &["steps", "good"]);
    stage.change_version("steps", |record| {
        record.build.as_mut().unwrap().release = release("release-0");
    });
    let [older, before] = ["steps", "good"].map(|id| old_check(&stage, id));
    let program = stage.updates();
    assert!(stage.check(&program));
    let checks = stage.builds.orders().into_iter();
    let checks: Vec<_> = checks
        .map(|order| (order.old.id.to_string(), order.check))
        .collect();
    let expected = [
        ("good".to_owned(), renamed(&before, "Colour", "Shade")),
        ("steps".to_owned(), older),
    ];
    for one in expected {
        assert!(checks.contains(&one), "{}", one.0);
    }
    // After the build, as for every wish, and not before it.
    let without = "check of steps for Colour without it, in main";
    assert_eq!(stage.times_asked(without), 1);
}

/// An update before this one has put a label in, and this release calls that one something else again.
#[test]
fn a_label_can_get_another_text_a_second_time() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let once = renamed(&old_check(&stage, "steps"), "Colour", "Shade");
    stage.has_check("steps", once.clone());
    stage.renames(&[("Shade", "Width")]);
    answers(&stage, |check| {
        let fails = &[(1, 3, FailureReason::NotFound)];
        if has(check, "Shade") {
            Ok(check_run(check, fails).unwrap())
        } else {
            is_missing(check)
        }
    });
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let expected = renamed(&once, "Shade", "Width");
    assert_eq!(stage.builds.orders()[0].check, expected);
    let before = "check of steps for Shade without it, in main";
    assert_eq!(stage.times_asked(before), 1, "the old check as it ran");
    assert_eq!(stage.times_asked("check of steps for Width on steps"), 1);
}

/// They belong to the release that the update goes to. (`Release::label_renames` refuses a list whose old text one of
/// them still looks for, so with a real release this can't happen.)
#[test]
fn the_owners_checks_run_as_they_are_written() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    stage.change_release(|new| {
        let check = SavedCheck::from(new.owner_checks.remove(0));
        new.owner_checks
            .push(looks_for(&check, "Colour").to_run().clone());
    });
    let program = stage.updates();
    assert!(stage.check(&program));
    let asked = stage.asked().into_iter();
    let owners: Vec<_> = asked.filter(|one| one.starts_with("the owner's")).collect();
    let expected = ["main", "steps"].map(|on| format!("the owner's check for Colour on {on}"));
    assert_eq!(owners, expected);
}

/// Only the order says by which check a build is tested. With another one, a wrong version could pass, so nothing of it
/// is stored. It is a mistake of ours, and nobody loses a try for it.
#[test]
fn a_build_that_comes_back_with_another_check_is_not_stored() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    stage.trouble.another_check.store(true, Ordering::SeqCst);
    let program = before_the_versions(&stage);
    for _ in 0..2 * MOST_GOES {
        let now = run(program.updates.go_on());
        assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
        assert_eq!(stage.goes("steps"), 0, "it is given back");
        assert_eq!(stage.candidate("steps"), None);
        let rows = run(stage.ledger.versions()).unwrap().into_iter();
        let built: Vec<_> = rows.filter(|row| row.build.is_some()).collect();
        assert_eq!(built.len(), 1, "only the old one");
    }
    let asked = stage.asked().into_iter();
    let tested: Vec<_> = asked.filter(|one| one.contains(" on steps")).collect();
    assert_eq!(tested, [""; 0]);
    stage.trouble.another_check.store(false, Ordering::SeqCst);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// A release never changes. If somebody changes its folder all the same, a build that is there is tested to its end by
/// the check that it has. The first round says nothing, so everything is asked again in the second.
#[test]
fn another_list_between_two_rounds_changes_nothing_for_a_build() {
    let top = steps(&[GOOD]);
    let child = Wish {
        parent: "steps",
        ..a_wish("child", &["pupil-2"], &[GOOD], Some(Safe))
    };
    let stage = school(&[top, child], &["steps", "child"]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("child").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    // Its own check, that of its parent, and the comparison.
    for _ in 0..2 {
        stage.checks.faults.next((), no_answer());
    }
    stage.four_way.faults.next((), no_answer());
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.rounds("child"), 1);
    stage.renames(&[("Colour", "Width")]);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-2"), "child, new");
    for (what, times) in [
        ("check of child for Shade on child", 1),
        ("check of steps for Shade on child", 1),
        (
            "comparison of child with steps: old for Colour, new for Shade",
            1,
        ),
    ] {
        assert_eq!(stage.times_asked(what), times, "{what}");
    }
    let asked = stage.asked();
    assert!(!asked.iter().any(|one| one.contains("Width")), "{asked:?}");
}

/// The hash covers the parent, the files and the check with its labels.
fn hashes(stage: &Stage) -> [(BuildHash, SavedCheck); 2] {
    ["top", "child"].map(|id| {
        let new = new_build(stage, id);
        (new.hash, new.check)
    })
}

/// The program ends at every place, and another one goes on. It builds what the first one would have built, and no build
/// is tested with the old text.
#[test]
fn an_end_at_any_place_leaves_the_same_builds_with_the_same_labels() {
    const SCHOOL: [Wish; 2] = [
        a_wish("top", &["pupil-1"], &[BROKEN, GOOD], Some(Unsafe)),
        Wish {
            parent: "top",
            ..a_wish("child", &["pupil-2"], &[GOOD], None)
        },
    ];
    let begun = || school(&SCHOOL, &["top", "child"]);
    let undisturbed = begun();
    undisturbed.updates();
    let expected = hashes(&undisturbed);
    for (_, check) in &expected {
        assert_eq!(check.labels().len(), 1, "it has the label");
    }
    let switched = std::sync::atomic::AtomicUsize::new(0);
    at_every_place(|place| {
        let stage = begun();
        if !first(&stage, place) {
            return false;
        }
        let program = stage.repair();
        if run(stage.ledger.updates()).unwrap().is_empty() {
            stage.nothing_is_left();
            return true;
        }
        if stage.check(&program) {
            assert_eq!(hashes(&stage), expected, "place {place}");
            assert_eq!(stage.uses("pupil-1"), "top, new", "place {place}");
            assert_eq!(stage.uses("pupil-2"), "child, new", "place {place}");
            switched.fetch_add(1, Ordering::Relaxed);
        }
        let is_wrong = |asked: &String| {
            asked.contains("Colour on ")
                || asked.contains("new for Colour")
                || asked.contains("old for Shade")
        };
        let wrong = stage.asked().into_iter().find(is_wrong);
        assert_eq!(wrong, None, "place {place}");
        true
    });
    assert!(switched.into_inner() > 100, "the update ended too early");
}

/// The entry of a release that nothing looks for changes nothing: no world more, and the same check.
#[test]
fn a_check_that_looks_for_no_such_label_stays_and_costs_nothing() {
    let stage = school(&[steps(&[GOOD])], &[]);
    let check = looks_for(&old_check(&stage, "steps"), "Size");
    stage.has_check("steps", check.clone());
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.builds.orders()[0].check, check);
    let without = "check of steps for Size without it, in main";
    assert_eq!(stage.times_asked(without), 1, "only after the build");
}
