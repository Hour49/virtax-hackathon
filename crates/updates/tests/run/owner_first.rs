//! The owner is asked first, and meanwhile the old version is tested (spec 05, "The owner is asked first").

use crate::held::{HeldProgram, Step, What};
use crate::stage::{BROKEN, GOOD, LOOKS_NEW, Now, Program, Stage, Wish, a_wish, answer, id};
use std::sync::atomic::Ordering;
use yours_core::version::OldVersionSafety::{self, Safe, Unsafe};
use yours_core::version::{UpdateState, VersionResult};
use yours_testkit::run;
use yours_updates::plan::{MOST_ROUNDS, rounds};
use yours_updates::run::{Asks, NotDone, OldVersionCan, OwnerSays, Question, Stands};

/// It comes first in every order, and its first try needs the owner.
const fn asks(tries: &'static [&'static str], old: Option<OldVersionSafety>) -> Wish {
    a_wish("asks", &["pupil-1"], tries, old)
}

const OTHER: Wish = a_wish("other", &["pupil-2"], &[BROKEN, GOOD], Some(Unsafe));

/// The test of an old version has a world while it waits.
fn school(wishes: &[Wish]) -> (Stage, HeldProgram) {
    let stage = Stage::new(wishes);
    stage.old_tests_have_worlds.store(true, Ordering::SeqCst);
    let held = HeldProgram::of(&stage);
    (stage, held)
}

fn stands(stage: &Stage, program: &Program, of: &str) -> Stands {
    let all = run(program.updates.results(&stage.record())).unwrap();
    all.into_iter().find(|one| one.version == id(of)).unwrap()
}

/// What the owner is asked about the last try.
fn question(stage: &Stage, of: &str) -> Question {
    let new = stage.candidate(of).unwrap();
    Question {
        version: id(of),
        new: new.version,
        build: new.build,
    }
}

fn is_old_test(of: &str) -> impl Fn(&[Step]) -> bool {
    move |waiting| waiting.iter().any(|step| step.is(of, What::OldVersion))
}

/// Goes on until the old version of this wish is being tested, and nothing before it is left. The next call
/// begins that test.
fn until_the_old_test(stage: &Stage, held: &HeldProgram, of: &str) {
    for _ in 0..100 {
        let all = run(held.program.updates.results(&stage.record())).unwrap();
        let result = |name| all.iter().find(|one| one.version == id(name));
        let is_asked = result(of).is_some_and(|one| one.result == Some(VersionResult::NeedsPerson));
        let others = result("other").is_none_or(|one| one.result == Some(VersionResult::Passed));
        if is_asked && others {
            return;
        }
        assert_eq!(held.one_call(|_| Some(0)), Some(Now::GoOn));
    }
    panic!("the owner is never asked");
}

/// The answer to the open question while the old version is tested. `then` chooses what goes on after it.
fn answers(
    stage: &Stage,
    held: &HeldProgram,
    is_fine: bool,
    then: impl FnMut(&[Step], bool) -> Option<usize>,
) -> (Option<Now>, Option<Result<(), NotDone>>) {
    until_the_old_test(stage, held, "asks");
    let says = answer(&question(stage, "asks"), is_fine);
    held.one_call_with_an_answer(&says, is_old_test("asks"), then)
}

/// Its question is open while its old version is tested, and that comes last. The owner reads that we are still
/// checking, and what is true when it is over.
#[test]
fn the_question_is_open_before_the_old_version_is_tested() {
    for (old, tests, then) in [
        (Some(Safe), 1, OldVersionCan::Stay),
        (Some(Unsafe), 1, OldVersionCan::NotStay),
        // Nobody finds it out, so nobody may stay on it.
        (None, usize::from(MOST_ROUNDS), OldVersionCan::NotStay),
    ] {
        let (stage, held) = school(&[asks(&[LOOKS_NEW], old), OTHER]);
        let mut tested = 0;
        let now = held.goes_on(|waiting| {
            if is_old_test("asks")(waiting) {
                tested += 1;
                let other = stands(&stage, &held.program, "other").result;
                assert_eq!(other, Some(VersionResult::Passed), "it comes last");
                let expected = Asks {
                    question: question(&stage, "asks"),
                    old_version: OldVersionCan::StillChecking,
                };
                let its = stands(&stage, &held.program, "asks");
                assert_eq!(its.asks, Some(expected), "round {tested}");
            }
            Some(0)
        });
        assert_eq!(
            now,
            Some(Now::WaitsForOwner(vec![question(&stage, "asks")]))
        );
        assert_eq!(tested, tests);
        let its = stands(&stage, &held.program, "asks").asks.unwrap();
        assert_eq!(its.old_version, then, "{old:?}");
        assert_eq!(stands(&stage, &held.program, "other").asks, None);
    }
}

