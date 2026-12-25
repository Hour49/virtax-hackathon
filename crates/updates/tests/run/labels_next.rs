//! What the spec leaves to the code, if a release calls a label something else: what the next question to the AI still hears
//! (spec 05, "The AI never hears of the list"), when the proof is over, and what it does with a scene that is full.

use crate::labels::{answers, school, steps, with_the_old_text};
use crate::labels_proof::{
    PARENTS, each_try, failures, is_left_behind, on, proofs, still_there, updates,
};
use crate::stage::{BREAKS_APP, BROKEN, GOOD, Stage};
use serde_json::{Value, json};
use yours_core::formats::check::FailureReason::{NotFound, RequestFailed};
use yours_core::formats::check::{Action, Check, FailureReason, SavedCheck, Step};
use yours_core::ports::versions::LastFailure;
use yours_steps::form;
use yours_testkit::answers::check_run;
use yours_testkit::build::looks_for;
use yours_updates::plan::MOST_GOES;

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

/// The check of `steps` has one scene with these steps.
fn does(stage: &Stage, its_steps: Vec<Value>) {
    let check = stage.version("steps").build.unwrap().check;
    let mut check = serde_json::to_value(&check).unwrap();
    check["scenes"][0]["steps"] = its_steps.into();
    let check: SavedCheck = serde_json::from_value(check).unwrap();
    stage.has_check("steps", check);
}

fn sends(form: Value) -> Vec<Value> {
    let is_fine = json!({ "expect_status": 200 });
    let submit = json!({ "submit": form });
    vec![json!({ "open": "/" }), is_fine.clone(), submit, is_fine]
}

/// A scene has room for 50 steps, and the form with the label alone is one more. Without room for it, nobody ever knows
/// whether the old text is there. So the version stays behind, and nobody else waits for it for ever.
#[test]
fn a_scene_that_is_full_does_not_stop_the_update() {
    let form =
        json!({ "form": { "label": "Save" }, "fields": [{ "label": "Colour", "value": "green" }] });
    for parent in PARENTS {
        for (length, has_room) in [(49, true), (50, false)] {
            let what = format!("{length} steps, on {parent}");
            let stage = school(&on(parent, &[GOOD; 3]), &[]);
            let mut its_steps = sends(form.clone());
            its_steps.resize(length, json!({ "expect_status": 200 }));
            does(&stage, its_steps);
            let program = stage.program();
            stage.begins(&program);
            let pauses = program.goes_on_after_each_pause();
            assert_eq!(proofs(&stage, parent), usize::from(has_room), "{what}");
            if has_room {
                assert!(stage.check(&program), "{what}");
                assert_eq!(stage.uses("pupil-1"), "steps, new", "{what}");
            } else {
                assert!(pauses <= usize::from(MOST_GOES), "{what}: {pauses}");
                is_left_behind(&stage, &program, &what);
            }
        }
    }
}

/// The new app still has the old text at its field, and the new one on its button.
fn ends_at_the_old_field(check: &Check) -> Option<(u64, u64, FailureReason)> {
    let page = "<!doctype html><main><h1>Find a leaf</h1><form method=\"post\">\
                <label>Colour <input name=\"text\"></label><button>Shade</button></form></main>";
    let page = yours_pages::read(page.as_bytes()).ok().unwrap();
    let mut steps = (1..).zip(check.scenes.as_slice()[0].steps.as_slice());
    steps.find_map(|(number, step)| {
        let Step::Do(Action::Submit(submit)) = step else {
            return None;
        };
        match form::fill(&page, submit, &mut vec![]) {
            Ok(_) => None,
            Err(form::NotFilled::Failed(reason)) => Some((1, number, reason)),
            Err(why @ form::NotFilled::FieldTwice(_)) => panic!("{why:?}"),
        }
    })
}

/// In a search, the field and the button often have the same text, and one entry of the list is about both. Or the field
/// is what finds the form, and the wish has brought a button. No button may speak for the field.
#[test]
fn a_missing_button_does_not_hide_a_field_with_the_old_text() {
    let field = json!({ "label": "Colour", "value": "green" });
    let same_text = json!({
        "form": { "heading": "Find a leaf" }, "fields": [field], "button": "Colour",
    });
    let of_the_wish = json!({
        "form": { "label": "Colour" }, "fields": [], "button": "Keep as a draft",
    });
    for (what, form) in [("the same text", same_text), ("of the wish", of_the_wish)] {
        let stage = school(&on("main", &[GOOD; 3]), &[]);
        does(&stage, sends(form));
        answers(&stage, |check| {
            with_the_old_text(check, || {
                let fails: Vec<_> = ends_at_the_old_field(check).into_iter().collect();
                Ok(check_run(check, &fails).unwrap())
            })
        });
        let program = updates(&stage);
        is_left_behind(&stage, &program, what);
        assert_eq!(failures(&stage), each_try(&still_there("Colour")), "{what}");
    }
}
