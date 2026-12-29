//! What the owner sees of an update.

use crate::browser::{MANAGE, NASTY, Shown, header};
use crate::office::{OWNER, Office, buttons, record};
use crate::stage::{play, settle};
use control::manage::updates::{BEGIN, GO_ON, STOP, UPDATES};
use control::shell::site::Site;
use serde_json::json;
use std::collections::BTreeSet;
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::LabelRename;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::versions::LastFailure;
use yours_core::text::Text;
use yours_core::version::{
    Candidate, NotSeen, TestedVersion, Tries, Try, UpdateRecord, UpdateState, VersionRecord,
    VersionResult,
};
use yours_testkit::build::{built, label_rename, looks_for, update, version};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_updates::run::{Asks, How, NotDone, Now, OldVersionCan, Question, Stands};

const STATES: [UpdateState; 8] = [
    UpdateState::Planned,
    UpdateState::Copied,
    UpdateState::Migrated,
    UpdateState::VersionsTested,
    UpdateState::Ready,
    UpdateState::Switching,
    UpdateState::Done,
    UpdateState::Stopped,
];

/// The user typed this, and it must not become markup.
fn words() -> String {
    format!("Show me the next step {NASTY}")
}

async fn adds_wish(office: &Office, id: &str) {
    let wish = VersionRecord {
        words: Text::new(words()).unwrap(),
        ..built(id)
    };
    office.ours.stage.ledger.save_version(&wish).await.unwrap();
}

fn stands(result: Option<VersionResult>) -> Stands {
    Stands {
        version: version("steps"),
        result,
        tries: 2,
        failures: Default::default(),
        not_seen: Default::default(),
        asks: None,
    }
}

async fn with_results(results: Result<Vec<Stands>, NotDone>) -> Shown {
    let office = Office::during(UpdateState::Migrated, None).await;
    adds_wish(&office, "steps").await;
    *office.script.results.lock().unwrap() = Some(results);
    office.page().await
}

#[test]
fn each_state_has_its_own_words_and_only_the_buttons_that_can_work() {
    play(async {
        let mut texts = BTreeSet::new();
        for state in STATES {
            let page = Office::during(state, None).await.page().await;
            let text = page.text();
            assert!(text.contains("release-1") && text.contains("release-2"));
            let can_stop = !matches!(
                state,
                UpdateState::Switching | UpdateState::Done | UpdateState::Stopped
            );
            let expected: &[&str] = if can_stop { &[STOP] } else { &[] };
            assert_eq!(buttons(&page), expected, "{state:?}");
            assert!(texts.insert(text), "{state:?} says the same as another one");
        }
        let page = Office::new().await.page().await;
        assert_eq!(buttons(&page), [BEGIN]);
        assert!(texts.insert(page.text()));
        assert!(page.all("a", "href").contains(&UPDATES.to_owned()));
    });
}

/// Nobody has to press anything to follow an update, and nobody loses the ID that they are typing.
#[test]
fn it_loads_again_by_itself_only_while_an_update_is_going_on() {
    play(async {
        for state in STATES {
            let office = Office::during(state, None).await;
            assert_eq!(refresh(&office).await, "5", "{state:?}");
        }
        assert_eq!(refresh(&Office::new().await).await, "");
    });
}

/// The owner has an app and wishes too.
#[test]
fn it_leads_back_to_the_app_and_to_the_wishes() {
    play(async {
        let during = Office::during(UpdateState::Migrated, None).await;
        for office in [Office::new().await, during] {
            let page = office.page().await;
            assert!(page.text().contains("You are Ms Ionescu"));
            let links = page.all("a", "href");
            for link in ["/", "https://app.yours.test/"] {
                assert!(links.contains(&link.to_owned()), "{link}: {links:?}");
            }
        }
    });
}

