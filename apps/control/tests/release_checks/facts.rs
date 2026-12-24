//! What the owner says about the app, tried on the real apps: every journey does something, and every page that they
//! come to is in the list, and the other way round.

use crate::stage::{NEW, OLD, Signs, Stage};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use yours_core::formats::check::Check;
use yours_core::formats::release::OperationKind;
use yours_testkit::build::release;
use yours_testkit::school::School;
use yours_updates::compare::{CompareInput, Run, Verdict, compare};
use yours_updates::record::{AppFacts, FROM_THE_CHECK};

pub fn facts(id: &str) -> AppFacts {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../releases");
    let releases = control::wiring::releases::ReleaseFolder::new(folder);
    releases.facts(&release(id)).unwrap()
}

/// Everybody looks at the first page, so that everybody's journey is played.
fn everybody() -> Check {
    let people = School::invented().people;
    let scenes: Vec<_> = people
        .iter()
        .map(|person| json!({ "as": person.id, "steps": [{ "open": "/" }] }))
        .collect();
    serde_json::from_value(json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": scenes,
    }))
    .unwrap()
}

/// All pages that this app showed, without what is not there: the old app has no `/upcoming`.
fn shown(run: &Run) -> BTreeSet<String> {
    let steps = run.steps.values();
    let good = steps.filter(|step| step.page.as_ref().is_ok_and(|page| page.status == 200));
    good.map(|step| step.address.split(['?', '#']).next().unwrap().to_owned())
        .collect()
}

/// What each journey saves, in the words of the release.
fn saves(run: &Run, journey: &str) -> Vec<String> {
    let steps = run
        .steps
        .iter()
        .filter(|(key, _)| key.journey.as_str() == journey);
    let operations = steps.flat_map(|(_, step)| &step.operations);
    let saves = operations.filter(|one| one.kind == OperationKind::Write && one.allowed);
    saves.map(|one| one.operation.to_string()).collect()
}

/// Steps that no world can do. Whoever made a slip in a journey finds it here.
fn impossible(input: &CompareInput) -> Vec<String> {
    let runs = [&input.a, &input.b];
    let nobody_can = input
        .steps
        .iter()
        .filter(|key| !runs.iter().any(|run| run.steps[key].possible));
    nobody_can
        .map(|key| format!("{}, step {}", key.journey, key.step))
        .collect()
}

fn check_saves(run: &Run, set: &str) {
    for person in School::invented().people {
        let journey = format!("day-of-{}", person.id);
        let wanted: &[&str] = match person.id.as_str().split_once('-').unwrap().0 {
            "pupil" => &["submissions.create", "messages.create"],
            "teacher" => &[set, "messages.create"],
            _ => &[],
        };
        assert_eq!(saves(run, &journey), wanted, "{journey}");
    }
}

/// An update to the second release, of a version that changes nothing.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn the_journeys_of_an_update_reach_every_page_and_save_in_both_releases() {
    let facts = facts(NEW);
    let input = Stage::new()
        .await
        .records(
            [OLD, OLD, OLD, NEW, NEW],
            [None; 5],
            &everybody(),
            facts.clone(),
        )
        .await;
    assert_eq!(impossible(&input), Vec::<String>::new());
    assert_eq!(shown(&input.b), facts.known_pages);
    let old = self::facts(OLD).known_pages;
    assert_eq!(shown(&input.a), old);
    check_saves(&input.a, "assignments.create");
    check_saves(&input.b, "assignments.schedule");
    let found = compare(&input);
    assert_eq!(found.unreached, BTreeSet::new());
    let other: Vec<_> = found
        .steps
        .iter()
        .filter(|(_, verdict)| **verdict != Verdict::Same)
        .collect();
    assert!(
        other.is_empty() && found.overall == Verdict::Same,
        "{other:?}"
    );
}

#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn the_journeys_of_the_first_release_reach_every_page_of_it() {
    let facts = facts(OLD);
    let input = Stage::new()
        .await
        .records([OLD; 5], [None; 5], &everybody(), facts.clone())
        .await;
    assert_eq!(impossible(&input), Vec::<String>::new());
    assert_eq!(shown(&input.b), facts.known_pages);
    check_saves(&input.b, "assignments.create");
    assert_eq!(compare(&input).overall, Verdict::Same);
}

/// The wish signs messages. Its check is only about the first page, so the journeys of the owner are the only ones
/// that can see that it was built again without the signature.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_journey_finds_what_the_check_of_the_wish_does_not_look_at() {
    let signs = [
        None,
        None,
        Some(Signs::All),
        None,
        Some(Signs::WithAnotherWord),
    ];
    let input = Stage::new()
        .await
        .records([OLD, OLD, OLD, NEW, NEW], signs, &everybody(), facts(NEW))
        .await;
    let found = compare(&input);
    let failed: BTreeSet<_> = found
        .steps
        .iter()
        .filter(|(_, verdict)| matches!(verdict, Verdict::Failed(_)))
        .map(|(key, _)| key.journey.to_string())
        .collect();
    assert!(
        failed.contains("day-of-pupil-1") && failed.contains("day-of-teacher-1"),
        "{failed:?}"
    );
    assert!(!failed.contains(FROM_THE_CHECK), "{failed:?}");
}
