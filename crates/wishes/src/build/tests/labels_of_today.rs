//! A release can give a label of the app another text. The AI hears the labels of the release that the wish is built on,
//! and its test is held against them. `names_of_today.rs` tells the whole story of one such wish.

use super::code::{CODE, checked, code_says};
use super::runs::{CHECK, Setup, check_says, honest};
use super::support::{NOTHING, app, as_part, part};
use crate::build::{Cards, End, No, NoCard, NotYet};
use serde_json::{Value, json};
use yours_core::formats::check::Check;
use yours_core::formats::release::{AppSource, ImageRef, LabelRename};
use yours_core::ids::Hash;
use yours_core::ports::live::{LiveStore, ReleaseState, Switch};
use yours_core::ports::model::ModelError;
use yours_core::ports::updates::{NewRelease, ReleaseError};
use yours_core::serves::World;
use yours_testkit::build::{label_rename, operation, release};
use yours_testkit::model::Recording;
use yours_testkit::run;

/// The names of the app in its first release.
const FILE: &str = include_str!("../../../../../contracts/check/app-names.json");
/// The first one stands in that file. Release 2 calls the field the second.
const OLD: &str = "Deadline";
const NEW: &str = "Due date and time";
/// An invented entry, for a release that has renamed more than one label.
const WORK: [&str; 2] = ["Work", "What you did"];

/// An answer that ends the wish.
const NO: &str = r#"{"no":"scripts"}"#;

/// It changes nothing.
pub(super) fn plain_release(id: &str) -> NewRelease {
    let image = format!("app@sha256:{}", Hash::of(id.as_bytes()));
    NewRelease {
        id: release(id),
        previous: None,
        app: AppSource::Image {
            reference: ImageRef::new(image).unwrap(),
        },
        migrations: vec![],
        owner_checks: vec![],
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    }
}

fn written_down(setup: &Setup, id: &str, label_renames: Vec<LabelRename>) {
    setup.fakes.releases.add(NewRelease {
        label_renames,
        ..plain_release(id)
    });
}

/// `None`: nobody has written the live release down.
fn setup(renames: Option<Vec<LabelRename>>, answers: Vec<Recording>) -> Setup {
    let setup = Setup::new(app(), answers, honest);
    if let Some(renames) = renames {
        written_down(&setup, "release-1", renames);
    }
    setup
}

/// The live release has renamed two labels.
fn after_the_update(answers: Vec<Recording>) -> Setup {
    let renames = vec![label_rename(OLD, NEW), label_rename(WORK[0], WORK[1])];
    setup(Some(renames), answers)
}

/// The test sends a form of the app and looks for the new text. `own` are the labels that it declares.
fn sends(submit: &Value, own: &[&str]) -> String {
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": own, "records": [] },
        "scenes": [{ "as": "teacher-1", "steps": [
            { "open": "/" },
            { "submit": submit },
            { "expect_text": { "target": { "page": true }, "contains": "Hello" } },
        ] }],
    });
    json!({ "says": "The test sets a task.", "check": check }).to_string()
}

fn types_into(fields: &[&str], own: &[&str]) -> String {
    let field = |label: &&str| json!({ "label": label, "value": "2027-01-20T16:00" });
    let fields: Vec<_> = fields.iter().map(field).collect();
    let submit = json!({ "form": { "heading": "New assignment" }, "fields": fields });
    sends(&submit, own)
}

fn labels(check: &Check) -> Vec<&str> {
    let labels = check.names.labels.as_slice().iter();
    labels.map(|label| label.as_str()).collect()
}

/// What each question says about the names of the app, in order. The one about the code has no such part.
fn known_names(setup: &Setup) -> Vec<String> {
    let questions = setup.questions();
    let names = questions.iter();
    names
        .filter_map(|question| part(question, "KNOWN NAMES"))
        .collect()
}

