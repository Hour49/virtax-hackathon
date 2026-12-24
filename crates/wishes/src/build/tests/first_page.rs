//! Where the new thing is (spec 04): a link on the first page, but only if the check has proved that it is new for
//! somebody with the role of whoever asked. A wrong hint is worse than none.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Fails, Run, Setup, check_says, honest, wish};
use super::support::app;
use crate::build::{Checked, End, Look, NewWish, NotYet};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_core::access::Role;
use yours_core::formats::check::FailureReason;
use yours_core::ids::OperationId;
use yours_core::operation::StepState;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::versions::CheckError;
use yours_testkit::build::file;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::run;

/// Everything that a check here looks for.
const MORE: &str = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nMy plans\nHello\nEND\nDONE";

fn checked(end: Result<End, NotYet>) -> Checked {
    match end {
        Ok(End::Checked(checked)) => *checked,
        other => panic!("{other:?}"),
    }
}

fn hint(checked: &Checked) -> Option<&str> {
    checked.look_at.as_ref().map(|link| link.as_str())
}

/// Two scenes, each with who plays it and its steps. `links` are the names.
fn check(links: Value, scenes: [(&str, Value); 2]) -> String {
    let mut answer: Value = serde_json::from_str(CHECK).unwrap();
    let scenes = scenes.map(|(who, steps)| json!({ "as": who, "steps": steps }));
    answer["check"]["names"]["links"] = links;
    answer["check"]["scenes"] = json!(scenes);
    answer.to_string()
}

/// Opens the first page, follows this link and looks for "Hello".
fn follows(link: &str) -> Value {
    json!([{ "open": "/" }, { "follow": { "link": link } }, hello()])
}

fn hello() -> Value {
    json!({ "expect_text": { "target": { "page": true }, "contains": "Hello" } })
}

/// What a teacher hears, or a person with this role.
fn told_to(
    role: Role,
    check: &str,
    judge: fn(usize, &Run) -> Result<Fails, CheckError>,
) -> Option<String> {
    let setup = Setup::new(app(), vec![check_says(1, check), code_says(1, MORE)], judge);
    let checked = checked(setup.start_with(NewWish { role, ..wish() }));
    hint(&checked).map(str::to_owned)
}

fn told(check: &str) -> Option<String> {
    told_to(Role::Teacher, check, honest)
}

#[test]
fn a_new_link_on_the_first_page_is_named() {
    assert_eq!(told(CHECK).as_deref(), Some("My notes"));
}

/// The first page of a teacher says nothing about the one of a pupil.
#[test]
fn only_a_scene_with_the_role_of_the_author_counts() {
    let links = json!(["My notes", "My plans"]);
    let both = check(
        links,
        [
            ("pupil-1", follows("My notes")),
            ("teacher-1", follows("My plans")),
        ],
    );
    for (role, says) in [
        (Role::Teacher, Some("My plans")),
        (Role::Pupil, Some("My notes")),
        (Role::Parent, None),
    ] {
        assert_eq!(told_to(role, &both, honest).as_deref(), says, "{role:?}");
    }
}

#[test]
fn the_first_scene_that_fits_counts() {
    let links = json!(["My notes", "My plans"]);
    let two = check(
        links.clone(),
        [
            ("teacher-1", follows("My plans")),
            ("teacher-2", follows("My notes")),
        ],
    );
    assert_eq!(told(&two).as_deref(), Some("My plans"));
    let begins_elsewhere =
        json!([{ "open": "/messages" }, { "follow": { "link": "My notes" } }, hello()]);
    let second = check(
        links,
        [
            ("teacher-1", begins_elsewhere),
            ("teacher-1", follows("My plans")),
        ],
    );
    assert_eq!(told(&second).as_deref(), Some("My plans"));
}

