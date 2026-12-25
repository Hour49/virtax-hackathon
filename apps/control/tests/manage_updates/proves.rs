//! The question about a wish whose check does not fail without the wish as it should (spec 03, "Two pages side by side").

use crate::browser::{MANAGE, Shown};
use crate::office::{OWNER, Office, buttons, record};
use crate::stage::play;
use control::manage::updates::{FINE, IN_PIECES, LOOK, NO_PAGE, NOT_FINE, NOT_SHOWN, VERSION};
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::kept_pages::{Differs, KeptPage, KeptPages, PagePair, SideBySide};
use yours_core::ports::ledger::Ledger;
use yours_core::version::{
    Candidate, How, NotSeen, Part, TestedVersion, Tries, Try, UpdateState, Verdict, VersionResult,
};
use yours_testkit::build::{built, update, version};
use yours_updates::run::{Asks, Now, OldVersionCan, Question, Stands};

const PROVES_NOTHING: &str = "Without this wish, its check does not fail in the way that it should. Perhaps the new \
                              app does this by itself now, or the check does not see the difference.";
const NOT_AGAIN: &str =
    "If you leave it behind, we don't build it again: its check would say the same.";

fn build() -> BuildHash {
    BuildHash(Hash::of(b"the new build"))
}

/// The wish `steps` waits for the owner, and its tests said this.
pub async fn asks(own_check: Verdict, comparison: Verdict) -> Office {
    asks_and(own_check, comparison, NotSeen::default()).await
}

