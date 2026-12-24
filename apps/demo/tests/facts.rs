//! What the demo brings with it: the finished wishes, its school, and how a run is told from another.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use demo::cast::{ANA, MIRA, WORK_OF_ANA, WORK_OF_DORIAN};
use demo::run::Run;
use demo::school::school;
use demo::versions::{VersionsError, finished};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use yours_core::formats::change::FilePath;
use yours_core::ids::{BuildHash, Hash};
use yours_core::version::{BuiltOn, WishState};
use yours_testkit::build::release;
use yours_testkit::school::School;

const APP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../guests/class-app");
const WISHES: &str = include_str!("../../../evidence/plans/wishes.md");
const RUN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/first-test-2/run"
);

/// The files after the change, by path. Made on 24 December 2026 with `apply_change` of contracts/, which
/// first test 2 has used, on the first release.
const FILES: [(&str, &[(&str, &str)]); 2] = [
    (
        "wish-02",
        &[
            (
                "lib/html.php",
                "8e69b1ad933ee869b6bcafee8ca76673250ef602ff55758e2f17b7e98d409237",
            ),
            (
                "pages/assignment.php",
                "25b6648ab2fcaa7ff4a9ac07f93e41e96b477ee9ddc31a7118eb8d365678135a",
            ),
            (
                "public/app.css",
                "e90d3bab20e21f842dc0cffbd422168e28cc2d35b5042ec88fc082eea2049dd0",
            ),
        ],
    ),
    (
        "wish-01",
        &[
            (
                "pages/missed-deadlines.php",
                "40d3cd9d6ef33f9eaea4887331293a6d8a51e25c6cb4ae9784e5371d62969d81",
            ),
            (
                "public/app.css",
                "82a4b7a66d305f691bd6cdf14dfd6229d2d1fac1712d1e9ac2c7addd258bdd91",
            ),
        ],
    ),
];

#[test]
fn the_wishes_are_the_frozen_ones_of_first_test_2() {
    let finished = finished(Path::new(APP)).unwrap();
    let authors = finished.iter().map(|one| one.record.author.as_str());
    assert_eq!(authors.collect::<Vec<_>>(), [ANA, MIRA]);
    for (one, (wish, files)) in finished.iter().zip(FILES) {
        let (record, build) = (&one.record, one.record.build.as_ref().unwrap());
        assert_eq!(record.state, WishState::Accepted);
        let words = format!("> \"{}\"\n", record.words.as_str());
        assert!(WISHES.contains(&words), "{words} is not in wishes.md");
        assert_eq!(build.release, release("release-1"));
        assert!(build.made_by.prompt_version.contains("first test 2"));

        let check = std::fs::read(format!("{RUN}/{wish}/build-1/check.json")).unwrap();
        assert_eq!(build.check, serde_json::from_slice(&check).unwrap());
        let hashes = one.files.iter();
        let hashes: BTreeMap<_, _> = hashes
            .map(|file| (file.path.clone(), Hash::of(&file.content)))
            .collect();
        let as_text = hashes.iter();
        let as_text = as_text.map(|(path, hash)| (path.as_str().to_owned(), hash.to_string()));
        let frozen = files.iter();
        let frozen = frozen.map(|(path, hash)| ((*path).to_owned(), (*hash).to_owned()));
        assert_eq!(as_text.collect::<Vec<_>>(), frozen.collect::<Vec<_>>());
        assert_eq!(build.files, hashes);
        let on = BuiltOn::Release(release("release-1"));
        let hash = BuildHash::of(&on, &build.files, &build.check).unwrap();
        assert_eq!(build.hash, hash);
    }
}

/// Her app saves the ticks under this name, and the data service refuses every other family.
#[test]
fn anas_version_may_save_her_ticks() {
    let finished = finished(Path::new(APP)).unwrap();
    let ana = finished.first().expect("Ana has a version");
    let page = FilePath::new("pages/assignment.php").unwrap();
    let page = ana.files.iter().find(|file| file.path == page).unwrap();
    let page = String::from_utf8_lossy(&page.content);
    let saves = format!("saveExtra('{}'", ana.record.family);
    assert!(page.contains(&saves), "no {saves}");
    let mira = finished.get(1).expect("Mira has a version");
    assert_ne!(mira.record.family, ana.record.family);
    assert_ne!(mira.record.id, ana.record.id);
}

#[test]
fn a_changed_app_is_no_reason_to_show_something_else() {
    let empty = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    let why = finished(empty).expect_err("there is no app");
    assert!(matches!(
        why,
        VersionsError::App(_) | VersionsError::DoesNotFit { .. }
    ));
}

#[test]
fn the_school_can_be_shown_and_is_still_the_same_school() {
    let (ours, first) = (school(), School::invented());
    // Texts, and nothing that a rule or a check looks at.
    assert_eq!(ours.now, first.now);
    assert_eq!(ours.people, first.people);
    assert_eq!(ours.classes, first.classes);
    assert_eq!(ours.parents, first.parents);
    assert_eq!(ours.submissions, first.submissions);
    assert!(
        ours.submissions
            .iter()
            .any(|one| one.work.as_str() == WORK_OF_ANA)
    );
    assert!(
        ours.submissions
            .iter()
            .any(|one| one.work.as_str() == WORK_OF_DORIAN)
    );
    let when = |school: &School| {
        let tasks = school.assignments.iter();
        let tasks = tasks.map(|one| (one.id, one.class.clone(), one.deadline, one.created_at));
        tasks.collect::<Vec<_>>()
    };
    assert_eq!(when(&ours), when(&first));

    for task in &ours.assignments {
        let title = task.title.as_str();
        assert!(title.chars().count() <= 60, "{title}");
    }
    for message in &ours.messages {
        let text = message.text.as_str();
        assert!(!text.contains('<'), "{text}");
    }
    let class = ours.classes.iter().find(|class| {
        let mut pupils = class.pupils.iter();
        pupils.any(|pupil| pupil.as_str() == ANA)
    });
    let class = &class.unwrap().id;
    let field = ours.assignments.iter().find(|task| u64::from(task.id) == 5);
    let field = field.unwrap();
    assert!(field.class == *class && field.deadline > ours.now);
    assert_eq!(field.title.as_str(), "Keep a field notebook");
    assert!(field.instructions.as_str().matches('.').count() >= 3);
}

#[test]
fn a_run_is_over_when_its_process_has_ended() {
    let this = Run::this().expect("/proc knows this process");
    assert_eq!(this.process, std::process::id());
    assert!(!this.is_over());
    // The number was used again.
    let earlier = Run {
        started: this.started - 1,
        ..this
    };
    assert!(earlier.is_over());

    let mut child = Command::new("cat");
    let mut child = child.stdin(Stdio::piped()).spawn().unwrap();
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).unwrap();
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    let childs = Run {
        process: child.id(),
        started: fields.split(' ').nth(19).unwrap().parse().unwrap(),
    };
    assert!(!childs.is_over());
    drop(child.stdin.take());
    child.wait().unwrap();
    assert!(childs.is_over());
}

#[test]
fn only_our_labels_are_read() {
    let run = Run {
        process: 4711,
        started: 123_456,
    };
    assert_eq!(run.to_string(), "4711-123456");
    assert_eq!(Run::read("4711-123456"), Some(run));
    for other in [
        "",
        "4711",
        "4711-",
        "-5",
        "a-b",
        "1-2-3",
        "4711-123456 ",
        "+1-2",
        "1-+2",
    ] {
        assert_eq!(Run::read(other), None, "{other:?}");
    }
}