/// Our published numbers come from these questions, and only the same question gets the answer that is paid already.
#[test]
fn without_a_renamed_label_the_names_are_those_of_the_file_to_the_letter() {
    for renames in [None, Some(vec![])] {
        let answers = vec![
            check_says(1, "no test"),
            check_says(2, CHECK),
            code_says(1, CODE),
        ];
        let setup = setup(renames, answers);
        checked(setup.start());
        // Two about the test and one about the cards.
        assert_eq!(known_names(&setup), [FILE; 3]);
    }
}

#[test]
fn a_renamed_label_has_its_new_text_in_each_question() {
    let answers = vec![
        check_says(1, "no test"),
        check_says(2, CHECK),
        code_says(1, CODE),
    ];
    let setup = after_the_update(answers);
    checked(setup.start());
    let today = [[OLD, NEW], WORK]
        .iter()
        .fold(FILE.to_owned(), |text, [old, new]| {
            let old = format!("{old:?}");
            assert_eq!(text.matches(&old).count(), 1);
            text.replace(&old, &format!("{new:?}"))
        });
    assert_eq!(known_names(&setup), [today.as_str(); 3]);
}

/// Without the wish, such a test fails as if the wish were missing. It would be locked, and no code could pass it.
#[test]
fn a_test_that_looks_for_an_old_label_is_written_again_before_it_runs() {
    let a_button = json!({ "form": { "label": OLD }, "fields": [] });
    let why = |old, new| {
        format!(
            "The label \"{old}\" is neither in KNOWN NAMES nor in names. The app calls it \"{new}\" now."
        )
    };
    let deadline = why(OLD, NEW);
    for (answer, why) in [
        (types_into(&[OLD], &[]), &deadline),
        (sends(&a_button, &[]), &deadline),
        // It knows the new label, and one step still has the old one.
        (types_into(&[NEW, OLD], &[NEW]), &deadline),
        (types_into(&[NEW, WORK[0]], &[]), &why(WORK[0], WORK[1])),
    ] {
        let setup = after_the_update(vec![check_says(1, &answer), check_says(2, NO)]);
        assert_eq!(setup.start(), Ok(End::No(No::Scripts)), "{answer}");
        assert_eq!(setup.asked(), ["wish-check 1", "wish-check 2"], "{answer}");
        assert_eq!((setup.runs().len(), setup.worlds()), (0, 0), "{answer}");
        let again = &setup.questions()[1];
        assert_eq!(part(again, "YOUR LAST ANSWER"), as_part(&answer));
        assert_eq!(part(again, "WHY IT CANNOT BE USED"), as_part(why));
    }
}

/// The check runner takes a label that nobody has declared only if the first release has it.
#[test]
fn a_new_label_of_the_app_is_declared_for_the_ai() {
    let both = [NEW, WORK[1]];
    for (fields, own, expected) in [
        (&both[..], &[][..], &both[..]),
        (&both, &both[..1], &both),
        (&both[..1], &both[..1], &both[..1]),
        // No step looks for the other one.
        (&both[1..], &[], &both[1..]),
    ] {
        let answers = vec![check_says(1, &types_into(fields, own)), code_says(1, CODE)];
        let setup = after_the_update(answers);
        let made = checked(setup.start());
        assert_eq!(labels(&made.check), expected, "{fields:?} {own:?}");
        let runs = setup.runs();
        assert!(!runs.is_empty());
        assert!(runs.iter().all(|run| run.check == made.check));
    }
}

/// 32 fit into the list. The test can't be locked without the last one.
#[test]
fn a_new_label_without_room_for_it_is_told() {
    let own: Vec<_> = (1..=32).map(|number| format!("Label {number}")).collect();
    let own: Vec<_> = own.iter().map(String::as_str).collect();
    let answer = types_into(&[NEW], &own);
    let setup = after_the_update(vec![check_says(1, &answer), check_says(2, NO)]);
    assert_eq!(setup.start(), Ok(End::No(No::Scripts)));
    assert_eq!(setup.runs().len(), 0);
    let why = part(&setup.questions()[1], "WHY IT CANNOT BE USED").unwrap();
    assert!(why.contains("over 32 labels"), "{why}");
}

