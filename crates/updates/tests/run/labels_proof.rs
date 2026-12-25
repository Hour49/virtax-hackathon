//! The proof before a try whose check gets a new label: the check as it was finds nothing in the new app where it looks
//! for the old text (spec 05, "The proof"). Otherwise the list of the release fits only half, and no AI is asked.

use crate::labels::{
    OTHER, answers, before_the_versions, has, is_gone, school, steps, with_the_old_text,
};
use crate::outside::SLOW_PAGE;
use crate::stage::{
    BROKEN, Data, GOOD, HANGS_UP, Now, Program, Speed, Stage, Wish, Without, id, is_missing,
    no_answer, not_typed, our_failure,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use yours_core::formats::check::{Check, FailureReason, SavedCheck};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, CheckRun, LastFailure, StepRun, VisitError};
use yours_testkit::answers::check_run;
use yours_testkit::build::looks_for;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;
use yours_updates::crawl::FAIR_SECONDS;
use yours_updates::plan::MOST_GOES;

/// The wish `steps` on the main app, or on the wish `good`. That one passes everything.
pub fn on(parent: &'static str, tries: &'static [&'static str]) -> [Wish; 2] {
    let its = Wish {
        parent,
        ..steps(tries)
    };
    [OTHER, its]
}

pub const PARENTS: [&str; 2] = ["main", "good"];

pub fn proofs(stage: &Stage, parent: &str) -> usize {
    stage.times_asked(&format!(
        "check of steps for Colour without it, in {parent}"
    ))
}

/// The numbers of the tries for which somebody was asked to build `steps`.
pub fn built(stage: &Stage) -> Vec<u8> {
    let orders = stage.builds.orders().into_iter();
    let its = orders.filter(|order| order.old.id == id("steps"));
    its.map(|order| order.number).collect()
}

pub fn failures(stage: &Stage) -> BTreeMap<u8, LastFailure> {
    let versions = stage.record().versions;
    let row = versions.get(&id("steps"));
    row.map(|row| row.failures.clone()).unwrap_or_default()
}

/// As the owner reads it, behind "Try 1 did not pass: ".
pub fn still_there(label: &str) -> LastFailure {
    let why = format!("the new app still has the label \"{label}\" where its check needs it");
    LastFailure::OtherTest { why }
}

pub fn each_try(why: &LastFailure) -> BTreeMap<u8, LastFailure> {
    (1..=3).map(|number| (number, why.clone())).collect()
}

/// The whole update, however it ends: a wrong one can stop with a question to the owner.
pub fn updates(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    program.goes_on();
    program
}

/// Nobody was asked to build it. It stays behind, and everybody else comes along.
pub fn is_left_behind(stage: &Stage, program: &Program, what: &str) {
    assert_eq!(built(stage), [0; 0], "{what}: somebody was asked for it");
    assert!(stage.check(program), "{what}");
    assert_eq!(stage.uses("pupil-1"), "steps, old", "{what}");
    assert_eq!(stage.uses("pupil-2"), "good, new", "{what}");
}

fn comes_along(stage: &Stage, program: &Program, what: &str) {
    assert_eq!(program.goes_on(), Now::NoUpdate, "{what}");
    assert!(stage.check(program), "{what}");
    assert_eq!(stage.uses("pupil-1"), "steps, new", "{what}");
}

fn waits(program: &Program, what: &str) -> String {
    match run(program.updates.go_on()) {
        Now::NotNow { why } => why,
        other @ (Now::NoUpdate | Now::GoOn | Now::WaitsForOwner(_) | Now::Over { .. }) => {
            panic!("{what}: {other:?}")
        }
    }
}

/// `steps` is the next one, and everything before it has passed.
fn until_its_turn(stage: &Stage, parent: &str) -> Program {
    let program = before_the_versions(stage);
    if parent == "good" {
        while stage.times_asked("records of pupil-2 in good") == 0 {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
    }
    program
}

fn old_text_ends(
    check: &Check,
    fails: &[(u64, u64, FailureReason)],
) -> Result<CheckRun, CheckError> {
    with_the_old_text(check, || Ok(check_run(check, fails).unwrap()))
}

/// The app that it is built on can be another one by then.
#[test]
fn the_proof_comes_before_every_try() {
    let stage = school(&[steps(&[BROKEN, GOOD])], &["steps"]);
    let program = stage.updates();
    assert!(stage.check(&program));
    let asked = stage.asked().into_iter();
    let its: Vec<_> = asked
        .filter(|one| one.starts_with("check of steps"))
        .collect();
    let expected = [
        "check of steps for Colour without it, in main",
        "check of steps for Shade on steps",
        "check of steps for Colour without it, in main",
        "check of steps for Shade on steps",
        "check of steps for Shade without it, in main",
    ];
    assert_eq!(its, expected);
}

/// As every check of a wish. In a copy of the live data, what it opens before it comes to the label may not be there.
/// Then nobody would see that the old label is.
#[test]
fn the_proof_runs_in_the_invented_school() {
    for parent in PARENTS {
        let stage = school(&on(parent, &[GOOD]), &["steps"]);
        let program = stage.updates();
        assert!(stage.check(&program), "on {parent}");
        let asked = stage.asked_on.lock().unwrap().clone().into_iter();
        let its: Vec<_> = asked
            .filter(|(what, _)| what.starts_with("check of steps"))
            .collect();
        let expected = [
            format!("check of steps for Colour without it, in {parent}"),
            "check of steps for Shade on steps".to_owned(),
            format!("check of steps for Shade without it, in {parent}"),
        ];
        assert_eq!(its, expected.map(|what| (what, Data::School)));
    }
}

/// In each of them the field, or something that is called so, is on the page.
const STILL_THERE: [(&str, Without); 4] = [
    ("as it was", |check| old_text_ends(check, &[])),
    ("with something else in it", |check| {
        old_text_ends(check, &[(1, 3, FailureReason::ExpectationFailed)])
    }),
    ("twice", |check| {
        old_text_ends(check, &[(1, 3, FailureReason::AmbiguousTarget)])
    }),
    ("without that choice", |check| {
        old_text_ends(check, &[(1, 3, FailureReason::InvalidFieldValue)])
    }),
];

#[test]
fn a_label_that_is_still_there_uses_up_the_try_and_no_ai_is_asked() {
    for parent in PARENTS {
        for (name, without) in STILL_THERE {
            let what = format!("{name}, on {parent}");
            let stage = school(&on(parent, &[GOOD; 3]), &["steps"]);
            answers(&stage, without);
            let program = updates(&stage);
            is_left_behind(&stage, &program, &what);
            assert_eq!(failures(&stage), each_try(&still_there("Colour")), "{what}");
            assert_eq!(proofs(&stage, parent), 3, "{what}");
        }
    }
}

/// One page has the new text, and another one still the old one. Or one entry fits, and the other one does not. The
/// owner reads which label it is.
#[test]
fn one_place_with_an_old_label_is_enough() {
    for (second, named) in [("Colour", "Colour"), ("Size", "Size")] {
        let stage = school(&on("main", &[GOOD; 3]), &["steps"]);
        stage.renames(&[("Colour", "Shade"), ("Size", "Width")]);
        let check = stage.version("steps").build.unwrap().check;
        stage.has_check("steps", looks_for(&check, second));
        // The third step finds nothing, and the fourth one does.
        answers(&stage, is_gone);
        let program = updates(&stage);
        is_left_behind(&stage, &program, second);
        assert_eq!(failures(&stage), each_try(&still_there(named)));
    }
}

/// The wish brings the link, and the label is behind it.
fn behind_a_link(stage: &Stage) {
    let its_steps = json!([
        { "open": "/" }, { "follow": { "link": "Its page" } },
        { "submit": { "form": { "label": "Save" }, "fields": [{ "label": "Colour", "value": "green" }] } },
        { "expect_status": 200 },
    ]);
    let check = stage.version("steps").build.unwrap().check;
    let mut check = serde_json::to_value(&check).unwrap();
    check["scenes"][0]["steps"] = its_steps;
    stage.has_check(
        "steps",
        serde_json::from_value::<SavedCheck>(check).unwrap(),
    );
}

/// How the check ends with the old text, and with the new one. The one of `good` has neither, and ends as it should.
fn ends(check: &Check, [old, new]: [(u64, u64, FailureReason); 2]) -> Result<CheckRun, CheckError> {
    let fails = match ["Colour", "Shade"].map(|label| has(check, label)) {
        [true, _] => old,
        [false, true] => new,
        [false, false] => return is_missing(check),
    };
    Ok(check_run(check, &[fails]).unwrap())
}

/// Its name, what is changed in the school before the update, and how the check ends in the new app without the wish.
type Case = (&'static str, fn(&Stage), Without);

/// Only a step that gets a new label says something about the list.
#[test]
fn what_is_gone_or_out_of_reach_is_built() {
    let ways: [Case; 4] = [
        ("it is gone", |_| {}, is_gone),
        (
            "it is behind the link of the wish",
            behind_a_link,
            |check| ends(check, [(1, 2, FailureReason::NotFound); 2]),
        ),
        (
            "it is gone, and so is something else",
            |_| {},
            |check| {
                let missing = (1, 2, FailureReason::ExpectationFailed);
                old_text_ends(check, &[missing, (1, 3, FailureReason::NotFound)])
            },
        ),
        // A form that is not there says the same as a field that is not there.
        ("the field of a form is gone", behind_a_link, |check| {
            let missing = (1, 4, FailureReason::ExpectationFailed);
            ends(check, [(1, 3, FailureReason::NotFound), missing])
        }),
    ];
    for parent in PARENTS {
        for (name, changes, without) in ways {
            let what = format!("{name}, on {parent}");
            let stage = school(&on(parent, &[GOOD]), &["steps"]);
            changes(&stage);
            answers(&stage, without);
            let program = stage.updates();
            assert!(stage.check(&program), "{what}");
            assert_eq!(stage.uses("pupil-1"), "steps, new", "{what}");
            assert_eq!(built(&stage), [1], "{what}");
            assert_eq!(proofs(&stage, parent), 1, "{what}");
        }
    }
}

fn silent(check: &Check) -> Result<CheckRun, CheckError> {
    old_text_ends(check, &[(1, 1, FailureReason::RequestFailed)])
}

/// The page of this step has this status, and no label on it.
fn error_page(check: &Check, status: u64) -> Result<CheckRun, CheckError> {
    let mut run = is_gone(check)?;
    if let Some(StepRun::Failed(failure)) = run.steps.get_mut(2) {
        failure.observed.status = Some(status.try_into().unwrap());
    }
    Ok(run)
}

/// The first page got no answer, and what it would have made is missing on the next one.
fn silent_and_then_missing(check: &Check) -> Result<CheckRun, CheckError> {
    let mut run = silent(check)?;
    let missing = is_gone(check)?.steps;
    run.steps.truncate(1);
    run.steps.extend(missing.into_iter().skip(1));
    Ok(run)
}

fn cut_off(check: &Check) -> Result<CheckRun, CheckError> {
    let mut run = is_gone(check)?;
    run.steps.truncate(2);
    Ok(run)
}

/// Nobody knows then whether the old text is there. None of them may count as "it is gone".
const NOT_CLEAR: [(&str, Without); 9] = [
    ("no answer", silent),
    ("an error page, 502", |check| error_page(check, 502)),
    ("an error page, 504", |check| error_page(check, 504)),
    ("no answer, then nothing there", silent_and_then_missing),
    ("cut off", cut_off),
    ("cannot be used", |check| {
        let why = "nobody can use it here".to_owned();
        with_the_old_text(check, || Err(CheckError::BadCheck { why }))
    }),
    ("cannot be typed", |check| {
        with_the_old_text(check, || Err(not_typed()))
    }),
    ("hangs up", |check| {
        with_the_old_text(check, || Err(no_answer()))
    }),
    ("the machine is gone", |check| {
        with_the_old_text(check, || Err(VisitError::NotATest.into()))
    }),
];

/// The reason goes to the owner, and to the AI if the next try comes further. So it names no label.
fn names_no_label(why: &LastFailure) {
    let text = format!("{why:?}");
    for label in ["Colour", "Shade"] {
        assert!(!text.contains(label), "{text}");
    }
}

/// Another wish can do that on purpose, each time. It waits for nobody.
#[test]
fn a_wish_that_gives_no_clear_answer_uses_up_the_try() {
    for (name, without) in NOT_CLEAR {
        let stage = school(&on("good", &[GOOD; 3]), &["steps"]);
        answers(&stage, without);
        let program = updates(&stage);
        is_left_behind(&stage, &program, name);
        let failures = failures(&stage);
        assert!(failures.keys().eq(&[1, 2, 3]), "{name}: {failures:?}");
        failures.values().for_each(names_no_label);
    }
}

/// The steps come from the wish, and some end in the same way each time: a link that leads out of the app, say. So the
/// update does not wait for it for ever, and nobody else is held up.
#[test]
fn a_check_that_never_gets_a_clear_answer_does_not_stop_the_update() {
    for (name, without) in NOT_CLEAR {
        let stage = school(&on("main", &[GOOD; 3]), &["steps"]);
        answers(&stage, without);
        let program = stage.program();
        stage.begins(&program);
        let pauses = program.goes_on_after_each_pause();
        assert!(pauses > 0, "{name}: nobody waited for an answer");
        assert!(pauses <= usize::from(MOST_GOES), "{name}: {pauses}");
        is_left_behind(&stage, &program, name);
    }
}

/// The invented school of a release can have somebody less than the one that the check was written on. That is so each
/// time, too.
#[test]
fn a_check_about_somebody_who_is_not_there_does_not_stop_the_update() {
    for parent in PARENTS {
        let stage = school(&on(parent, &[GOOD; 3]), &["steps"]);
        let check = stage.version("steps").build.unwrap().check;
        let mut check = serde_json::to_value(&check).unwrap();
        check["scenes"][0]["as"] = Value::from("pupil-77");
        stage.has_check("steps", serde_json::from_value(check).unwrap());
        let program = stage.program();
        stage.begins(&program);
        let pauses = program.goes_on_after_each_pause();
        assert!(pauses <= usize::from(MOST_GOES), "on {parent}: {pauses}");
        is_left_behind(&stage, &program, parent);
    }
}

/// Of a whole check.
const MOST_SECONDS: u64 = 120;

/// It opens up to 200 pages, and each of them comes just in time. After two minutes nobody waits any longer, and that is
/// no clear answer either. (A build would mean that somebody took it for "the old label is gone".)
#[test]
fn a_proof_that_takes_too_long_gives_no_clear_answer() {
    for parent in PARENTS {
        let stage = school(&on(parent, &[GOOD; 3]), &["steps"]);
        *stage.slow_without.lock().unwrap() = Some(200);
        let program = stage.program();
        stage.begins(&program);
        let pauses = program.goes_on_after_each_pause();
        let waits = parent == "main";
        assert_eq!(pauses > 0, waits, "on {parent}: {pauses}");
        assert!(pauses <= usize::from(MOST_GOES), "on {parent}: {pauses}");
        is_left_behind(&stage, &program, parent);
        failures(&stage).values().for_each(names_no_label);
        // The one that is open when the time is over may still come.
        let most = MOST_SECONDS / SLOW_PAGE + 1;
        let opened = stage.opened.lock().unwrap().clone();
        assert!(!opened.is_empty(), "on {parent}");
        assert!(opened.iter().all(|pages| *pages <= most), "{opened:?}");
    }
}

#[test]
fn a_proof_that_ends_in_time_may_take_its_time() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let pages = MOST_SECONDS / SLOW_PAGE;
    *stage.slow_without.lock().unwrap() = Some(pages);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    // Before the try, and after the build.
    assert_eq!(*stage.opened.lock().unwrap(), [pages; 2]);
}

#[test]
fn one_moment_without_an_answer_leaves_nobody_behind() {
    for (name, without) in NOT_CLEAR {
        let stage = school(&on("main", &[GOOD]), &["steps"]);
        answers(&stage, without);
        let program = until_its_turn(&stage, "good");
        waits(&program, name);
        assert_eq!(built(&stage), [0; 0], "{name}");
        answers(&stage, is_gone);
        comes_along(&stage, &program, name);
    }
}

/// The plain new app has trouble in its own checks as well. So it is not this check, however long it lasts.
#[test]
fn while_the_new_app_has_trouble_too_it_costs_nothing() {
    let stage = school(&on("main", &[GOOD]), &["steps"]);
    answers(&stage, silent);
    let program = until_its_turn(&stage, "good");
    *stage.new_app.lock().unwrap() = HANGS_UP;
    for _ in 0..2 * MOST_GOES {
        waits(&program, "the new app is silent");
        assert_eq!(stage.goes("steps"), 0, "it is given back");
        assert_eq!(failures(&stage), [].into());
        assert_eq!(built(&stage), [0; 0]);
    }
    *stage.new_app.lock().unwrap() = GOOD;
    answers(&stage, is_gone);
    comes_along(&stage, &program, "the new app answers again");
}

const OUR_FAILURES: [(&str, Without); 2] = [
    ("our database is away", |check| {
        with_the_old_text(check, || Err(our_failure()))
    }),
    ("nothing has begun", |check| {
        let why = "a planned failure of the database".to_owned();
        let error = CheckError::NotBegun(StoreError::Failed { why });
        with_the_old_text(check, || Err(error))
    }),
];

#[test]
fn a_failure_of_ours_in_the_proof_costs_nothing() {
    for parent in PARENTS {
        for (name, without) in OUR_FAILURES {
            let what = format!("{name}, on {parent}");
            let stage = school(&on(parent, &[GOOD]), &["steps"]);
            answers(&stage, without);
            let program = until_its_turn(&stage, "good");
            stage.trouble.main_app.store(true, Ordering::SeqCst);
            for _ in 0..2 * MOST_GOES {
                waits(&program, &what);
                assert_eq!(stage.goes("steps"), 0, "{what}: it is given back");
                assert_eq!(failures(&stage), [].into(), "{what}");
                assert_eq!(built(&stage), [0; 0], "{what}");
            }
            stage.trouble.main_app.store(false, Ordering::SeqCst);
            answers(&stage, is_gone);
            comes_along(&stage, &program, &what);
        }
    }
}

/// The other wish gives no answer in time, because our server is slow. That costs nobody a try, however long it lasts.
#[test]
fn a_slow_server_costs_no_try_in_the_proof() {
    let stage = school(&on("good", &[GOOD]), &["steps"]);
    answers(&stage, silent);
    let program = until_its_turn(&stage, "good");
    *stage.speed.lock().unwrap() = Speed {
        seconds: 1,
        pages: usize::try_from(FAIR_SECONDS).unwrap() + 1,
        last: None,
    };
    for _ in 0..2 * MOST_GOES {
        let why = waits(&program, "a slow server");
        assert!(why.contains("server is too slow"), "{why}");
        assert_eq!(stage.goes("steps"), 0, "it is given back");
        assert_eq!(failures(&stage), [].into());
    }
    *stage.speed.lock().unwrap() = Speed::default();
    answers(&stage, is_gone);
    comes_along(&stage, &program, "a quick server");
}

/// The world of a main app is ours for certain, so nobody has to look, and there is no limit.
#[test]
fn a_new_app_without_a_world_costs_nothing() {
    for fault in [
        FleetFault::Full,
        FleetFault::Lost,
        FleetFault::LostButDone,
        FleetFault::CannotStart,
        FleetFault::StillStarting,
    ] {
        let stage = school(&on("main", &[GOOD]), &["steps"]);
        let program = until_its_turn(&stage, "good");
        for _ in 0..2 * MOST_GOES {
            stage.fleet.faults.next(FleetCall::CopyWorld, fault);
            waits(&program, "no world");
            assert_eq!(stage.fleet.faults.left(), 0, "{fault:?}");
            assert_eq!(stage.goes("steps"), 0, "{fault:?}: it is given back");
            assert_eq!(built(&stage), [0; 0], "{fault:?}");
        }
        assert_eq!(program.looks(), 0, "{fault:?}");
        comes_along(&stage, &program, "a world is there");
    }
}

/// As when a version is built on it: a machine that does not start is its fault, and for one that nobody heard of again
/// we look at the plain new app.
#[test]
fn a_wish_whose_machine_does_not_start_uses_up_the_try() {
    for (fault, uses_up, goes) in [
        (FleetFault::CannotStart, true, 0),
        (FleetFault::StillStarting, true, 0),
        (FleetFault::Lost, false, 1),
        (FleetFault::Full, false, 0),
    ] {
        let stage = school(&on("good", &[GOOD, GOOD]), &["steps"]);
        let program = until_its_turn(&stage, "good");
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        let now = run(program.updates.go_on());
        assert_eq!(now == Now::GoOn, uses_up, "{fault:?}: {now:?}");
        assert_eq!(failures(&stage).len(), usize::from(uses_up), "{fault:?}");
        failures(&stage).values().for_each(names_no_label);
        if !uses_up {
            assert_eq!(stage.goes("steps"), goes, "{fault:?}");
        }
        assert_eq!(built(&stage), [0; 0], "{fault:?}");
        comes_along(&stage, &program, "its machine starts");
    }
}

/// Two things on one page would have the same label, or the check would have a name too many. Nobody needs a world to
/// see that, and nobody else can repair it.
#[test]
fn a_check_that_cannot_get_the_new_text_stays_behind_and_nothing_runs() {
    let many: Vec<_> = (1..=32).map(|number| format!("Label {number}")).collect();
    for (own, why) in [
        (
            vec!["Shade".to_owned()],
            "the new release has a label that this wish brought itself: \"Shade\"",
        ),
        (
            many,
            "with the new labels, its check has more names than a check can have",
        ),
    ] {
        let stage = school(&on("main", &[GOOD; 3]), &["steps"]);
        let check = stage.version("steps").build.unwrap().check;
        let mut check = serde_json::to_value(&check).unwrap();
        check["names"]["labels"] = json!(own);
        stage.has_check("steps", serde_json::from_value(check).unwrap());
        let program = updates(&stage);
        is_left_behind(&stage, &program, why);
        let why = why.to_owned();
        let why = LastFailure::OtherTest { why };
        assert_eq!(failures(&stage), each_try(&why));
        let asked = stage.asked().into_iter();
        let its: Vec<_> = asked.filter(|one| one.contains("steps")).collect();
        assert_eq!(its, [""; 0]);
    }
}

/// Another wish can answer in another way the second time. The AI is asked then, and what the owner read about the try
/// before would show it the list.
#[test]
fn the_next_question_names_neither_text() {
    let stage = school(&on("good", &[GOOD, GOOD]), &["steps"]);
    answers(&stage, |check| old_text_ends(check, &[]));
    let program = until_its_turn(&stage, "good");
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    let first = [(1, still_there("Colour"))];
    assert_eq!(failures(&stage), first.clone().into());
    answers(&stage, is_gone);
    comes_along(&stage, &program, "the second try");
    assert_eq!(built(&stage), [2]);
    let orders = stage.builds.orders().into_iter();
    let order = orders.last().unwrap();
    order.last_failure.iter().for_each(names_no_label);
    assert_eq!(failures(&stage), first.into(), "the owner still reads it");
}

/// The other checks of this file would not notice if the fake answered to the wrong text.
#[test]
fn the_fake_of_the_new_app_knows_both_texts() {
    let stage = school(&[steps(&[GOOD])], &["steps"]);
    let old = stage.version("steps").build.unwrap().check;
    let new = yours_testkit::build::renamed(&old, "Colour", "Shade");
    let is_not_found = |run: CheckRun| match &run.steps[2] {
        StepRun::Failed(failure) => failure.reason == FailureReason::NotFound,
        StepRun::Passed | StepRun::NotReached => false,
    };
    assert!(has(old.to_run(), "Colour") && has(new.to_run(), "Shade"));
    assert!(is_not_found(is_gone(old.to_run()).unwrap()));
    assert!(!is_not_found(is_gone(new.to_run()).unwrap()));
    assert_eq!(is_gone(new.to_run()), is_missing(new.to_run()));
}