/// Before the comparison there is nothing to ask, and after the answer there is nothing left to ask.
#[test]
fn only_an_open_question_is_shown() {
    let (stage, held) = school(&[asks(&[LOOKS_NEW], Some(Safe))]);
    let mut is_open = false;
    let now = held.goes_on(|waiting| {
        if waiting[0].of == "main" {
            return Some(0);
        }
        let its = stands(&stage, &held.program, "asks");
        let needs_person = its.result == Some(VersionResult::NeedsPerson);
        assert_eq!(its.asks.is_some(), needs_person, "{its:?}");
        is_open |= needs_person;
        Some(0)
    });
    assert!(is_open);
    let Some(Now::WaitsForOwner(questions)) = now else {
        panic!("{now:?}");
    };
    run(held
        .program
        .updates
        .owner_says(&answer(&questions[0], true)))
    .unwrap();
    assert_eq!(stands(&stage, &held.program, "asks").asks, None);
}

/// Then nobody needs the old version. Its test ends at once, its world goes, and the round counts against nobody:
/// if the parent is built again, this version needs a test again.
#[test]
fn a_yes_ends_the_test_of_the_old_version() {
    let (stage, held) = school(&[asks(&[LOOKS_NEW], Some(Unsafe)), OTHER]);
    let old_build = stage.version("asks").build.unwrap().hash;
    let (now, said) = answers(&stage, &held, true, |waiting, is_said| {
        assert!(!is_said, "it goes on after the yes: {waiting:?}");
        None
    });
    assert_eq!(said, Some(Ok(())));
    assert_eq!(now, Some(Now::GoOn));
    assert_eq!(stage.worlds(), 0, "its world is left");
    let record = stage.record();
    assert_eq!(record.versions[&id("asks")].old_version, None);
    assert_eq!(rounds(&record, &id("asks"), &old_build), 0);

    held.to_the_end(|waiting| {
        assert!(!is_old_test("asks")(waiting), "it is tested again");
        0
    });
    assert!(stage.check(&held.program));
    assert_eq!(stage.uses("pupil-1"), "asks, new");
    assert_eq!(stage.uses("pupil-2"), "other, new");
}

/// The old version may be needed now. So its test goes on where it is, and the next try begins after it.
/// Until then nothing gets nearer to the switch.
#[test]
fn a_no_waits_for_the_test_of_the_old_version() {
    let ways: [(&'static [&'static str], _, &str); 3] = [
        (&[LOOKS_NEW, GOOD], Safe, "asks, new"),
        (&[LOOKS_NEW, BROKEN, BROKEN], Safe, "asks, old"),
        (&[LOOKS_NEW, BROKEN, BROKEN], Unsafe, "main"),
    ];
    for (tries, old, uses) in ways {
        let (stage, held) = school(&[asks(tries, Some(old))]);
        let mut waited = false;
        let (now, said) = answers(&stage, &held, false, |waiting, is_said| {
            assert_eq!(waiting.len(), 1, "{waiting:?}");
            assert!(is_old_test("asks")(waiting), "{waiting:?}");
            assert_eq!(stage.record().state, UpdateState::Migrated);
            assert_eq!(stage.worlds(), 1, "it did not begin again");
            assert!(is_said, "the owner has to wait for the test");
            waited = true;
            Some(0)
        });
        assert_eq!((now, said), (Some(Now::GoOn), Some(Ok(()))));
        assert!(waited);
        let its = stage.record().versions[&id("asks")].clone();
        assert_eq!(its.old_version.unwrap().safety, old);

        held.to_the_end(|waiting| {
            assert!(!is_old_test("asks")(waiting), "we know it already");
            0
        });
        assert!(stage.check(&held.program));
        assert_eq!(stage.uses("pupil-1"), uses, "{tries:?}");
    }
}

/// Without an answer the people stay on the old version or not, and nobody knows that yet.
#[test]
fn nobody_goes_on_without_an_answer_while_the_old_version_is_tested() {
    let (stage, held) = school(&[asks(&[LOOKS_NEW], Some(Safe))]);
    until_the_old_test(&stage, &held, "asks");
    let refused = |held: &HeldProgram| {
        let refused = run(held.program.updates.go_without_the_owner());
        assert!(
            matches!(refused, Err(NotDone::Refused(_) | NotDone::Busy)),
            "{refused:?}"
        );
        assert_eq!(stage.record().state, UpdateState::Migrated);
    };
    refused(&held);
    let mut is_tested = false;
    held.one_call(|waiting| {
        assert!(is_old_test("asks")(waiting), "{waiting:?}");
        is_tested = true;
        refused(&held);
        Some(0)
    });
    assert!(is_tested);
    assert_eq!(run(held.program.updates.go_without_the_owner()), Ok(()));
    held.to_the_end(|_| 0);
    assert!(stage.check(&held.program));
    assert_eq!(stage.uses("pupil-1"), "asks, old");
}

