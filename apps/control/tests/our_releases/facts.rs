//! What the owner says about our two apps (spec 05, "What the owner says about the app"). Whether it is true is
//! tried on the real apps, in `releases/test`.

use crate::tree::Tree;
use control::wiring::releases::ReleaseFolder;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use yours_core::formats::check::Action;
use yours_core::ports::updates::ReleaseError;
use yours_testkit::build::{release, school_time};
use yours_testkit::school::School;
use yours_updates::record::AppFacts;

const OURS: [&str; 2] = ["release-1", "release-2"];

fn facts(releases: &Path, id: &str) -> Result<AppFacts, ReleaseError> {
    ReleaseFolder::new(releases.to_owned()).facts(&release(id))
}

fn is_send(step: &Action, button: &str) -> bool {
    let Action::Submit(submit) = step else {
        return false;
    };
    serde_json::to_string(submit).unwrap().contains(button)
}

/// The recorder plays only journeys whose people are all in the check of the wish. So with one journey for each
/// person, whoever a check is about is played.
#[test]
fn everybody_in_the_school_has_a_journey_alone() {
    let everybody: BTreeSet<_> = School::invented()
        .people
        .into_iter()
        .map(|one| one.id)
        .collect();
    for id in OURS {
        let facts = facts(&Tree::the_repo().at("releases"), id).unwrap();
        let mut played = BTreeSet::new();
        for journey in &facts.journeys {
            let people: BTreeSet<_> = journey
                .scenes
                .as_slice()
                .iter()
                .map(|scene| &scene.person)
                .collect();
            assert_eq!(people.len(), 1, "{id}: {}", journey.id);
            played.extend(people.into_iter().cloned());
            assert_eq!(journey.now.0, school_time());
        }
        assert_eq!(played, everybody, "{id}");
    }
}

/// What the ten wishes of first test 2 are about: a task, a hand-in, the messages, the lists, and setting a task.
#[test]
fn each_role_does_what_the_ten_wishes_touch() {
    for id in OURS {
        let facts = facts(&Tree::the_repo().at("releases"), id).unwrap();
        for journey in &facts.journeys {
            let scene = &journey.scenes.as_slice()[0];
            let steps = scene.steps.as_slice();
            let opens = |page: &str| {
                let mut steps = steps.iter();
                steps.any(|step| matches!(step, Action::Open(path) if path.as_str().split('?').next() == Some(page)))
            };
            let sends = |button: &str| steps.iter().any(|step| is_send(step, button));
            let person = scene.person.as_str();
            for page in ["/assignment", "/assignments", "/messages"] {
                assert!(opens(page), "{id}: {person} never opens {page}");
            }
            let buttons = ["Hand in", "Set assignment", "Send message"].map(sends);
            let wanted = match person.split_once('-').unwrap().0 {
                "pupil" => [true, false, true],
                "teacher" => [false, true, true],
                _ => [false, false, false],
            };
            assert_eq!(buttons, wanted, "{id}: {person}");
        }
    }
}

#[test]
fn they_come_along_with_the_releases_and_can_get_better() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    for id in OURS {
        let ours = facts(&tree.at("releases"), id).unwrap();
        assert_eq!(facts(&releases, id).unwrap(), ours);
    }
    // The release has the same ID and hash, and that is all right.
    let mut better = tree.read("releases/release-1.facts.json");
    better.push(b'\n');
    tree.write("releases/release-1.facts.json", &better);
    tree.make(&["--to", releases.to_str().unwrap()]).unwrap();
    assert_eq!(
        fs::read(releases.join("release-1.facts.json")).unwrap(),
        better
    );
}

#[test]
fn a_file_that_is_missing_or_wrong_is_never_an_empty_answer() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let file = releases.join("release-1.facts.json");
    fs::copy(releases.join("release-2.facts.json"), &file).unwrap();
    let why = "release-1.facts.json: release: it is about release-2".to_owned();
    assert_eq!(
        facts(&releases, "release-1"),
        Err(ReleaseError::Damaged { why })
    );
    fs::write(&file, " ".repeat(1024 * 1024 + 1)).unwrap();
    assert!(matches!(
        facts(&releases, "release-1"),
        Err(ReleaseError::Damaged { .. })
    ));
    fs::remove_file(&file).unwrap();
    assert_eq!(facts(&releases, "release-1"), Err(ReleaseError::Missing));
}