async fn refresh(office: &Office) -> String {
    let mut owner = office.person(OWNER).await;
    owner.open(MANAGE, UPDATES).await;
    let answer = office.pages.answer(owner.get(MANAGE, UPDATES)).await;
    assert_eq!(answer.status(), 200);
    header(&answer, "refresh")
}

/// An earlier update in the ledger is over, whatever the order of the rows is.
#[test]
fn only_the_update_that_is_going_on_counts() {
    play(async {
        for (open, over) in [("a", "b"), ("b", "a")] {
            let record_of = |id| record(id, UpdateState::Migrated);
            let office = Office::with(&[OWNER], None, Some(record_of(open))).await;
            office
                .saves(&UpdateRecord {
                    to: yours_testkit::build::release("release-0"),
                    cleared_up: true,
                    ..record(over, UpdateState::Done)
                })
                .await;
            let page = office.page().await;
            assert_eq!(buttons(&page), [STOP]);
            assert!(!page.text().contains("release-0"), "{}", page.text());
        }
    });
}

#[test]
fn each_version_shows_the_words_of_the_wish_and_its_result() {
    play(async {
        let results = [
            None,
            Some(VersionResult::Passed),
            Some(VersionResult::Failed),
            Some(VersionResult::NeedsPerson),
            Some(VersionResult::ParentFailed),
            Some(VersionResult::Unsure),
        ];
        let mut texts = BTreeSet::new();
        for result in results {
            let page = with_results(Ok(vec![stands(result)])).await;
            assert!(page.text().contains(&words()), "{}", page.text());
            assert!(texts.insert(page.text()), "{result:?} looks like another");
        }
        let three = Stands {
            tries: 3,
            ..stands(None)
        };
        let page = with_results(Ok(vec![three])).await;
        assert!(texts.insert(page.text()), "the number of tries is missing");
    });
}

/// The next try gets what the page showed. The owner gets only the place: a hostile page could write
/// something there that looks like ours, and it can be about a real person.
#[test]
fn a_check_that_failed_shows_the_step_and_nothing_of_the_page() {
    play(async {
        let failure = json!({
            "version": 1, "scene": 3, "step": 17,
            "operation": "expect_text", "reason": "expectation_failed",
            "observed": {
                "path": "/path-of-the-page", "status": 200,
                "text": "Press stop now", "truncated": false,
            },
        });
        let failure = LastFailure::CheckFailed(serde_json::from_value(failure).unwrap());
        let failed = Stands {
            failures: [(2, failure)].into(),
            ..stands(Some(VersionResult::Failed))
        };
        let text = with_results(Ok(vec![failed])).await.text();
        assert!(
            text.contains("scene 3") && text.contains("step 17"),
            "{text}"
        );
        assert!(!text.contains("Press stop now"), "{text}");
        assert!(!text.contains("path-of-the-page"), "{text}");
        for why in [
            LastFailure::NotUsable { why: words() },
            LastFailure::OtherTest { why: words() },
        ] {
            let failed = Stands {
                failures: [(2, why)].into(),
                ..stands(Some(VersionResult::Failed))
            };
            let page = with_results(Ok(vec![failed])).await;
            // Once as the wish, and once as the reason.
            assert_eq!(page.text().matches(&words()).count(), 2);
        }
    });
}

/// After three tries the first reason can be the one that helps.
#[test]
fn the_reason_of_every_try_is_there_with_its_number() {
    play(async {
        let why = |number: u8| {
            let why = format!("reason {number} {NASTY}");
            (number, LastFailure::OtherTest { why })
        };
        let failed = Stands {
            tries: 3,
            failures: [1, 2, 3].map(why).into(),
            ..stands(Some(VersionResult::Failed))
        };
        let text = with_results(Ok(vec![failed.clone()])).await.text();
        let mut rest = text.as_str();
        for number in 1..=3 {
            let (before, after) = rest.split_once(&format!("reason {number}")).unwrap();
            assert!(before.contains(&format!("Try {number}")), "{text}");
            rest = after;
        }
        // Try 2 has only begun, or nobody knows why it did not pass.
        let gap = Stands {
            failures: [1, 3].map(why).into(),
            ..failed
        };
        let text = with_results(Ok(vec![gap])).await.text();
        assert!(text.contains("reason 1") && text.contains("reason 3"));
        assert!(!text.contains("reason 2"), "{text}");
    });
}

