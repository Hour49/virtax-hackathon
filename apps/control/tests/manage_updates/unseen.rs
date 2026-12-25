//! A yes to something that nobody could see is another yes (spec 03, "Two pages side by side").

use crate::browser::{MANAGE, Shown, selector};
use crate::look::{asks, build, keeps, kept, looks, pages, path};
use crate::office::{OWNER, Office, buttons, presses, record};
use crate::proves;
use crate::stage::play;
use control::manage::updates::{
    FINE, FINE_UNSEEN, NOT_FINE, SAID_YES_UNSEEN, UPDATES, VERSION, YES_UNSEEN,
};
use yours_core::ports::kept_pages::{Differs, KeptPagesError};
use yours_core::version::{
    Candidate, How, NotSeen, OwnerAnswer, Part, TestedVersion, Tries, Try, UpdateState, Verdict,
    VersionResult,
};
use yours_testkit::build::{person, version};
use yours_testkit::kept_pages::KeptCall;
use yours_updates::run::Stands;

const LEFT_OUT: &str = "journey check, step 7, on /tests";

fn with_left_out(names: &[&str]) -> Differs {
    Differs {
        left_out: vec![LEFT_OUT.to_owned()],
        ..pages(names)
    }
}

/// The text of each button that sends an answer, with its address.
fn answers(page: &Shown) -> Vec<(String, String)> {
    let texts = [FINE, FINE_UNSEEN, NOT_FINE].map(|action| {
        let button = selector(&format!("form[action=\"{action}\"] button"));
        let found = page.parsed();
        let found = found.select(&button);
        let texts = found.map(|button| button.text().collect::<String>());
        texts
            .map(|text| (action.to_owned(), text))
            .collect::<Vec<_>>()
    });
    texts.concat()
}

/// A yes counts for everything that differs. So whoever has not seen it all has to say that they know it.
#[test]
fn if_something_could_not_be_shown_there_is_only_the_other_yes() {
    play(async {
        for (differs, is_unseen) in [
            (pages(&["one"]), false),
            (with_left_out(&["one"]), true),
            (with_left_out(&[]), true),
            (Differs::default(), true),
        ] {
            let yes = if is_unseen {
                (FINE_UNSEEN, YES_UNSEEN)
            } else {
                (FINE, "It is fine")
            };
            for (button, text, heard) in [
                (
                    yes.0,
                    yes.1,
                    if is_unseen {
                        "true, also unseen"
                    } else {
                        "true"
                    },
                ),
                (NOT_FINE, "Not like this", "false"),
            ] {
                let office = asks(&["steps"]).await;
                keeps(&office, &kept("steps", 1, differs.clone())).await;
                let mut owner = office.person(OWNER).await;
                let page = owner.open(MANAGE, &path("steps")).await;
                let expected = [yes, (NOT_FINE, "Not like this")]
                    .map(|(action, text)| (action.to_owned(), text.to_owned()));
                assert_eq!(answers(&page), expected);
                assert!(page.text().contains(text));
                let fields = [(VERSION, "steps")];
                let page = presses(&mut owner, button, &page.form_id(button), &fields).await;
                assert_eq!((page.status, page.path.as_str()), (200, UPDATES));
                let (is_fine, unseen) = heard.split_once(',').unwrap_or((heard, ""));
                let unseen = if unseen.is_empty() {
                    ""
                } else {
                    ", also unseen"
                };
                let build = build("steps", 1);
                let heard = format!("{OWNER} says {is_fine} to steps, {build:?}{unseen}");
                assert_eq!(office.said(), [heard]);
            }
        }
    });
}

/// Otherwise somebody could say "it is fine" to a page that told them that something is missing.
#[test]
fn the_form_of_one_yes_does_not_work_for_the_other_one() {
    play(async {
        for (differs, own, other) in [
            (pages(&["one"]), FINE, FINE_UNSEEN),
            (with_left_out(&["one"]), FINE_UNSEEN, FINE),
        ] {
            let office = asks(&["steps"]).await;
            keeps(&office, &kept("steps", 1, differs)).await;
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, &path("steps")).await.form_id(own);
            let page = presses(&mut owner, other, &form, &[(VERSION, "steps")]).await;
            assert_eq!(page.status, 403, "{other}");
            assert!(office.said().is_empty(), "{other}");
        }
    });
}