/// The wish can bring a label that the app had once. As in an update, one that the test declares is its own.
#[test]
fn a_test_can_declare_the_old_label_as_its_own() {
    let answer = types_into(&[OLD, NEW], &[OLD]);
    let setup = after_the_update(vec![check_says(1, &answer), code_says(1, CODE)]);
    assert_eq!(labels(&checked(setup.start()).check), [OLD, NEW]);
    assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"]);
}

/// Otherwise a person is sent to something that is not there any more.
#[test]
fn already_leads_to_a_label_of_today() {
    let already = |label: &str| json!({ "no": "already", "look_at": label }).to_string();
    let answers = vec![check_says(1, &already(OLD)), check_says(2, &already(NEW))];
    let setup = after_the_update(answers);
    let Ok(End::No(no)) = setup.start() else {
        panic!("{:?}", setup.asked())
    };
    let sentence = "The app can do this now. Look at \"Due date and time\".";
    assert_eq!(no.to_string(), sentence);
    let why = r#""look_at" has to be a text from KNOWN NAMES, letter for letter."#;
    let again = &setup.questions()[1];
    assert_eq!(part(again, "WHY IT CANNOT BE USED"), as_part(why));
}

/// Release 2 goes live, and everybody keeps what they use.
fn switches(setup: &Setup) {
    run(async {
        let live = &setup.fakes.live;
        let everyone = live.everyone(&World::Live).await.unwrap().into_iter();
        let people = everyone.map(|(person, access)| (person, access.version().clone()));
        let switch = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: people.collect(),
        };
        live.close_gate(&World::Live).await.unwrap();
        live.switch(&World::Live, &switch).await.unwrap();
        live.open_gate(&World::Live).await.unwrap();
    });
}

/// It has read the files of release 1. With the names of the live release, the AI would hear a word that no page of these
/// files has.
#[test]
fn a_wish_that_an_update_overtakes_keeps_the_names_of_its_own_release() {
    let answers = vec![
        check_says(1, "no test"),
        check_says(2, CHECK),
        code_says(1, CODE),
    ];
    let setup = setup(Some(vec![]), answers);
    written_down(&setup, "release-2", vec![label_rename(OLD, NEW)]);
    setup.fakes.model.faults.next((), ModelError::Busy);
    let end = setup.start();
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    switches(&setup);
    let live = run(setup.fakes.live.live(&World::Live)).unwrap();
    assert_eq!(live.release, release("release-2"));
    let end = setup.go_on();
    let names = known_names(&setup);
    assert!(names.len() > 1, "{end:?}");
    assert!(names.iter().all(|names| names == FILE), "{names:#?}");
}

/// Nobody pays for a question with names that may be wrong.
#[test]
fn a_release_that_cannot_be_read_uses_no_try() {
    let why = || "no disk".to_owned();
    for error in [
        ReleaseError::Failed { why: why() },
        ReleaseError::Damaged { why: why() },
    ] {
        let answers = vec![check_says(1, &types_into(&[NEW], &[])), code_says(1, CODE)];
        let setup = after_the_update(answers);
        setup.fakes.releases.faults.next((), error.clone());
        let end = setup.start();
        assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
        assert_eq!(setup.asked(), NOTHING);
        checked(setup.go_on());
        assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"]);
        assert_eq!(setup.fakes.releases.faults.left(), 0);

        // The wish is built by then, and its person waits. So there are no cards, and nobody asks about them.
        let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
        let setup = after_the_update(answers);
        // After the last run of the test, the owner's checks look at the release first.
        setup.after_run(4, move |setup| {
            setup.fakes.releases.faults.next((), error.clone());
            setup.fakes.releases.faults.next((), error);
        });
        let expected = Cards {
            shown: vec![],
            missing: vec![NoCard::NoAnswer],
        };
        assert_eq!(checked(setup.start()).cards, expected);
        assert_eq!(setup.fakes.releases.faults.left(), 0);
        assert_eq!(known_names(&setup).len(), 1, "only the one about the test");
    }
}
