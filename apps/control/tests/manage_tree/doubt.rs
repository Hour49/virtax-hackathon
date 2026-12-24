//! The check of a wish proves nothing on the new release, so a person decides (spec 05, "Does the check still prove
//! something?"). The tree says no more than that.

use crate::browser::Shown;
use crate::room::{MapRoom, says, stands, wish_says};
use crate::stage::play;
use crate::wood::{Came, branches, by_itself, by_the_ai};
use yours_core::ports::ledger::Ledger;
use yours_core::version::{UpdateState, VersionResult as R};

use yours_testkit::build::{built, version};

const CHECK: (&str, &str) = ("own_check", "looks_different");
const PAGE: (&str, &str) = ("comparison", "looks_different");

/// Wish `a` stands like this in an update that is going on.
async fn page(result: R, came: Came) -> Shown {
    let room = MapRoom::new().await;
    room.adds(&built("a")).await;
    let all = vec![stands("a", Some(result), came.tries)];
    room.updates(UpdateState::Migrated, all).await;
    let mut update = room.ledger.updates().await.unwrap().remove(0);
    update.versions = [(version("a"), came.row("a", "a-2"))].into();
    room.ledger.save_update(&update).await.unwrap();
    room.tree().await
}

fn way(page: &Shown) -> String {
    let past = branches(page)[&1].past();
    past.strip_prefix("release-1 made, release-2 ")
        .unwrap()
        .to_owned()
}

#[test]
fn a_question_about_the_check_does_not_say_that_the_wish_works() {
    play(async {
        for (but, words) in [
            (vec![CHECK], "its check does not show whether it works."),
            (
                vec![CHECK, PAGE],
                "its check does not show whether it works, and a page looks different.",
            ),
            (vec![PAGE], "works, but a page looks different."),
        ] {
            let page = page(R::NeedsPerson, Came { but, ..by_itself() }).await;
            assert_eq!(way(&page), "differs");
            let text = wish_says(&page, 1);
            assert!(text.contains(&format!("release-2: {words}")), "{text}");
        }
    });
}

/// The question said that it is not built again after a no. After any other failure, the next try comes.
#[test]
fn after_a_no_to_the_check_no_other_try_is_announced() {
    const SAID_NO: &str = "release-2: stays behind, because the owner said no.";
    const AGAIN: &str = "release-2: the last try did not work, so it is being built again.";
    play(async {
        for (but, tries, shown, words) in [
            (CHECK, 1, "failed", SAID_NO),
            (CHECK, 3, "failed", SAID_NO),
            (PAGE, 1, "tested", AGAIN),
            (PAGE, 3, "failed", "release-2: does not work."),
        ] {
            let came = Came {
                but: vec![but],
                owner: Some(false),
                ..by_the_ai(tries)
            };
            let page = page(R::Failed, came).await;
            assert_eq!(way(&page), shown);
            let text = wish_says(&page, 1);
            assert!(text.contains(words), "{words}: {text}");
        }
    });
}

/// Nobody has shown that it works, so it is not counted among those that do.
#[test]
fn after_a_yes_to_the_check_the_tree_does_not_say_that_the_wish_works() {
    play(async {
        for (came, shown, words) in [
            (by_itself(), "self", "the owner said yes."),
            (
                by_the_ai(2),
                "ai 2",
                "rebuilt by the AI, 2nd try, and the owner said yes.",
            ),
        ] {
            let came = Came {
                but: vec![CHECK],
                owner: Some(true),
                ..came
            };
            let page = page(R::Passed, came).await;
            assert_eq!(way(&page), shown);
            let text = wish_says(&page, 1);
            assert!(text.contains(&format!("release-2: {words}")), "{text}");
            let lead = says(&page, ".lead").unwrap();
            assert!(lead.contains("0 of 1 work already"), "{lead}");
        }
    });
}