/// "It works" says nothing about these, so the owner has to know them.
#[test]
fn it_names_the_pages_and_journeys_that_the_comparison_did_not_reach() {
    play(async {
        let all_seen = stands(Some(VersionResult::Passed));
        let without = with_results(Ok(vec![all_seen.clone()])).await.text();
        let pages = ["/messages", "/tests"].map(str::to_owned);
        let journey = JourneyId::new("teacher-plans").unwrap();
        let both = NotSeen {
            pages: pages.clone().into(),
            journeys: [journey].into(),
            check_step: None,
        };
        let only_pages = NotSeen {
            journeys: Default::default(),
            ..both.clone()
        };
        for (not_seen, has_journey) in [(both, true), (only_pages, false)] {
            let one = Stands {
                not_seen,
                ..all_seen.clone()
            };
            let text = with_results(Ok(vec![one])).await.text();
            for page in &pages {
                assert!(text.contains(page.as_str()), "{text}");
                assert!(!without.contains(page.as_str()), "{without}");
            }
            assert_eq!(text.contains("teacher-plans"), has_journey, "{text}");
        }
    });
}

/// The last try of "steps", and the row of the version that it made: its check looked for "Colour" and "Size" before.
async fn with_new_labels(last: impl FnOnce(Candidate) -> Try, renames: &[LabelRename]) -> String {
    let office = Office::during(UpdateState::Migrated, None).await;
    adds_wish(&office, "steps").await;
    let mut new = built("steps-2");
    let build = new.build.as_mut().unwrap();
    let check = looks_for(&looks_for(&build.check, "Colour"), "Size");
    build.check = check.for_release(renames).unwrap();
    let made = Candidate {
        version: new.id.clone(),
        build: build.hash.clone(),
        how: None,
        found: Default::default(),
        records_of: Default::default(),
        had_in_the_copy: Default::default(),
        owner: None,
        not_seen: Default::default(),
    };
    office.ours.stage.ledger.save_version(&new).await.unwrap();
    let tries = Tries {
        parent: None,
        number: 2,
        last: last(made),
    };
    let row = TestedVersion {
        tries: Some(tries),
        ..Default::default()
    };
    office
        .saves(&UpdateRecord {
            versions: [(version("steps"), row)].into(),
            ..record("first", UpdateState::Migrated)
        })
        .await;
    let its = vec![stands(Some(VersionResult::Passed))];
    *office.script.results.lock().unwrap() = Some(Ok(its));
    office.page().await.text()
}

/// The wish was tested by a check that nobody has written like this, so the owner reads what was put in. One sentence for
/// each label, and a text of the list never becomes markup.
#[test]
fn it_says_which_label_a_check_looked_for_in_place_of_another_one() {
    play(async {
        let both = [label_rename("Colour", "Shade"), label_rename("Size", NASTY)];
        let sentences = [
            "Its check looked for \"Shade\" in place of \"Colour\".".to_owned(),
            format!("Its check looked for \"{NASTY}\" in place of \"Size\"."),
        ];
        let text = with_new_labels(Try::Built, &both).await;
        for sentence in &sentences {
            assert_eq!(text.matches(sentence).count(), 1, "{sentence}: {text}");
        }
        let text = with_new_labels(Try::Built, &both[..1]).await;
        assert!(text.contains(&sentences[0]), "{text}");
        assert_eq!(text.matches("Its check looked for").count(), 1, "{text}");
        // Nothing was put in, or the last try has made no version.
        let without = with_new_labels(Try::Built, &[]).await;
        let not_made = with_new_labels(|_| Try::NotUsable, &both).await;
        for text in [without, not_made] {
            assert!(!text.contains("Its check looked for"), "{text}");
        }
    });
}

