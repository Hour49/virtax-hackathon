//! The new release calls a label something else. A step of the check is the same step in every world, and each world
//! looks for the text of its own release (`contracts/journey`, "If the new release calls a label something else").

use crate::site::*;
use serde_json::{Value, json};
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::OperationKind;
use yours_core::ports::versions::{CheckError, DataOperation};
use yours_core::version::Verdict as Said;
use yours_updates::compare::compare;
use yours_updates::record::FROM_THE_CHECK;

fn fills_in(label: &str) -> Value {
    let field = json!({"label": label, "value": "green"});
    json!({"submit": {"form": {"label": "Save"}, "fields": [field]}})
}

/// The page with the form, as the app of this world has it.
fn form(world: usize) -> Reply {
    let label = if world < B { "Colour" } else { "Shade" };
    html(&format!(
        "<h1>Pick one</h1><form method=\"post\"><label>{label} <input name=\"c\"></label><button>Save</button></form>"
    ))
}

fn has_the_wish(world: usize) -> bool {
    world == A_PLUS || world == B_PLUS
}

fn saves(name: &str) -> DataOperation {
    DataOperation {
        kind: OperationKind::Write,
        ..operation(name)
    }
}

/// A pupil opens the form, fills it in, and does the rest. The old worlds get the old text, and the new ones the new one.
fn filled_in(rest: &[Value]) -> Stage {
    let steps = |label: &str| {
        let mut steps = vec![json!({"open": "/"}), fills_in(label)];
        steps.extend_from_slice(rest);
        Value::from(steps)
    };
    let mut stage = stage(steps("Colour"));
    stage.new_check = Some(check(&[("pupil-1", steps("Shade"))]));
    stage.compare = compare;
    for world in 0..5 {
        stage.at(world, "GET /", form(world));
        stage.at(world, "POST /", html("<p>It is saved</p>"));
    }
    stage
}

#[test]
fn each_world_looks_for_the_text_of_its_own_release() {
    let stage = filled_in(&[]);
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        assert!(step(run, 2).possible, "{}", NAMES[world]);
        assert_eq!(stage.asked(world), ["GET /", "POST /"], "{}", NAMES[world]);
    }
    let sent = stage.seen().into_iter();
    let sent: Vec<_> = sent
        .map(|seen| seen.body)
        .filter(|b| !b.is_empty())
        .collect();
    assert_eq!(sent, ["c=green"; 5], "the same input in each");
}

/// What wishes 2, 7 and 10 of first test 2 do, with invented texts. With one check for all five worlds, each of these
/// right versions fails: only one side has saved something.
#[test]
fn a_right_version_is_the_same_although_the_label_is_new() {
    // Only with the wish, the page after the save has a link, and the next step follows it (2 and 10).
    let follows = filled_in(&[json!({"follow": {"link": "Its steps"}})]);
    follows.all("GET /steps", html("<p>One, two</p>"));
    // The wish saves something more with the same form (7).
    let saves_more = filled_in(&[]);
    for world in 0..5 {
        let (mut more, mut all) = ("", vec![saves("messages.create")]);
        if has_the_wish(world) {
            more = "<a href=\"/steps\">Its steps</a>";
            all.push(saves("extras.put"));
        }
        let page = format!("<p>It is saved</p>{more}");
        follows.at(world, "POST /", html(&page));
        let saved = html("<p>It is saved</p>").with_operations(all);
        saves_more.at(world, "POST /", saved);
    }
    for (name, stage) in [("a later step", follows), ("a save", saves_more)] {
        let compared = stage.compares().unwrap();
        assert_eq!(compared.verdict, Said::Passed, "{name}: {compared:?}");
    }
}

/// The dangerous one: with the old text in the new worlds, neither of them sends the form, and this counts as "the same".
#[test]
fn a_version_that_can_not_save_any_more_is_stopped() {
    let stage = filled_in(&[]);
    stage.at(B_PLUS, "POST /", with_status(500, "<p>It is saved</p>"));
    let compared = stage.compares().unwrap();
    assert_eq!(compared.verdict, Said::Failed, "{compared:?}");
}

/// They belong to the release that the update goes to. Where a field has another name, they fill in the form twice, once
/// with each text.
#[test]
fn a_journey_of_the_owner_is_played_as_it_is_written() {
    let mut stage = filled_in(&[]);
    let open = json!({"open": "/"});
    let day = json!([open, fills_in("Colour"), open, fills_in("Shade")]);
    stage.app.journeys = vec![journey("day", &[("pupil-1", day)])];
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        let can = [2, 4].map(|number| run.steps[&key("day", number, "pupil-1")].possible);
        assert_eq!(can, [world < B, world >= B], "{}", NAMES[world]);
    }
}

/// Then one key would stand for two different steps. Only a mistake of ours can do that, and nothing is sent.
#[test]
fn two_checks_with_other_steps_are_not_played() {
    let more = json!([{"open": "/"}, fills_in("Shade"), {"open": "/"}]);
    let other = json!([{"open": "/"}, fills_in("Shade")]);
    for new in [("pupil-1", more), ("pupil-2", other)] {
        let mut stage = filled_in(&[]);
        stage.new_check = Some(check(&[new]));
        assert!(matches!(stage.tries(), Err(CheckError::BadCheck { .. })));
        assert_eq!(stage.seen(), []);
    }
}

/// Both checks type the same, and it was typed once.
#[test]
fn what_the_check_types_is_known_once() {
    let typed = filled_in(&[]).records().typed;
    let of_the_check = &typed[&JourneyId::new(FROM_THE_CHECK).unwrap()];
    assert_eq!(*of_the_check, ["green"]);
}
