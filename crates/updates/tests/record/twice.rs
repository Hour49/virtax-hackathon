//! The plain new app next to itself: what differs there is not the fault of a version.

use crate::site::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{FourWay, Itself};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_testkit::build::person;
use yours_updates::compare::{
    CompareInput, Comparison, Fault, Gap, LockedCheck, Look, Reason, RunState, StepKey, Verdict,
};
use yours_updates::record::{
    BadJourney, FROM_THE_OWNERS_CHECKS, Limits, Outside, Recorder, itself,
};

fn open(path: &str) -> Value {
    json!([{ "open": path }])
}

fn of_check(number: u16) -> String {
    format!("{FROM_THE_OWNERS_CHECKS}{number}")
}

/// Two checks of the owner, and two journeys. Nobody makes a wish here, so everybody can play.
fn a_release() -> Stage {
    let mut stage = stage(open("/of-the-wish"));
    stage.owner_checks = vec![
        check(&[
            ("pupil-1", open("/")),
            ("teacher-1", open("/messages?of=me")),
        ]),
        check(&[("parent-1", open("/kestrel"))]),
    ];
    stage.app.journeys = vec![
        journey("zoo", &[("teacher-2", open("/3")), ("pupil-1", open("/4"))]),
        journey("all", &[("pupil-1", open("/5"))]),
    ];
    stage.app.known_pages = BTreeSet::from(["/".to_owned(), "/messages".to_owned()]);
    stage.app.shared_parts = vec!["nav".to_owned()];
    for page in ["/", "/messages?of=me", "/kestrel", "/3", "/4", "/5"] {
        stage.all(&format!("GET {page}"), html("kestrel").with(&["me.get"]));
    }
    stage
}

#[test]
fn both_worlds_play_the_owners_checks_and_then_the_journeys() {
    let stage = a_release();
    let input = stage.tries_twice().unwrap();
    let pages = ["/", "/messages?of=me", "/kestrel", "/3", "/4", "/5"];
    for world in [B, B_PLUS] {
        assert_eq!(stage.asked(world), pages.map(|page| format!("GET {page}")));
    }
    let expected = [
        key(&of_check(1), 1, "pupil-1"),
        key(&of_check(1), 2, "teacher-1"),
        key(&of_check(2), 1, "parent-1"),
        key("zoo", 1, "teacher-2"),
        key("zoo", 2, "pupil-1"),
        key("all", 1, "pupil-1"),
    ];
    assert_eq!(input.steps, expected.into());
    assert_eq!(input.b.state, RunState::Complete);
    assert_eq!(input.a2.state, RunState::Complete);
    assert_eq!(input.shared_parts, stage.app.shared_parts);
    assert_eq!(input.known_pages, stage.app.known_pages);
    // Both are the new release, so no name is another one.
    assert_eq!(input.renames, vec![]);
    assert_eq!(input.locked_check, LockedCheck::Passed);
}

/// The second recording stands where the comparison looks for noise. Everywhere else is the first one, so
/// there is nothing else that could differ.
#[test]
fn only_the_noise_is_from_the_second_world() {
    let stage = a_release();
    stage.at(B, "GET /", html("one"));
    stage.at(B_PLUS, "GET /", html("two"));
    let input = stage.tries_twice().unwrap();
    let first = key(&of_check(1), 1, "pupil-1");
    let shows = |run: &yours_updates::compare::Run| text(&run.steps[&first]);
    assert!(shows(&input.a).contains("one"));
    assert!(shows(&input.a2).contains("two"));
    for run in [&input.a_plus, &input.b, &input.b_plus] {
        assert_eq!(*run, input.a);
    }
}

/// As with five worlds: the other one opens the address where the step ended.
#[test]
fn a_step_that_only_one_can_do_is_a_difference() {
    let mut stage = a_release();
    let steps = json!([{"open": "/"}, {"follow": {"link": "On"}}]);
    stage.owner_checks = vec![check(&[("pupil-1", steps)])];
    stage.app.journeys = vec![];
    stage.at(B, "GET /", html("<a href=\"/3\">On</a>"));
    let input = stage.tries_twice().unwrap();
    let second = key(&of_check(1), 2, "pupil-1");
    let possible = |run: &yours_updates::compare::Run| run.steps[&second].possible;
    assert_eq!((possible(&input.a), possible(&input.a2)), (true, false));
    assert_eq!(stage.asked(B_PLUS), ["GET /", "GET /3"]);
}

/// The run gives all of them the main app. The people of the owner's checks it knows itself.
#[test]
fn the_run_hears_who_is_in_the_journeys() {
    let stage = a_release();
    let people = [person("teacher-2"), person("pupil-1")];
    let release = new_release();
    let hears = yours_testkit::run(stage.recorder().people(&release));
    assert_eq!(hears, Ok(people.into()));
}

/// Otherwise its steps would hide those of a check.
#[test]
fn a_journey_cannot_have_the_name_of_an_owners_check() {
    for name in [of_check(1), of_check(77)] {
        let mut stage = a_release();
        let journey = journey(&name, &[("pupil-1", open("/"))]);
        let id = journey.id.clone();
        stage.app.journeys.push(journey);
        let outside = Outside {
            observations: stage.observations(),
            names: stage.names(),
            clock: stage.clock(),
            compare: all_same,
        };
        let refused = Recorder::new(outside, stage.app.clone(), Limits::default()).err();
        assert_eq!(refused, Some(BadJourney::IdTwice(id)));
    }
}