/// Each of these checks is a good one, and the new thing is somewhere. But not certainly a link on the first page.
#[test]
fn whatever_is_not_certain_is_not_said() {
    let link = || json!({ "link": "My notes" });
    let within = json!({ "link": "My notes", "within": { "item": "Measure a shadow" } });
    let by_id = json!({ "data_id": "assignment-1" });
    let named = || json!(["My notes"]);
    let cases = [
        (
            "it begins on another page",
            named(),
            json!([{ "open": "/messages" }, { "follow": link() }, hello()]),
        ),
        (
            "it is on the second page",
            named(),
            json!([{ "open": "/" }, { "follow": { "link": "Messages" } }, { "follow": link() }, hello()]),
        ),
        (
            "something comes before it",
            named(),
            json!([{ "open": "/" }, { "expect_status": 200 }, { "follow": link() }, hello()]),
        ),
        (
            "it depends on what is in a row",
            named(),
            json!([{ "open": "/" }, { "follow": within }, hello()]),
        ),
        (
            "it has no name",
            named(),
            json!([{ "open": "/" }, { "follow": by_id }, hello()]),
        ),
        (
            "it is not among the names",
            json!([]),
            json!([{ "open": "/" }, { "follow": link() }, hello()]),
        ),
        (
            "no link is followed",
            named(),
            json!([{ "open": "/" }, hello()]),
        ),
    ];
    // "Messages" is there before the wish.
    let files = || {
        let mut files = app();
        files.push(file("pages/messages.php", "Messages\n"));
        files
    };
    for (why, links, steps) in cases {
        let answer = check(links, [("teacher-1", steps.clone()), ("teacher-2", steps)]);
        let answers = vec![check_says(1, &answer), code_says(1, MORE)];
        let checked = checked(Setup::new(files(), answers, honest).start());
        assert_eq!(hint(&checked), None, "{why}");
    }
}

/// Somebody has it already, also from an earlier wish that this one is built on. Only its page is new.
#[test]
fn a_link_that_was_there_before_is_not_new() {
    let mut files = app();
    files.push(file("pages/menu.php", "My notes\n"));
    let setup = Setup::new(
        files,
        vec![check_says(1, CHECK), code_says(1, CODE)],
        honest,
    );
    assert_eq!(hint(&checked(setup.start())), None);
}

/// "Not found" is the only reason that says that it was not there.
#[test]
fn a_link_that_failed_for_another_reason_is_not_new() {
    let other: fn(usize, &Run) -> Result<Fails, CheckError> = |number, _| {
        Ok(if number > 2 {
            vec![]
        } else {
            vec![
                (1, 2, FailureReason::InvalidFieldValue),
                (2, 3, FailureReason::ExpectationFailed),
            ]
        })
    };
    let two = check(
        json!(["My notes"]),
        [
            ("teacher-1", follows("My notes")),
            ("teacher-2", follows("My notes")),
        ],
    );
    assert_eq!(told_to(Role::Teacher, &two, other), None);
}

/// The person may try the wish days later, and the program has started again since then.
#[test]
fn it_is_kept_with_the_check() {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
    let setup = Setup::new(app(), answers, honest);
    let first = checked(setup.start());
    assert_eq!(hint(&first), Some("My notes"));
    let look = run(setup.builder().look(&wish().version));
    assert_eq!(look, Ok(Look::Ended(End::Checked(Box::new(first)))));
}

/// The wishes that are in the ledger today have no such word. They stay as good as they are.
#[test]
fn a_check_that_was_kept_without_it_can_still_be_read() {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
    let mut setup = Setup::new(app(), answers, honest);
    let first = checked(setup.start());
    let id = OperationId::new(wish().version.as_str()).unwrap();
    let mut operation = run(setup.fakes.ledger.operation(&id)).unwrap().unwrap();
    let mut frozen = 0;
    for step in &mut operation.steps {
        if let StepState::Done(made) = &mut step.state
            && let Some(Value::Object(check)) = made.get_mut("frozen")
        {
            check.retain(|name, _| ["says", "check"].contains(&name.as_str()));
            frozen += 1;
        }
    }
    assert_eq!(frozen, 1);
    // The same row for the version, and the old operation beside it.
    let old = FakeLedger::default();
    let row = setup.record(&wish().version);
    run(yours_core::ports::ledger::Ledger::save_version(&old, &row)).unwrap();
    run(old.add_operation(&operation)).unwrap();
    setup.fakes.ledger = Arc::new(old);
    let look = run(setup.builder().look(&wish().version));
    let without = Checked {
        look_at: None,
        ..first
    };
    assert_eq!(look, Ok(Look::Ended(End::Checked(Box::new(without)))));
}