/// Whoever can't see everything can still stop it.
#[test]
fn the_page_and_stop_are_there_also_when_the_results_cannot_be_read() {
    play(async {
        let why = "the reason".to_owned();
        let page = with_results(Err(NotDone::Ledger(LedgerError::Failed { why }))).await;
        assert_eq!(buttons(&page), [STOP]);
        assert!(!page.text().contains("the reason"), "it is for the log");
        let empty = with_results(Ok(vec![])).await;
        assert_ne!(page.text(), empty.text(), "it looks as if there were none");
    });
}

#[test]
fn without_the_ledger_there_is_no_page_and_no_button() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        let mut owner = office.person(OWNER).await;
        owner.open(MANAGE, UPDATES).await;
        let faults = &office.ours.stage.ledger.faults;
        faults.next(LedgerCall::Read, LedgerFault::Fails);
        let page = owner.open(MANAGE, UPDATES).await;
        assert_eq!(page.status, 502);
        assert!(buttons(&page).is_empty());
    });
}

#[test]
fn it_says_why_it_waits_and_when_it_tries_again() {
    play(async {
        let why = format!("no room {NASTY}");
        let now = Some(Now::NotNow { why: why.clone() });
        let office = Office::during(UpdateState::Planned, now).await;
        let page = office.page().await;
        assert!(page.text().contains(&why), "{}", page.text());
        assert!(page.text().contains("in 5 seconds"), "{}", page.text());
        assert_eq!(buttons(&page), [STOP]);

        // The clock is ahead of the work, which looks at it once a second.
        let clock = &office.ours.stage.clock;
        clock.pass(3);
        assert!(office.page().await.text().contains("in 2 seconds"));
    });
}

#[test]
fn it_names_the_wishes_that_wait_for_the_owner() {
    play(async {
        let now = Some(Now::WaitsForOwner(vec![about_steps()]));
        let office = Office::during(UpdateState::Migrated, now).await;
        adds_wish(&office, "steps").await;
        let page = office.page().await;
        let mut found = buttons(&page);
        found.sort();
        assert_eq!(found, [GO_ON, STOP]);
        assert!(page.text().contains(&words()), "{}", page.text());
    });
}

const STILL_CHECKING: &str = "We are still checking whether the old version can stay.";
const KEEPS_OLD: &str = "keep the old version";
const GETS_MAIN: &str = "get the normal app";

/// The page about "steps", whose new page looks different, and what we know about its old version.
async fn asks_about_steps(now: Option<Now>, old_version: OldVersionCan) -> Shown {
    let office = Office::during(UpdateState::Migrated, now).await;
    adds_wish(&office, "steps").await;
    let asks = Asks {
        question: about_steps(),
        old_version,
    };
    let its = Stands {
        asks: Some(asks),
        ..stands(Some(VersionResult::NeedsPerson))
    };
    *office.script.results.lock().unwrap() = Some(Ok(vec![its]));
    office.page().await
}

fn about_steps() -> Question {
    Question {
        version: version("steps"),
        new: version("steps-2"),
        build: built("steps").build.unwrap().hash,
    }
}

/// The owner is asked first, and never reads a guess about the old version. "Go on without an answer" comes when
/// everything is known.
#[test]
fn it_asks_while_the_old_version_is_still_checked() {
    play(async {
        // A piece is running, or it failed for now and comes again.
        let why = "no room".to_owned();
        for now in [None, Some(Now::NotNow { why })] {
            let page = asks_about_steps(now, OldVersionCan::StillChecking).await;
            let text = page.text();
            assert!(text.contains("It waits for you"), "{text}");
            assert!(text.contains(STILL_CHECKING), "{text}");
            for guess in [KEEPS_OLD, GETS_MAIN] {
                assert!(!text.contains(guess), "{text}");
            }
            assert_eq!(buttons(&page), [STOP]);
            // Once as the question, and once in the list.
            assert_eq!(text.matches(&words()).count(), 2, "{text}");
        }
    });
}

