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
use serde_json::json;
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

/// What `/updates` says about `steps` after this try, when its tests and the owner said this.
async fn after_a_try(
    number: u8,
    result: VersionResult,
    found: serde_json::Value,
    owner: Option<bool>,
) -> String {
    let new = json!({
        "version": "steps-2",
        "build": built("steps").build.unwrap().hash,
        "found": found,
        "records_of": {},
        "owner": owner.map(|is_fine| json!({ "by": OWNER, "is_fine": is_fine })),
    });
    with_the_last_try(number, result, json!({ "built": new })).await
}

/// `last` as it stands in the ledger.
async fn with_the_last_try(number: u8, result: VersionResult, last: serde_json::Value) -> String {
    let office = Office::during(UpdateState::Migrated, None).await;
    let tries = json!({ "parent": null, "number": number, "last": last });
    let tested = json!({ "tries": tries, "old_version": null });
    let mut row = record("first", UpdateState::Migrated);
    let tested = serde_json::from_value(tested).unwrap();
    row.versions.insert(version("steps"), tested);
    office.saves(&row).await;
    *office.script.results.lock().unwrap() = Some(Ok(vec![Stands {
        version: version("steps"),
        result: Some(result),
        tries: number,
        failures: Default::default(),
        not_seen: Default::default(),
        asks: None,
    }]));
    office.page().await.text()
}

fn nothing_proved() -> serde_json::Value {
    json!({ "own_check": "looks_different", "comparison": "passed" })
}

fn and_fails() -> serde_json::Value {
    json!({ "own_check": "looks_different", "owner_checks": "failed" })
}

fn page_differs() -> serde_json::Value {
    json!({ "own_check": "passed", "comparison": "looks_different" })
}

/// The question said that it is not built again then, and nothing shows that it does not work. After any other
/// failure, the next try comes as long as one is left.
#[test]
fn after_a_no_to_a_check_that_proves_nothing_no_other_try_is_announced() {
    const SAID_NO: &str = "It stays behind, because the owner said no.";
    const SO_FAR: &str = "It does not work with the new release so far. Try 1 of 3.";
    const OVER: &str = "It does not work with the new release. Try 3 of 3.";
    play(async {
        for (found, owner, number, words) in [
            (nothing_proved(), Some(false), 1, SAID_NO),
            (nothing_proved(), Some(false), 3, SAID_NO),
            // Somebody joined after the no.
            (and_fails(), Some(false), 1, SAID_NO),
            (and_fails(), None, 1, SO_FAR),
            (and_fails(), None, 3, OVER),
            (page_differs(), Some(false), 1, SO_FAR),
            (page_differs(), Some(false), 3, OVER),
        ] {
            let text = after_a_try(number, VersionResult::Failed, found, owner).await;
            for other in [SAID_NO, SO_FAR, OVER] {
                assert_eq!(text.contains(other), other == words, "{other}: {text}");
            }
            assert_eq!(text.contains(" of 3."), words != SAID_NO, "{text}");
        }
    });
}

/// Until the third try has a result of its own, the one before counts, and that one failed. The third can still pass.
#[test]
fn a_third_try_that_is_on_its_way_is_not_a_wish_that_does_not_work() {
    const SO_FAR: &str = "It does not work with the new release so far. Try 3 of 3.";
    const OVER: &str = "It does not work with the new release. Try 3 of 3.";
    play(async {
        for (last, words) in [("running", SO_FAR), ("not_usable", OVER)] {
            let text = with_the_last_try(3, VersionResult::Failed, json!(last)).await;
            assert!(text.contains(words), "{last}: {text}");
        }
        for (found, words) in [
            (json!({}), SO_FAR),
            (
                json!({ "own_check": "passed", "comparison": "unsure" }),
                SO_FAR,
            ),
            (json!({ "own_check": "failed" }), OVER),
        ] {
            let text = after_a_try(3, VersionResult::Failed, found, None).await;
            assert!(text.contains(words), "{words}: {text}");
        }
    });
}

/// It can also wait for a person, or stay behind because of a no. Then nothing shows that it does not work.
#[test]
fn a_wish_whose_parent_gives_it_nothing_does_not_say_that_the_parent_does_not_work() {
    play(async {
        let text = with_the_last_try(1, VersionResult::ParentFailed, json!("running")).await;
        let words = "The version that it is built on does not come along.";
        assert!(text.contains(words), "{text}");
        assert!(!text.contains("does not work"), "{text}");
    });
}

/// Nobody has shown that it works.
#[test]
fn after_a_yes_to_a_check_that_proves_nothing_it_comes_along_and_no_more_is_said() {
    play(async {
        for (found, is_shown) in [(nothing_proved(), false), (page_differs(), true)] {
            let text = after_a_try(1, VersionResult::Passed, found, Some(true)).await;
            assert_eq!(text.contains("It works with the new release."), is_shown);
            let yes = "It comes along, because the owner said yes.";
            assert_eq!(text.contains(yes), !is_shown, "{text}");
        }
    });
}
