//! The recorder and the comparison together, with what both releases of the class app really show and save. In the
//! second release, a message has a new field.

use crate::stage::{Signs, Stage};
use serde_json::json;
use std::collections::BTreeSet;
use yours_core::formats::check::Check;
use yours_core::formats::release::OperationKind;
use yours_updates::compare::{CompareInput, Fault, Look, Run, Verdict, compare};

/// A pupil writes a message and hands in work, and others look at it.
fn day() -> Check {
    let message = |to: &str, text: &str| {
        json!({ "submit": { "form": { "label": "Send message" }, "fields": [
            { "label": "Recipient", "value": to },
            { "label": "Pupil", "value": "Ana Mără" },
            { "label": "Message", "value": text },
        ]}})
    };
    let work = json!({ "submit": { "form": { "label": "Hand in" }, "fields": [
        { "label": "Work", "value": "I learned how to read a map." },
    ]}});
    let reflection = json!({ "follow": { "link": "A short reflection" } });
    serde_json::from_value(json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [
            { "as": "pupil-1", "steps": [
                { "open": "/messages" },
                message("Mira Lumen", "Could I bring a compass?"),
                { "open": "/assignments" }, reflection, work,
            ]},
            { "as": "teacher-1", "steps": [
                { "open": "/messages" },
                message("Ana Mără", "Yes, and a pencil too."),
                { "open": "/assignments" }, reflection, { "follow": { "link": "View hand-ins" } },
            ]},
            { "as": "parent-1", "steps": [{ "open": "/" }, { "open": "/messages" }] },
        ],
    }))
    .unwrap()
}

/// Two of its twelve steps end on the page of the task, with the work on it.
const HANDS_IN: u16 = 5;
const READS_THE_WORK: u16 = 9;

/// How many saves were made, and which.
fn saves(run: &Run) -> (usize, BTreeSet<String>) {
    let all = run.steps.values().flat_map(|step| &step.operations);
    let saves = all.filter(|one| one.kind == OperationKind::Write && one.allowed);
    let names: Vec<_> = saves.map(|save| save.operation.to_string()).collect();
    (names.len(), names.into_iter().collect())
}

async fn verdict(again: Signs) -> (CompareInput, Verdict) {
    let input = Stage::new().await.compares(&day(), again).await;
    let overall = compare(&input).overall;
    (input, overall)
}

#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_wish_that_works_as_before_is_only_asked_about_where_the_release_moved_its_text() {
    let (input, overall) = verdict(Signs::All).await;
    // The second release puts the work into the box of the task. Nobody but a person knows if it belongs there.
    let mut asked = compare(&input).steps;
    asked.retain(|_, verdict| *verdict != Verdict::Same);
    let asked: Vec<_> = asked
        .into_iter()
        .map(|(key, why)| (key.step, looks_different(&why)))
        .collect();
    assert_eq!(asked, [(HANDS_IN, true), (READS_THE_WORK, true)]);
    assert!(looks_different(&overall), "{overall:?}");
    // Otherwise there was nothing to compare.
    for run in [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus] {
        let names = ["messages.create", "submissions.create"].map(str::to_owned);
        assert_eq!(saves(run), (3, BTreeSet::from(names)));
        assert!(
            run.steps
                .values()
                .all(|step| step.possible && step.page.is_ok())
        );
    }
}

#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_version_that_saves_something_else_has_failed() {
    for again in [
        Signs::OnlyMessages,
        Signs::WithAnotherWord,
        Signs::AndTellsNobody,
    ] {
        let (_, overall) = verdict(again).await;
        assert!(is_wrong_save(&overall), "{again:?}: {overall:?}");
    }
}

fn looks_different(verdict: &Verdict) -> bool {
    matches!(verdict, Verdict::NeedsPerson(why) if why.kind == Look::LooksDifferent)
}

fn is_wrong_save(verdict: &Verdict) -> bool {
    matches!(verdict, Verdict::Failed(why) if why.kind == Fault::Saves)
}