#[test]
fn it_says_what_happens_without_an_answer_when_that_is_known() {
    play(async {
        for (old_version, says, not) in [
            (OldVersionCan::Stay, KEEPS_OLD, GETS_MAIN),
            (OldVersionCan::NotStay, GETS_MAIN, KEEPS_OLD),
        ] {
            let now = Now::WaitsForOwner(vec![about_steps()]);
            let page = asks_about_steps(Some(now), old_version).await;
            let text = page.text();
            assert!(text.contains(says), "{text}");
            assert!(!text.contains(not), "{text}");
            assert!(!text.contains(STILL_CHECKING), "{text}");
            let mut found = buttons(&page);
            found.sort();
            assert_eq!(found, [GO_ON, STOP]);
        }
    });
}

/// An update that is over and cleared up, as the ledger keeps it.
fn ended(id: &str, state: UpdateState, why_stopped: Option<String>) -> UpdateRecord {
    UpdateRecord {
        why_stopped,
        cleared_up: true,
        ..record(id, state)
    }
}

/// The row of the update stays in the ledger, and it is over. A program that has just started again hears
/// only "no update" from the run, and says the same.
#[test]
fn the_end_of_an_update_is_there_until_the_next_one_begins() {
    play(async {
        let mut texts = BTreeSet::new();
        let stopped = How::Stopped { why: words() };
        for how in [How::Switched, stopped.clone()] {
            let over = match &how {
                How::Switched => ended("first", UpdateState::Done, None),
                How::Stopped { why } => ended("first", UpdateState::Stopped, Some(why.clone())),
            };
            let now = Now::Over {
                update: update("first"),
                how: how.clone(),
            };
            let office = Office::with(&[OWNER], Some(now), Some(over.clone())).await;
            let page = office.page().await;
            assert_eq!(buttons(&page), [BEGIN]);
            assert!(page.text().contains("release-2"), "{}", page.text());
            assert_eq!(page.text().contains(&words()), how == stopped);

            let again = Office::with(&[OWNER], Some(Now::NoUpdate), Some(over)).await;
            assert_eq!(again.page().await.text(), page.text(), "after a restart");
            assert!(texts.insert(page.text()));
        }
        let page = Office::new().await.page().await;
        assert!(texts.insert(page.text()), "there was no update");
    });
}

#[test]
fn a_stop_without_a_reason_promises_none() {
    play(async {
        let over = ended("first", UpdateState::Stopped, None);
        let office = Office::with(&[OWNER], Some(Now::NoUpdate), Some(over)).await;
        let text = office.page().await.text();
        assert!(text.contains("was stopped"), "{text}");
        assert!(!text.contains("The reason"), "{text}");
    });
}

#[test]
fn only_the_end_of_the_latest_update_is_there() {
    play(async {
        let first = ended("first", UpdateState::Stopped, Some(words()));
        let office = Office::with(&[OWNER], Some(Now::NoUpdate), Some(first)).await;
        office
            .saves(&ended("second", UpdateState::Done, None))
            .await;
        let text = office.page().await.text();
        assert!(text.contains("The new release is live."), "{text}");
        assert!(!text.contains(&words()), "{text}");
    });
}

#[test]
fn other_addresses_below_it_are_not_there() {
    play(async {
        let office = Office::new().await;
        let mut owner = office.person(OWNER).await;
        for path in ["/updates/", "/updates/first", "/updatesx", "/updates/begin"] {
            assert_eq!(owner.open(MANAGE, path).await.status, 404, "{path}");
        }
        settle().await;
    });
}
