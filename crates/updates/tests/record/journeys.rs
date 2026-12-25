//! Which journeys are played, and what else the comparison gets.

use crate::site::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use yours_core::formats::journey::{Journey, JourneyId, Source};
use yours_core::ports::versions::CheckError;
use yours_testkit::build::person;
use yours_updates::compare::LockedCheck;
use yours_updates::record::{
    BadJourney, FROM_THE_CHECK, Limits, Outside, PAGES_OF_THE_CHECK, Recorder,
};

fn open(path: &str) -> Value {
    json!([{ "open": path }])
}

/// First what the wish is about, then the app as the check left it. Nobody plays who doesn't use the version.
#[test]
fn the_journeys_of_the_owner_come_after_the_check() {
    let mut stage = stage(json!([]));
    stage.check = check(&[("pupil-1", open("/1")), ("teacher-1", open("/2"))]);
    stage.app.journeys = vec![
        journey("zoo", &[("teacher-1", open("/3")), ("pupil-1", open("/4"))]),
        journey(
            "strangers",
            &[("pupil-1", open("/no")), ("parent-1", open("/no"))],
        ),
        journey("all", &[("pupil-1", open("/5"))]),
    ];
    let input = stage.records();
    for world in 0..5 {
        assert_eq!(
            stage.asked(world),
            ["GET /1", "GET /2", "GET /3", "GET /4", "GET /5"]
        );
    }
    let expected = [
        key(FROM_THE_CHECK, 1, "pupil-1"),
        key(FROM_THE_CHECK, 2, "teacher-1"),
        key("zoo", 1, "teacher-1"),
        key("zoo", 2, "pupil-1"),
        key("all", 1, "pupil-1"),
    ];
    assert_eq!(input.steps, expected.into());
}

/// The check can be about other people, and the version can work for them only.
#[test]
fn whoever_made_the_wish_plays_too() {
    let mut stage = stage(open("/1"));
    stage.author = Some(person("pupil-3"));
    stage.app.journeys = vec![
        journey("strangers", &[("pupil-4", open("/no"))]),
        journey("author", &[("pupil-3", open("/2"))]),
        journey("both", &[("pupil-3", open("/3")), ("pupil-1", open("/4"))]),
    ];
    let input = stage.records();
    for world in 0..5 {
        assert_eq!(
            stage.asked(world),
            ["GET /1", "GET /1", "GET /2", "GET /3", "GET /4"]
        );
    }
    let expected = [
        key(FROM_THE_CHECK, 1, "pupil-1"),
        key(PAGES_OF_THE_CHECK, 1, "pupil-3"),
        key("author", 1, "pupil-3"),
        key("both", 1, "pupil-3"),
        key("both", 2, "pupil-1"),
    ];
    assert_eq!(input.steps, expected.into());
}

/// The wish shows on the pages where its check ends, and the owner's journeys may open none of them. So whoever
/// plays without being in the check opens them, each once, and saves nothing there.
#[test]
fn whoever_is_not_in_the_check_opens_its_pages() {
    let save = json!({"submit": {"form": {"label": "Save"}, "fields": []}});
    let steps = json!([{"open": "/task"}, save, {"open": "/list"}, {"follow": {"link": "Moved"}}]);
    let mut stage = stage(steps);
    stage.all(
        "GET /task",
        html("<form method=\"post\"><button>Save</button></form>"),
    );
    stage.all("POST /task", redirect(303, "/task"));
    stage.all("GET /list", html("<a href=\"/moved\">Moved</a>"));
    stage.all("GET /moved", redirect(302, "/new"));
    stage.app.journeys = vec![journey("day", &[("pupil-3", open("/day"))])];
    let check = [
        "GET /task",
        "POST /task",
        "GET /task",
        "GET /list",
        "GET /moved",
        "GET /new",
    ];
    stage.records();
    assert_eq!(stage.asked(A), check, "everybody who plays is in the check");

    stage.author = Some(person("pupil-3"));
    let before = stage.seen().len();
    let input = stage.records();
    for world in 0..5 {
        let seen = stage.seen().split_off(before).into_iter();
        let its = seen.filter(|seen| seen.world == world);
        let (its, others): (Vec<_>, Vec<_>) = its.partition(|seen| seen.person == "pupil-3");
        let what = |seen: Vec<Seen>| -> Vec<_> { seen.into_iter().map(|seen| seen.what).collect() };
        assert_eq!(what(others), check);
        assert_eq!(
            what(its),
            ["GET /task", "GET /list", "GET /new", "GET /day"]
        );
    }
    let of_the_check = (1..=4).map(|step| key(FROM_THE_CHECK, step, "pupil-1"));
    let of_the_author = (1..=3).map(|step| key(PAGES_OF_THE_CHECK, step, "pupil-3"));
    let mut expected: BTreeSet<_> = of_the_check.chain(of_the_author).collect();
    expected.insert(key("day", 1, "pupil-3"));
    assert_eq!(input.steps, expected);
}

