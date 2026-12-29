//! What the owner says about our two apps (spec 05, "What the owner says about the app"). Whether it is true is
//! tried on the real apps, in `releases/test`.

use crate::tree::Tree;
use control::wiring::facts::{Comparing, WithFacts};
use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use yours_core::formats::check::{Action, Step};
use yours_core::ports::updates::{FourWay, ReleaseError, Releases};
use yours_core::ports::versions::CheckError;
use yours_testkit::answers::FakeObservations;
use yours_testkit::build::{person, release, school_time};
use yours_testkit::live::FakeLive;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_updates::compare::compare;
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

/// Otherwise it would end at its first comparison, after minutes of work.
#[tokio::test]
async fn no_update_begins_to_a_release_that_the_owner_has_said_nothing_about() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let folder = Arc::new(ReleaseFolder::new(releases.clone()));
    let id = release("release-2");
    let read = folder.release(&id).await.unwrap();
    assert_eq!(WithFacts(folder.clone()).release(&id).await, Ok(read));

    let file = releases.join("release-2.facts.json");
    for (change, wanted) in [(Some("{}"), "does not follow"), (None, "there is no")] {
        match change {
            Some(text) => fs::write(&file, text).unwrap(),
            None => fs::remove_file(&file).unwrap(),
        }
        let refused = WithFacts(folder.clone()).release(&id).await;
        let Err(ReleaseError::Damaged { why }) = refused else {
            panic!("{refused:?}")
        };
        assert!(why.contains("release-2.facts.json"), "{why}");
        assert!(why.contains(wanted), "{why}");
    }
}

/// The run gets it with the release that comes, and no version has a say in it.
#[tokio::test]
async fn what_the_owner_calls_endless_comes_with_the_release() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let folder = Arc::new(ReleaseFolder::new(releases.clone()));
    let id = release("release-2");
    let endless = async || WithFacts(folder.clone()).release(&id).await;
    // Nothing of the class app goes on without an end.
    assert_eq!(endless().await.unwrap().endless_pages, BTreeSet::new());

    let file = releases.join("release-2.facts.json");
    let mut facts: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    facts["endless_pages"] = json!(["/messages"]);
    fs::write(&file, facts.to_string()).unwrap();
    let named = BTreeSet::from(["/messages".to_owned()]);
    assert_eq!(endless().await.unwrap().endless_pages, named);

    facts["endless_pages"] = json!(["/messages", "/nowhere"]);
    fs::write(&file, facts.to_string()).unwrap();
    let Err(ReleaseError::Damaged { why }) = endless().await else {
        panic!("it was not refused")
    };
    assert!(why.contains("endless_pages, entry 2"), "{why}");
}

/// Otherwise the owner would hear it only after the copy, and the machines would have been started for nothing.
#[tokio::test]
async fn no_update_begins_to_a_release_with_more_steps_than_we_play() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let folder = Arc::new(ReleaseFolder::new(releases.clone()));
    let id = release("release-2");
    let checks = folder.release(&id).await.unwrap().owner_checks;
    let does = |step: &&Step| matches!(step, Step::Do(_));
    let scenes = checks.iter().flat_map(|check| check.scenes.as_slice());
    let of_the_checks = scenes.flat_map(|scene| scene.steps.as_slice().iter().filter(does));
    let of_the_checks = of_the_checks.count();
    assert!(of_the_checks > 0);

    let file = releases.join("release-2.facts.json");
    let mut facts: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let one = facts["journeys"][0].clone();
    let who = one["scenes"][0]["as"].clone();
    let page = facts["known_pages"][0].clone();
    for (steps, is_over) in [(2_000, false), (2_001, true)] {
        let opens = vec![json!({ "open": page }); steps - of_the_checks];
        // A scene has at most 50.
        let journeys = opens.chunks(50).enumerate().map(|(number, opens)| {
            let mut journey = one.clone();
            journey["id"] = json!(format!("journey-{number}"));
            journey["scenes"] = json!([{ "as": who, "steps": opens }]);
            journey
        });
        facts["journeys"] = journeys.collect();
        fs::write(&file, facts.to_string()).unwrap();
        let answer = WithFacts(folder.clone()).release(&id).await;
        if !is_over {
            assert!(answer.is_ok(), "{answer:?}");
            continue;
        }
        let Err(ReleaseError::Damaged { why }) = answer else {
            panic!("{answer:?}")
        };
        assert!(why.contains("2001 steps") && why.contains("2000"), "{why}");
    }
}

/// A release can come while `control` runs, with somebody in its journeys who is in no other release.
#[tokio::test]
async fn who_is_in_the_journeys_is_read_for_the_release_that_comes() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let folder = Arc::new(ReleaseFolder::new(releases.clone()));
    let [first, second] = OURS.map(release);
    let first = folder.release(&first).await.unwrap();
    let second = folder.release(&second).await.unwrap();
    let four_way = Comparing {
        releases: WithFacts(folder),
        observations: Arc::new(FakeObservations::default()),
        names: Arc::new(FakeLive::default()),
        clock: Arc::new(FakeClock::new(school_time())),
        compare,
    };
    let everybody = School::invented().people.into_iter().map(|one| one.id);
    let everybody: BTreeSet<_> = everybody.collect();
    assert_eq!(four_way.people(&second).await, Ok(everybody.clone()));

    let file = releases.join("release-2.facts.json");
    let text = fs::read_to_string(&file).unwrap();
    let with_a_guest = text.replace(r#""as": "pupil-1""#, r#""as": "pupil-99""#);
    assert_ne!(text, with_a_guest);
    fs::write(&file, with_a_guest).unwrap();
    let people = four_way.people(&second).await.unwrap();
    assert!(people.contains(&person("pupil-99")), "{people:?}");
    assert_eq!(four_way.people(&first).await, Ok(everybody));

    fs::remove_file(&file).unwrap();
    // The comparison asks in the same way, before anybody opens a page. So no version can have caused it.
    let not_read = four_way.people(&second).await;
    let is_ours = matches!(not_read, Err(CheckError::NotBegun(_)));
    assert!(is_ours, "{not_read:?}");
}

#[test]
fn a_page_is_known_if_any_release_has_it() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let folder = ReleaseFolder::new(releases.clone());
    let [first, second] = OURS.map(|id| facts(&releases, id).unwrap().known_pages);
    assert_ne!(first, second);
    assert_eq!(folder.known_pages().unwrap(), &first | &second);
    // The update to this release is refused, and the others go on.
    fs::write(releases.join("release-2.facts.json"), "{}").unwrap();
    assert_eq!(folder.known_pages().unwrap(), first);

    let nowhere = ReleaseFolder::new(releases.join("nowhere")).known_pages();
    assert!(
        matches!(nowhere, Err(ReleaseError::Failed { .. })),
        "{nowhere:?}"
    );
}