/// What is built on it waits for the same answer. So its old version is tested last too, and a yes ends that:
/// now it can be built.
#[test]
fn a_yes_ends_the_test_of_what_is_built_on_it_too() {
    let child = Wish {
        parent: "asks",
        ..a_wish("child", &["pupil-3"], &[GOOD], Some(Unsafe))
    };
    let (stage, held) = school(&[asks(&[LOOKS_NEW], Some(Safe)), child, OTHER]);
    until_the_old_test(&stage, &held, "asks");
    let is_done = || stage.record().versions[&id("asks")].old_version.is_some();
    while !is_done() {
        let of_child = is_old_test("child");
        let now = held.one_call(|waiting| {
            assert!(
                !of_child(waiting),
                "the one that is asked about comes first"
            );
            Some(0)
        });
        assert_eq!(now, Some(Now::GoOn));
    }
    let says = answer(&question(&stage, "asks"), true);
    let (now, said) = held.one_call_with_an_answer(&says, is_old_test("child"), |waiting, _| {
        assert!(!is_old_test("child")(waiting), "it goes on after the yes");
        Some(0)
    });
    assert_eq!((now, said), (Some(Now::GoOn), Some(Ok(()))));
    assert_eq!(stage.worlds(), 0, "its world is left");
    held.to_the_end(|_| 0);
    assert!(stage.check(&held.program));
    assert_eq!(stage.uses("pupil-1"), "asks, new");
    assert_eq!(stage.uses("pupil-3"), "child, new");
}

/// The owner does not have to wait until the other versions are done. Neither the answer nor what the other
/// version found out meanwhile gets lost.
#[test]
fn an_answer_counts_while_another_version_is_tested() {
    for (is_fine, uses) in [(true, "asks, new"), (false, "asks, old")] {
        let (stage, held) = school(&[asks(&[LOOKS_NEW, BROKEN, BROKEN], Some(Safe)), OTHER]);
        while stage.candidate("asks").is_none()
            || stands(&stage, &held.program, "asks").result != Some(VersionResult::NeedsPerson)
        {
            assert_eq!(held.one_call(|_| Some(0)), Some(Now::GoOn));
        }
        assert_eq!(
            stage.candidate("other"),
            None,
            "the question comes too late"
        );
        let says = answer(&question(&stage, "asks"), is_fine);
        let is_built = |waiting: &[Step]| waiting.iter().any(|step| step.is("other", What::Build));
        let (now, said) = held.one_call_with_an_answer(&says, is_built, |_, is_said| {
            assert!(is_said, "the owner has to wait for the other version");
            Some(0)
        });
        assert_eq!((now, said), (Some(Now::GoOn), Some(Ok(()))));
        let answered = stage.candidate("asks").unwrap().owner.unwrap();
        assert_eq!(answered.is_fine, is_fine, "the answer is lost");
        assert!(stage.candidate("other").is_some(), "the new build is lost");
        held.to_the_end(|_| 0);
        assert!(stage.check(&held.program));
        assert_eq!(stage.uses("pupil-1"), uses);
        assert_eq!(stage.uses("pupil-2"), "other, new");
    }
}

/// The yes is in the ledger, and the test of the old version was not ended yet.
#[test]
fn a_yes_is_kept_when_the_program_ends_after_it() {
    let (stage, held) = school(&[asks(&[LOOKS_NEW], Some(Unsafe))]);
    until_the_old_test(&stage, &held, "asks");
    // The program ends while the old version is tested.
    assert_eq!(held.one_call(|_| None), None);
    assert_eq!(stage.worlds(), 1);
    let says: OwnerSays = answer(&question(&stage, "asks"), true);
    assert_eq!(run(held.program.updates.owner_says(&says)), Ok(()));
    drop(held);
    let held = HeldProgram::of(&stage);
    assert_eq!(stage.worlds(), 0);
    held.to_the_end(|waiting| {
        assert!(!is_old_test("asks")(waiting), "nobody needs it any more");
        0
    });
    assert!(stage.check(&held.program));
    assert_eq!(stage.uses("pupil-1"), "asks, new");
}