#[test]
fn a_journey_that_cannot_be_used_is_refused_at_the_start() {
    let good = || journey("good", &[("pupil-1", open("/"))]);
    let with_id = |id: &str| journey(id, &[("teacher-1", open("/"))]);
    let id = |id: &str| JourneyId::new(id).unwrap();
    let not_opened = [
        ("pupil-1", open("/")),
        ("pupil-1", json!([{"follow": {"link": "On"}}])),
    ];
    let mut of_a_person = with_id("private");
    of_a_person.source = Source::Person {
        person: person("teacher-1"),
    };
    let refused = |journeys: Vec<Journey>| {
        let mut stage = stage(open("/"));
        stage.app.journeys = journeys;
        let outside = Outside {
            observations: stage.observations(),
            names: stage.names(),
            clock: stage.clock(),
            compare: all_same,
        };
        Recorder::new(outside, stage.app.clone(), Limits::default()).err()
    };
    assert_eq!(refused(vec![good(), with_id("other")]), None);
    for (journeys, why) in [
        (
            vec![good(), with_id("good")],
            BadJourney::IdTwice(id("good")),
        ),
        (
            vec![good(), with_id(FROM_THE_CHECK)],
            BadJourney::IdTwice(id(FROM_THE_CHECK)),
        ),
        (
            vec![good(), with_id(PAGES_OF_THE_CHECK)],
            BadJourney::IdTwice(id(PAGES_OF_THE_CHECK)),
        ),
        (
            vec![good(), journey("late", &not_opened)],
            BadJourney::NotOpened(id("late")),
        ),
        (
            vec![good(), of_a_person],
            BadJourney::OfAPerson(id("private")),
        ),
    ] {
        assert_eq!(refused(journeys), Some(why));
    }
}

/// It can't be used in any world, so this is not the version's fault.
#[test]
fn a_check_that_cannot_be_played_is_a_bad_check() {
    let follow = json!([{"follow": {"link": "On"}}]);
    let mut stage = stage(json!([]));
    stage.check = check(&[("pupil-1", open("/")), ("pupil-1", follow)]);
    assert!(matches!(stage.tries(), Err(CheckError::BadCheck { .. })));
    assert_eq!(stage.seen(), []);

    // Only the page shows that both names mean one field.
    let field = json!({"label": "Note", "value": "x"});
    let twice = json!({"submit": {"form": {"label": "Save"}, "fields": [field, field]}});
    let stage = crate::site::stage(json!([{"open": "/"}, twice]));
    let form =
        "<form method=\"post\"><label>Note <input name=\"n\"></label><button>Save</button></form>";
    stage.all("GET /", html(form));
    assert!(matches!(stage.tries(), Err(CheckError::BadCheck { .. })));
    assert_eq!(stage.seen().len(), 5);
}

/// None of it comes from a version.
#[test]
fn the_comparison_gets_what_the_owner_wrote_down() {
    let mut stage = stage(open("/"));
    stage.app.shared_parts = vec!["nav".to_owned(), "footer".to_owned()];
    stage.app.known_pages = BTreeSet::from(["/".to_owned(), "/messages".to_owned()]);
    let input = stage.records();
    assert_eq!(input.shared_parts, stage.app.shared_parts);
    assert_eq!(input.known_pages, stage.app.known_pages);
    assert_eq!(input.renames, new_release().renames);
    assert!(!input.renames.is_empty());
    // The run asks the check in another world, and nobody moves if it did not pass.
    assert_eq!(input.locked_check, LockedCheck::Passed);
}