async fn asks_and(own_check: Verdict, comparison: Verdict, not_seen: NotSeen) -> Office {
    let question = Question {
        version: version("steps"),
        new: version("steps-new"),
        build: build(),
    };
    let now = Some(Now::WaitsForOwner(vec![question.clone()]));
    let office = Office::during(UpdateState::Migrated, now).await;
    let new = Candidate {
        version: version("steps-new"),
        build: build(),
        how: Some(How::CarriedOver),
        found: [
            (Part::OwnCheck, own_check),
            (Part::OwnerChecks, Verdict::Passed),
            (Part::Comparison, comparison),
        ]
        .into(),
        records_of: [].into(),
        had_in_the_copy: [].into(),
        owner: None,
        not_seen: not_seen.clone(),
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
    let wish = built("steps");
    office.ours.stage.ledger.save_version(&wish).await.unwrap();
    *office.script.results.lock().unwrap() = Some(Ok(vec![Stands {
        version: version("steps"),
        result: Some(VersionResult::NeedsPerson),
        tries: 1,
        failures: [].into(),
        not_seen,
        // Everything else is done, and nothing is known about the old version.
        asks: Some(Asks {
            question,
            old_version: OldVersionCan::NotStay,
        }),
    }]));
    office
}

pub async fn looks(office: &Office) -> Shown {
    let path = format!("{LOOK}?{VERSION}=steps");
    let page = office.person(OWNER).await.open(MANAGE, &path).await;
    assert_eq!(page.status, 200, "{}", page.html);
    page
}

pub async fn keeps_a_page(office: &Office, left_out: &[&str]) {
    let page = |text: &str| KeptPage {
        address: yours_core::formats::Route::new("/messages").unwrap(),
        html: format!("<p>{text}</p>"),
        styles: [].into(),
    };
    let pages = SideBySide {
        update: update("first"),
        version: version("steps"),
        build: build(),
        differs: Differs {
            pairs: vec![PagePair {
                place: "journey check, step 1, on /messages".to_owned(),
                old: page("before"),
                new: page("after"),
                in_pieces: false,
            }],
            left_out: left_out.iter().map(|place| (*place).to_owned()).collect(),
            in_pieces: false,
        },
    };
    office.kept.keep(&pages).await.unwrap();
}

/// No page differs, so nothing may say that one does, and nothing is missing.
#[test]
fn the_owner_reads_that_the_check_proves_nothing() {
    play(async {
        let office = asks(Verdict::LooksDifferent, Verdict::Passed).await;
        let list = office.page().await.text();
        assert!(list.contains(PROVES_NOTHING), "{list}");
        let stands = "Its check does not show whether it works with the new release.";
        assert!(list.contains(stands), "{list}");
        let page = looks(&office).await;
        let text = page.text();
        for sentence in [PROVES_NOTHING, NO_PAGE, NOT_AGAIN] {
            assert!(text.contains(sentence), "{sentence}: {text}");
        }
        assert!(!text.contains(NOT_SHOWN), "{text}");
        for wrong in [
            "looks different:",
            "a page looks",
            "it looks different there",
        ] {
            assert!(!list.contains(wrong) && !text.contains(wrong), "{wrong}");
        }
        assert_eq!(page.all("iframe", "src").len(), 0);
    });
}

#[test]
fn the_answers_say_what_happens_to_the_wish() {
    play(async {
        let office = asks(Verdict::LooksDifferent, Verdict::Passed).await;
        let page = looks(&office).await;
        let mut found = buttons(&page);
        found.sort();
        assert_eq!(found, [FINE, NOT_FINE]);
        let text = page.text();
        assert!(text.contains("Take it along"), "{text}");
        assert!(text.contains("Leave it behind"), "{text}");
        assert!(!text.contains("Not like this"), "{text}");
    });
}

/// One answer for both, so both have to be there.
#[test]
fn a_page_that_looks_different_too_is_shown_beside_it() {
    play(async {
        let office = asks(Verdict::LooksDifferent, Verdict::LooksDifferent).await;
        keeps_a_page(&office, &[]).await;
        let page = looks(&office).await;
        let text = page.text();
        assert!(text.contains(PROVES_NOTHING), "{text}");
        assert!(text.contains(NOT_AGAIN), "{text}");
        assert!(!text.contains(NO_PAGE), "{text}");
        assert_eq!(page.all("iframe", "src").len(), 2);
    });
}

/// Nobody finds out whether such a page looks different too, and without the pages nobody knows which of the two it was.
#[test]
fn a_list_that_is_read_in_pieces_is_said_beside_it() {
    play(async {
        let looks_different = format!("{PROVES_NOTHING} And a page of it looks different now.");
        let either = format!(
            "{PROVES_NOTHING} And a page of it looks different now, or it reads a list in smaller pieces."
        );
        let office = asks(Verdict::LooksDifferent, Verdict::LooksDifferent).await;
        let text = looks(&office).await.text();
        assert!(text.contains(NOT_SHOWN) && text.contains(&either), "{text}");
        keeps_a_page(&office, &[]).await;
        let text = looks(&office).await.text();
        assert!(text.contains(&looks_different), "{text}");
        assert!(!text.contains("smaller pieces"), "{text}");
        let kept = office.kept.kept(&update("first"), &version("steps")).await;
        let mut kept = kept.unwrap().unwrap();
        kept.differs.pairs[0].in_pieces = true;
        kept.differs.in_pieces = true;
        office.kept.keep(&kept).await.unwrap();
        let text = looks(&office).await.text();
        assert!(text.contains(&either), "{text}");
        assert_eq!(text.matches(IN_PIECES).count(), 1, "{text}");
        // The comparison has found nothing, so there is nothing to read about a list.
        let office = asks(Verdict::LooksDifferent, Verdict::Passed).await;
        let text = looks(&office).await.text();
        assert!(!text.contains("smaller pieces"), "{text}");
    });
}

/// The question that was there before stays as it was.
#[test]
fn a_page_that_looks_different_says_nothing_about_the_check() {
    play(async {
        let office = asks(Verdict::Passed, Verdict::LooksDifferent).await;
        keeps_a_page(&office, &[]).await;
        let list = office.page().await.text();
        let page = looks(&office).await;
        let text = page.text();
        assert!(!list.contains(PROVES_NOTHING) && !text.contains(PROVES_NOTHING));
        assert!(text.contains("Not like this"), "{text}");
        assert_eq!(page.all("iframe", "src").len(), 2);
    });
}

/// One yes counts for all of it, so the step that no world could do is there too, before the buttons.
#[test]
fn what_nobody_saw_with_live_data_is_on_the_page_of_the_question() {
    play(async {
        let step = "journey check, step 2, on /assignments";
        for (own_check, comparison) in [
            (Verdict::Passed, Verdict::LooksDifferent),
            (Verdict::LooksDifferent, Verdict::Passed),
            (Verdict::LooksDifferent, Verdict::LooksDifferent),
        ] {
            let not_seen = NotSeen {
                check_step: Some(step.to_owned()),
                ..NotSeen::default()
            };
            let office = asks_and(own_check, comparison, not_seen).await;
            let page = looks(&office).await;
            let (before, _) = page.html.split_once(FINE).unwrap();
            assert!(before.contains(step), "{own_check:?}, {comparison:?}");

            let office = asks(own_check, comparison).await;
            assert!(!looks(&office).await.html.contains(step), "there is none");
        }
    });
}
