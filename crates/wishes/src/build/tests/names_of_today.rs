//! The names that the AI is told have to be those of the release that the wish is built on.

use super::code::code_says;
use super::runs::{Fails, Run, Setup, check_says, honest};
use crate::build::End;
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::{Action, FailureReason, Step};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::Hash;
use yours_core::ports::updates::NewRelease;
use yours_core::ports::versions::CheckError;
use yours_testkit::build::{file, label_rename, release};

/// `contracts/check/app-names.json` has the first one, and release 2 calls that field the second (`releases/release-2`).
const OLD: &str = "Deadline";
const NEW: &str = "Due date and time";

/// The form as release 2 has it.
fn app() -> Vec<SourceFile> {
    vec![file(
        "pages/new-assignment.php",
        "New assignment\nTitle\nDue date and time\n",
    )]
}

/// Right code for the wish. The form stays as it is.
const CODE: &str = "CHANGE 1
FILE pages/new-assignment.php
SEARCH
New assignment
REPLACE
New assignment
Two on one day
END
DONE";

/// The test sets a task, as three of nine checks of our first ten wishes do.
fn check(label: &str) -> String {
    let check = r#"{"says":"The test sets a second task for the same day.","check":{"version":1,
"names":{"links":[],"headings":["Two on one day"],"labels":[NAMES],"records":[]},"scenes":[
{"as":"teacher-1","steps":[{"open":"/new-assignment"},
{"submit":{"form":{"heading":"New assignment"},"fields":[{"label":"Title","value":"Draw a map"},
{"label":"LABEL","value":"2027-01-20T16:00"}]}},
{"expect_text":{"target":{"page":true},"contains":"Two on one day"}}]}]}}"#;
    let own = if label == OLD {
        String::new()
    } else {
        format!("{label:?}")
    };
    check.replace("NAMES", &own).replace("LABEL", label)
}

/// Like the real runner: a form without one of the fields isn't sent, and says `not_found`.
fn by_its_fields(number: usize, run: &Run) -> Result<Fails, CheckError> {
    let is_there = |text: &str| run.files.values().any(|file| file.contains(text));
    let mut fails = honest(number, run)?;
    for (scene, one) in (1..).zip(run.check.scenes.as_slice()) {
        for (number, step) in (1..).zip(one.steps.as_slice()) {
            if let Step::Do(Action::Submit(submit)) = step {
                let mut fields = submit.fields.as_slice().iter();
                if !fields.all(|field| is_there(field.label.as_str())) {
                    fails.push((scene, number, FailureReason::NotFound));
                }
            }
        }
    }
    Ok(fails)
}

/// 1. An update is through, and the live release has another word for a field of the app.
/// 2. Somebody makes a new wish. The question has the old word under KNOWN NAMES, "that the app keeps in every release",
///    and asks to use these names where the test can.
/// 3. The form doesn't have that field, so the check fails without the wish, as if the wish were missing. It is locked.
/// 4. Right code can't pass it, and its writer never hears of the word. After three paid tries the person reads
///    "We tried three times and it didn't work."
#[test]
fn a_new_wish_can_be_built_on_a_release_that_has_renamed_a_label() {
    let answers = vec![
        // The AI does what the question says.
        check_says(1, &check(OLD)).about(&format!("{OLD:?}")),
        check_says(1, &check(NEW)),
        code_says(1, CODE),
        code_says(2, CODE),
        code_says(3, CODE),
    ];
    let setup = Setup::new(app(), answers, by_its_fields);
    let image = format!("app@sha256:{}", Hash::of(b"release-1"));
    setup.fakes.releases.add(NewRelease {
        id: release("release-1"),
        previous: Some(release("release-0")),
        app: AppSource::Image {
            reference: ImageRef::new(image).unwrap(),
        },
        migrations: vec![],
        owner_checks: vec![],
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![label_rename(OLD, NEW)],
        endless_pages: [].into(),
    });
    let end = setup.start();
    assert!(
        matches!(end, Ok(End::Checked(_))),
        "{end:?} after {:?}",
        setup.asked()
    );
}