/// An app compared with itself in one world is always the same.
#[test]
fn two_worlds_with_one_machine_say_nothing() {
    let mut stage = a_release();
    stage.apps[B_PLUS] = stage.apps[B];
    let refused = stage.compares_with_itself();
    assert_eq!(refused, Err(VisitError::NotATest.into()));
    assert_eq!(stage.seen(), []);
}

#[test]
fn our_own_failure_is_an_error() {
    let why = "the disk is full".to_owned();
    let error = StoreError::Failed { why };
    for world in [B, B_PLUS] {
        let stage = a_release();
        stage.at(world, "GET /", fails(error.clone()));
        let ends = stage.compares_with_itself();
        assert_eq!(ends, Err(VisitError::Store(error.clone()).into()));
    }
}

fn whole(overall: Verdict) -> Comparison {
    Comparison {
        steps: Default::default(),
        overall,
        unreached: BTreeSet::new(),
    }
}

fn reason<Kind>(kind: Kind, step: Option<StepKey>) -> Reason<Kind> {
    let place = None;
    Reason { kind, step, place }
}

fn differs(input: &CompareInput, verdict: Verdict) -> String {
    match itself(input, &whole(verdict)) {
        Ok(Itself::Differs { why }) => why,
        other => panic!("{other:?}"),
    }
}

/// Only what can be over a moment later may come again. All the rest would hold up the update for ever.
#[test]
fn what_each_verdict_means_for_the_release() {
    let input = a_release().tries_twice().unwrap();
    let at = || Some(key(&of_check(1), 2, "teacher-1"));
    assert_eq!(itself(&input, &whole(Verdict::Same)), Ok(Itself::Same));
    for kind in [Look::Noise, Look::LooksDifferent, Look::ReadInPieces] {
        differs(&input, Verdict::NeedsPerson(reason(kind, at())));
    }
    for kind in [
        Gap::ControlsDiffer,
        Gap::TooMuch,
        Gap::Unreadable,
        Gap::NotShown,
    ] {
        differs(&input, Verdict::Unsure(reason(kind, at())));
    }
    differs(&input, Verdict::Failed(reason(Fault::Saves, at())));
    for kind in [
        Gap::NoAnswer,
        Gap::SilentVersion,
        Gap::MissingStep,
        Gap::CutOffRun,
        Gap::MissingRun,
    ] {
        let says = itself(&input, &whole(Verdict::Unsure(reason(kind, at()))));
        assert!(
            matches!(says, Ok(Itself::Unknown { .. })),
            "{kind:?}: {says:?}"
        );
    }
    for kind in [Gap::BadRenames, Gap::BadSelector] {
        let ends = itself(&input, &whole(Verdict::Unsure(reason(kind, None))));
        let is_ours = matches!(ends, Err(CheckError::Visit(VisitError::Store(_))));
        assert!(is_ours, "{kind:?}: {ends:?}");
    }
}

/// The owner reads it, and the ledger keeps it. So a page is named only if the owner wrote it down.
#[test]
fn the_owner_hears_which_page_it_is() {
    let input = a_release().tries_twice().unwrap();
    let on_the_list = Some(key(&of_check(1), 2, "teacher-1"));
    let why = differs(
        &input,
        Verdict::NeedsPerson(reason(Look::Noise, on_the_list)),
    );
    assert!(why.contains("/messages"), "{why}");
    assert!(
        why.contains(&of_check(1)) && why.contains("step 2"),
        "{why}"
    );
    assert!(!why.contains("of=me") && !why.contains("kestrel"), "{why}");
    assert!(!why.contains("teacher-1"), "{why}");
    let not_on_it = Some(key(&of_check(2), 1, "parent-1"));
    let why = differs(
        &input,
        Verdict::Unsure(reason(Gap::ControlsDiffer, not_on_it)),
    );
    assert!(
        why.contains(&of_check(2)) && !why.contains("kestrel"),
        "{why}"
    );
}

/// From the worlds to the answer, with a comparison that looks at the first page only.
#[test]
fn the_recorder_asks_the_comparison() {
    fn first_page(input: &CompareInput) -> Comparison {
        let mut steps = input.steps.iter();
        let step = steps
            .find(|step| step.journey.as_str() == "owner-check-1")
            .cloned();
        let shows =
            |run: &yours_updates::compare::Run| run.steps[step.as_ref().unwrap()].page.clone();
        whole(if shows(&input.a) == shows(&input.a2) {
            Verdict::Same
        } else {
            Verdict::NeedsPerson(reason(Look::Noise, step))
        })
    }
    let mut stage = a_release();
    stage.compare = first_page;
    assert_eq!(stage.compares_with_itself(), Ok(Itself::Same));
    stage.at(B_PLUS, "GET /", html("a lucky number"));
    let says = stage.compares_with_itself();
    assert!(matches!(says, Ok(Itself::Differs { .. })), "{says:?}");
}

/// It is cut off there, and the comparison sees that something is missing.
#[test]
fn a_new_app_without_an_answer_is_cut_off() {
    let stage = a_release();
    let why = "it hung up".to_owned();
    stage.at(B_PLUS, "GET /3", fails(DialError::NoAnswer { why }));
    let input = stage.tries_twice().unwrap();
    assert_eq!(input.a2.state, RunState::CutOff);
    assert_eq!(input.a.state, RunState::Complete);
}
