//! What whoever built the owner's page about updates found on the way. The tests that came first are in
//! `manage_updates/`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Shared with those tests, and not all of it is needed here.
#[allow(dead_code)]
#[path = "frame/browser.rs"]
mod browser;
#[allow(dead_code)]
#[path = "manage_updates/office.rs"]
mod office;
#[allow(dead_code, unused_imports)]
#[path = "router/stage.rs"]
mod stage;
#[allow(dead_code)]
#[path = "router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use browser::{MANAGE, NASTY, Shown};
use control::manage::updates::{GO_ON, STOP, UPDATES};
use office::{OWNER, Office, buttons, presses, record};
use stage::play;
use yours_core::ports::ledger::Ledger;
use yours_core::text::Text;
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, VersionResult};
use yours_testkit::build::{built, version};
use yours_updates::plan::Refused;
use yours_updates::run::{NotDone, Now, Question, Stands};

fn waits() -> Now {
    Now::WaitsForOwner(vec![Question {
        version: version("steps"),
        new: version("steps-2"),
        build: built("steps").build.unwrap().hash,
    }])
}

/// The page's own words for this refusal.
async fn refused(button: &str, refusal: Refused) -> Shown {
    let office = Office::during(UpdateState::Migrated, Some(waits())).await;
    *office.script.refuses.lock().unwrap() = Some(NotDone::Refused(refusal));
    let mut owner = office.person(OWNER).await;
    let form = owner.open(MANAGE, UPDATES).await.form_id(button);
    let page = presses(&mut owner, button, &form, &[]).await;
    assert_eq!(page.status, 409);
    page
}

/// The work looks at the ledger a moment later than the page.
#[test]
fn a_question_of_an_update_that_was_stopped_has_no_button() {
    play(async {
        let office = Office::during(UpdateState::Stopped, Some(waits())).await;
        let page = office.page().await;
        assert!(buttons(&page).is_empty(), "{}", page.html);
        assert!(!page.text().contains("waits for you"), "{}", page.text());
    });
}

#[test]
fn while_a_stopped_update_is_cleared_up_the_page_says_why_it_stopped() {
    play(async {
        let office = Office::during(UpdateState::Stopped, None).await;
        let why = format!("teacher-1 stopped it {NASTY}");
        let stopped = UpdateRecord {
            why_stopped: Some(why.clone()),
            ..record("first", UpdateState::Stopped)
        };
        office.saves(&stopped).await;
        let text = office.page().await.text();
        assert!(text.contains(&why), "{text}");
    });
}

/// "Too late" would be wrong for an update that somebody else has just stopped.
#[test]
fn a_stop_that_was_done_already_is_not_too_late() {
    play(async {
        let already = refused(STOP, Refused::WrongState(UpdateState::Stopped)).await;
        assert!(already.text().contains("stopped already"));
        let late = refused(STOP, Refused::WrongState(UpdateState::Done)).await;
        assert!(late.text().contains("too late"), "{}", late.text());
    });
}

#[test]
fn go_on_says_whether_it_is_too_early_or_too_late() {
    play(async {
        let early = refused(GO_ON, Refused::StillTesting(vec![version("steps")])).await;
        assert!(early.text().contains("still being tested"));
        let late = refused(GO_ON, Refused::WrongState(UpdateState::Ready)).await;
        assert!(late.text().contains("any more"), "{}", late.text());
    });
}

#[test]
fn each_version_has_its_own_words_and_so_far_only_while_tries_are_left() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        for (id, words) in [("dark", "Dark mode"), ("steps", "Only the next step")] {
            let row = VersionRecord {
                words: Text::new(words).unwrap(),
                ..built(id)
            };
            office.ours.stage.ledger.save_version(&row).await.unwrap();
        }
        let failed = |id, tries| Stands {
            version: version(id),
            result: Some(VersionResult::Failed),
            tries,
            failures: Default::default(),
            not_seen: Default::default(),
            asks: None,
        };
        let results = vec![failed("steps", 2), failed("dark", 3)];
        *office.script.results.lock().unwrap() = Some(Ok(results));
        let text = office.page().await.text();
        let (steps, dark) = text.split_once("Try 2 of 3.").unwrap();
        assert!(steps.contains("Only the next step") && steps.contains("so far"));
        assert!(dark.contains("Dark mode") && !dark.contains("so far"));
    });
}
