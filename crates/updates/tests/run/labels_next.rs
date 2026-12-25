//! Two things that the spec leaves to the code, if a release calls a label something else: what the next question to the AI
//! still hears (spec 05, "The AI never hears of the list"), and when the proof is over.

use crate::labels::{answers, school, steps, with_the_old_text};
use crate::stage::{BREAKS_APP, BROKEN, GOOD};
use yours_core::formats::check::FailureReason::{NotFound, RequestFailed};
use yours_core::ports::versions::LastFailure;
use yours_testkit::answers::check_run;
use yours_testkit::build::looks_for;

/// Only a reason that names a label of the list stays with the owner. "check" is a label here and also a word in the reason,
/// and that names none.
#[test]
fn a_failure_that_names_no_label_still_reaches_the_next_question() {
    for (fault, is_of_its_check) in [(BROKEN, true), (BREAKS_APP, false)] {
        let tries: &'static [&'static str] = vec![fault, GOOD].leak();
        let stage = school(&[steps(tries)], &["steps"]);
        stage.renames(&[("Colour", "Shade"), ("check", "test")]);
        let program = stage.updates();
        assert!(stage.check(&program), "it {fault}");
        let orders = stage.builds.orders();
        let why = orders[1].last_failure.as_ref().unwrap();
        let is_as_expected = matches!(why, LastFailure::CheckFailed(_)) == is_of_its_check;
        assert!(is_as_expected, "it {fault}: {why:?}");
    }
}

/// Each step that gets a new text has said that the old one is gone. What a later step does is no question of labels, so
/// nobody has to wait for it.
#[test]
fn a_step_without_an_answer_after_the_last_new_label_changes_nothing() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let check = stage.version("steps").build.unwrap().check;
    stage.has_check("steps", looks_for(&check, "Done"));
    answers(&stage, |check| {
        let ends = [(1, 3, NotFound), (1, 4, RequestFailed)];
        with_the_old_text(check, || Ok(check_run(check, &ends).unwrap()))
    });
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let proof = "check of steps for Colour without it, in main";
    assert_eq!(stage.times_asked(proof), 1);
}
