//! Three tries, and what counts as passed.

use crate::stage::{
    PARTS, Stage, V, build_work, built, new, next_id, old, old_work, parts_of, records, test_work,
};
use yours_core::serves::AppVersion;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{How, Part, Verdict, VersionResult};
use yours_testkit::build::{person, version, wish};
use yours_updates::plan::{GoesTo, MOST_TRIES, Refused, Then};

const ONE: [crate::stage::Row<'_>; 1] = [("steps", "main", &["ana", "ben"])];
const TWO: [crate::stage::Row<'_>; 2] = [
    ("steps", "main", &["ana"]),
    ("extra", "steps", &["ben", "cleo"]),
];

fn begins(number: u8) -> V {
    V::TryBegins {
        parent: None,
        number,
    }
}

#[test]
fn there_are_three_tries_and_no_fourth() {
    assert_eq!(MOST_TRIES, 3);
    let mut stage = Stage::new(&ONE);
    for number in 1..=3 {
        let build = build_work("steps", None, number);
        assert!(stage.work().contains(&build), "{:?}", stage.work());
        stage.fails("steps", number);
        let then = if number < 3 {
            Then::TryAgain
        } else {
            Then::TellOwnerAndUser
        };
        assert_eq!(stage.decision("steps").then, then);
    }
    stage.old_is("steps", Safe);
    assert_eq!(stage.decision("steps").then, Then::TellOwner);
    assert_eq!(stage.work(), []);
    stage.refuses_of("steps", begins(4), &Refused::NoTryLeft);
}

/// A try that gives no version is a try too.
#[test]
fn a_change_that_cannot_be_used_costs_a_try() {
    let mut stage = Stage::new(&ONE);
    for number in 1..=3 {
        stage.begins("steps", number);
        stage.of("steps", V::NotUsable { number });
        assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    }
    assert_eq!(stage.work(), [old_work("steps")]);
    stage.refuses_of("steps", begins(4), &Refused::NoTryLeft);
}

/// The number is stored before the try begins. After a crash the same try goes on: it is not lost,
/// and it is not free.
#[test]
fn a_try_that_was_cut_off_goes_on_with_its_number() {
    let mut stage = Stage::new(&ONE);
    for number in 1..=3 {
        stage.begins("steps", number);
        let again = build_work("steps", None, number);
        assert!(stage.work().contains(&again), "{:?}", stage.work());
        stage.of("steps", built("steps", number));
        stage.finds("steps", Part::OwnerChecks, Verdict::Failed);
    }
}

#[test]
fn a_try_begins_only_after_the_last_one_failed() {
    let next = Refused::NotTheNextTry;
    let mut stage = Stage::new(&ONE);
    for number in [0, 2, 3] {
        stage.refuses_of("steps", begins(number), &next);
    }
    stage.refuses_of("steps", built("steps", 1), &next);
    stage.refuses_of("steps", V::NotUsable { number: 1 }, &next);
    stage.begins("steps", 1);
    stage.refuses_of("steps", begins(2), &next);
    stage.refuses_of("steps", built("steps", 2), &next);
    stage.of("steps", built("steps", 1));
    stage.refuses_of("steps", V::NotUsable { number: 1 }, &next);
    // Being tested, unsure, waiting for the owner, and passed.
    stage.refuses_of("steps", begins(2), &next);
    stage.finds("steps", Part::Comparison, Verdict::Unsure);
    stage.refuses_of("steps", begins(2), &next);
    stage.all_pass_but("steps", Some(Part::Comparison));
    let mut passed = stage.clone();
    passed.finds("steps", Part::Comparison, Verdict::Passed);
    passed.refuses_of("steps", begins(2), &next);
    stage.finds("steps", Part::Comparison, Verdict::LooksDifferent);
    stage.refuses_of("steps", begins(2), &next);
    stage.finds("steps", Part::Comparison, Verdict::Failed);
    stage.refuses_of("steps", begins(3), &next);
    stage.begins("steps", 2);
    stage.refuses_of("steps", begins(1), &next);
}

/// Each part alone, and the small records of each person: without one of them, nobody is switched.
#[test]
fn a_version_passes_only_with_every_part() {
    for id in ["steps", "extra"] {
        let mut ready = Stage::new(&TWO);
        if id == "extra" {
            ready.passes("steps", 1);
        }
        ready.is_built(id, 1);
        let info = ready.versions.get(&version(id)).unwrap().clone();
        for missing in parts_of(&info.parent) {
            let mut stage = ready.clone();
            stage.all_pass_but(id, Some(missing));
            assert_eq!(stage.result(id), None, "without {missing:?}");
            assert_eq!(stage.goes_to(id), GoesTo::MainApp);
            let left = test_work(id, 1, &[missing], &[]);
            assert!(stage.work().contains(&left), "{:?}", stage.work());
            stage.finds(id, missing, Verdict::Passed);
            assert_eq!(stage.result(id), Some(VersionResult::Passed));
        }
        for missing in &info.people {
            let mut stage = ready.clone();
            for part in parts_of(&info.parent) {
                stage.finds(id, part, Verdict::Passed);
            }
            for person in info.people.iter().filter(|person| *person != missing) {
                let found = records(&new(id, 1), person.as_str(), Verdict::Passed);
                stage.of(id, found);
            }
            assert_eq!(stage.result(id), None, "without {missing}");
            let left = test_work(id, 1, &[], &[missing.as_str()]);
            assert!(stage.work().contains(&left), "{:?}", stage.work());
        }
    }
}

/// Without a parent among the versions, there are no checks of a parent to wait for.
#[test]
fn a_version_on_the_main_app_has_no_checks_of_a_parent() {
    assert_eq!(parts_of(&AppVersion::Main).len(), 3);
    assert_eq!(parts_of(&wish("steps")).len(), PARTS.len());
    let mut stage = Stage::new(&ONE);
    stage.passes("steps", 1);
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
}

/// One failure is enough, and no more tests are needed then.
#[test]
fn one_failure_decides_at_once() {
    for part in PARTS {
        let mut stage = Stage::new(&TWO);
        stage.passes("steps", 1);
        stage.is_built("extra", 1);
        stage.finds("extra", part, Verdict::Failed);
        assert_eq!(stage.result("extra"), Some(VersionResult::Failed));
        let parent = Some(new("steps", 1));
        let work = [build_work("extra", parent, 2), old_work("extra")];
        assert_eq!(stage.work(), work);
    }
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    let lost = records(&new("steps", 1), "ben", Verdict::Failed);
    stage.of("steps", lost);
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
}

/// In any part, or for one person. It costs no try: we test the same build again.
#[test]
fn an_unsure_answer_never_counts_as_passed() {
    for part in parts_of(&AppVersion::Main) {
        let mut stage = Stage::new(&ONE);
        stage.is_built("steps", 1);
        stage.all_pass_but("steps", Some(part));
        stage.finds("steps", part, Verdict::Unsure);
        assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
        assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
        assert_eq!(stage.decision("steps").then, Then::TestAgain);
        let work = [test_work("steps", 1, &[part], &[]), old_work("steps")];
        assert_eq!(stage.work(), work);
        stage.finds("steps", part, Verdict::Passed);
        assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
    }
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    let ben = |verdict| records(&new("steps", 1), "ben", verdict);
    stage.of("steps", ben(Verdict::Unsure));
    for part in parts_of(&AppVersion::Main) {
        stage.finds("steps", part, Verdict::Passed);
    }
    let ana = records(&new("steps", 1), "ana", Verdict::Passed);
    stage.of("steps", ana);
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    stage.of("steps", ben(Verdict::Passed));
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
}

/// Something is unsure and the owner would have to be asked: we find out first.
#[test]
fn the_worst_answer_counts() {
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    stage.all_pass_but("steps", Some(Part::OwnerChecks));
    let found = [
        (Part::OwnerChecks, Verdict::Unsure, VersionResult::Unsure),
        (
            Part::Comparison,
            Verdict::LooksDifferent,
            VersionResult::Unsure,
        ),
        (
            Part::OwnerChecks,
            Verdict::Passed,
            VersionResult::NeedsPerson,
        ),
        (Part::OwnCheck, Verdict::Failed, VersionResult::Failed),
    ];
    for (part, verdict, result) in found {
        stage.finds("steps", part, verdict);
        assert_eq!(stage.result("steps"), Some(result), "{part:?} {verdict:?}");
    }
}

/// A test that gives two answers proves nothing, so the worse one stays, in both orders.
#[test]
fn a_verdict_only_gets_worse() {
    use Verdict::{Failed, LooksDifferent, Passed, Unsure};
    for (first, second, result) in [
        (Failed, Passed, VersionResult::Failed),
        (Passed, Failed, VersionResult::Failed),
        (Failed, Unsure, VersionResult::Failed),
        (LooksDifferent, Passed, VersionResult::NeedsPerson),
        (Passed, Unsure, VersionResult::Passed),
    ] {
        let mut stage = Stage::new(&ONE);
        stage.is_built("steps", 1);
        stage.all_pass_but("steps", Some(Part::Comparison));
        stage.finds("steps", Part::Comparison, first);
        stage.finds("steps", Part::Comparison, second);
        assert_eq!(stage.result("steps"), Some(result), "{first:?}, {second:?}");
    }
    let mut stage = Stage::new(&ONE);
    stage.passes("steps", 1);
    for verdict in [Failed, Passed] {
        stage.of("steps", records(&new("steps", 1), "ana", verdict));
        assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    }
}

/// The answer about the first try arrives after the second was built.
#[test]
fn a_test_of_an_old_build_does_not_count() {
    let mut stage = Stage::new(&ONE);
    stage.fails("steps", 1);
    let first = new("steps", 1);
    let late = [
        V::Found {
            build: first.clone(),
            part: Part::OwnCheck,
            verdict: Verdict::Passed,
        },
        records(&first, "ana", Verdict::Passed),
        crate::stage::owner(&first, true),
    ];
    stage.begins("steps", 2);
    for event in &late {
        stage.refuses_of("steps", event.clone(), &Refused::OtherBuild);
    }
    stage.of("steps", built("steps", 2));
    for event in &late {
        stage.refuses_of("steps", event.clone(), &Refused::OtherBuild);
    }
    let other = V::Built {
        number: 2,
        version: next_id("steps", 2),
        build: first,
        how: How::Rebuilt,
    };
    stage.refuses_of("steps", other, &Refused::OtherBuild);
    let steps = &stage.record.versions[&version("steps")];
    let tries = steps.tries.as_ref().unwrap();
    let yours_core::version::Try::Built(candidate) = &tries.last else {
        panic!("{tries:?}")
    };
    assert!(candidate.found.is_empty() && candidate.records_of.is_empty());
    stage.all_pass_but("steps", None);
    assert_eq!(stage.goes_to("steps"), GoesTo::NewVersion);
}

/// The people see what the last whole try gave, and nobody hears "we gave up" too early.
#[test]
fn while_a_try_runs_the_last_one_counts() {
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    assert_eq!(stage.result("steps"), None);
    stage.of("steps", built("steps", 1));
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    for number in [2, 3] {
        stage.begins("steps", number);
        assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
        assert_eq!(stage.decision("steps").then, Then::TryAgain);
        stage.of("steps", built("steps", number));
        assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
        assert_eq!(stage.decision("steps").then, Then::TryAgain);
        stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    }
    assert_eq!(stage.decision("steps").then, Then::TellOwnerAndUser);
}

/// "A person decides" comes from the comparison, and from its own check if that proves nothing
/// (`tests/plan/proves.rs`).
#[test]
fn the_checks_of_others_and_the_records_ask_nobody() {
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    let verdict = Verdict::LooksDifferent;
    for part in [Part::ParentChecks, Part::OwnerChecks] {
        let build = new("steps", 1);
        let found = V::Found {
            build,
            part,
            verdict,
        };
        stage.refuses_of("steps", found, &Refused::WrongVerdict);
    }
    let event = records(&new("steps", 1), "ana", verdict);
    stage.refuses_of("steps", event, &Refused::WrongVerdict);
}

/// Only for exactly this code. Without a test, and after one bad answer, it is not safe.
#[test]
fn an_old_version_is_safe_only_when_a_test_shows_it() {
    let mut stage = Stage::new(&ONE);
    stage.fails("steps", 1);
    assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
    let other = V::OldVersion {
        build: new("steps", 1),
        safety: Safe,
    };
    stage.refuses_of("steps", other, &Refused::OtherBuild);
    stage.old_is("steps", Safe);
    assert_eq!(stage.goes_to("steps"), GoesTo::OldVersion);

    // The people got another build in the meantime.
    let mut rows = crate::stage::in_use(&ONE);
    rows.get_mut(&version("steps")).unwrap().build = old("something newer");
    let mut changed = stage.clone();
    changed.versions = yours_updates::plan::Versions::new(rows).unwrap();
    assert_eq!(changed.goes_to("steps"), GoesTo::MainApp);

    stage.old_is("steps", Unsafe);
    stage.old_is("steps", Safe);
    assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
    assert_eq!(stage.sends("ana", &wish("steps")), AppVersion::Main);
}

#[test]
fn a_version_that_is_not_there_is_refused() {
    let stage = Stage::new(&ONE);
    stage.refuses_of("gone", begins(1), &Refused::UnknownVersion);
    let person = person("ana");
    let found = V::RecordsOf {
        build: new("gone", 1),
        person,
        verdict: Verdict::Passed,
    };
    stage.refuses_of("gone", found, &Refused::UnknownVersion);
}