/// The answer is about what was on the page then. What can be read a moment later changes nothing.
#[test]
fn the_yes_says_what_was_shown_and_not_what_is_there_now() {
    play(async {
        for (then, now, button, unseen) in [
            (pages(&["one"]), Differs::default(), FINE, ""),
            (
                Differs::default(),
                pages(&["one"]),
                FINE_UNSEEN,
                ", also unseen",
            ),
        ] {
            let office = asks(&["steps"]).await;
            keeps(&office, &kept("steps", 1, then)).await;
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, &path("steps")).await.form_id(button);
            keeps(&office, &kept("steps", 1, now)).await;
            let page = presses(&mut owner, button, &form, &[(VERSION, "steps")]).await;
            assert_eq!(page.status, 200, "{button}");
            let build = build("steps", 1);
            let heard = format!("{OWNER} says true to steps, {build:?}{unseen}");
            assert_eq!(office.said(), [heard]);
        }
    });
}

#[test]
fn pages_that_cannot_be_read_are_unseen_too() {
    play(async {
        let office = asks(&["steps"]).await;
        let why = "the reason".to_owned();
        let error = KeptPagesError::Damaged { why };
        office.kept.faults.next(KeptCall::Read, error);
        let mut found = buttons(&looks(&office, "steps").await);
        found.sort();
        assert_eq!(found, [FINE_UNSEEN, NOT_FINE]);
    });
}

/// If the question is only about the check, no page differs, so nothing is unseen.
#[test]
fn a_question_about_the_check_has_the_other_yes_only_if_a_page_is_missing() {
    play(async {
        let differs = Verdict::LooksDifferent;
        for (comparison, left_out, yes) in [
            (Verdict::Passed, None, (FINE, "Take it along")),
            (differs, Some(&[][..]), (FINE, "Take it along")),
            (differs, Some(&[LEFT_OUT][..]), (FINE_UNSEEN, YES_UNSEEN)),
            (differs, None, (FINE_UNSEEN, YES_UNSEEN)),
        ] {
            let office = proves::asks(differs, comparison).await;
            if let Some(left_out) = left_out {
                proves::keeps_a_page(&office, left_out).await;
            }
            let page = proves::looks(&office).await;
            let expected = [yes, (NOT_FINE, "Leave it behind")]
                .map(|(action, text)| (action.to_owned(), text.to_owned()));
            assert_eq!(answers(&page), expected, "{comparison:?}, {left_out:?}");
        }
    });
}

/// A note that nobody ever sees would help little.
#[test]
fn the_list_says_that_a_yes_was_also_to_something_unseen() {
    play(async {
        for (own_check, also_unseen) in [
            (Verdict::Passed, true),
            (Verdict::Passed, false),
            (Verdict::LooksDifferent, true),
            (Verdict::LooksDifferent, false),
        ] {
            let office = Office::during(UpdateState::Migrated, None).await;
            let new = Candidate {
                version: version("steps-new"),
                build: build("steps", 1),
                how: Some(How::Rebuilt),
                found: [
                    (Part::OwnCheck, own_check),
                    (Part::OwnerChecks, Verdict::Passed),
                    (Part::Comparison, Verdict::LooksDifferent),
                ]
                .into(),
                records_of: [].into(),
                had_in_the_copy: [].into(),
                owner: Some(OwnerAnswer {
                    by: person(OWNER),
                    is_fine: true,
                    also_unseen,
                }),
                not_seen: NotSeen::default(),
            };
            let tested = TestedVersion {
                tries: Some(Tries {
                    parent: None,
                    number: 1,
                    last: Try::Built(new),
                }),
                ..TestedVersion::default()
            };
            let mut row = record("first", UpdateState::Migrated);
            row.versions.insert(version("steps"), tested);
            office.saves(&row).await;
            *office.script.results.lock().unwrap() = Some(Ok(vec![Stands {
                version: version("steps"),
                result: Some(VersionResult::Passed),
                tries: 1,
                failures: Default::default(),
                not_seen: NotSeen::default(),
                asks: None,
            }]));
            let text = office.page().await.text();
            assert_eq!(text.contains(SAID_YES_UNSEEN), also_unseen, "{text}");
        }
    });
}
