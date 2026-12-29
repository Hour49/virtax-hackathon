//! "Is it okay?" on the page of the person: while we ask, and after a "no" (spec 11).

use crate::stage::{BEN, play, settle};
use crate::town::{NOT_OKAY, SCRIPTS, STEPS, Town, UNCLEAR, UNUSABLE, is, typed};
use yours_core::ids::OperationId;
use yours_core::version::WishState;
use yours_wishes::build::End;

/// Of a wish that the AI has judged, while we work on it.
const CHECKED: &str = "We checked what your wish is for";

#[test]
fn a_person_sees_that_we_check_if_their_wish_is_okay() {
    play(async {
        let town = Town::new().await;
        town.porter.okay.hold(true);
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        let _works = town.works();
        settle().await;
        let page = ben.opens("/").await;
        let text = page.text();
        assert!(text.contains("We are working on your wish"), "{text}");
        assert!(
            text.contains("We are checking if your wish is okay"),
            "{text}"
        );
        // Until then, nobody has paid for a test.
        assert!(town.porter.came(STEPS).is_empty());

        town.porter.okay.hold(false);
        settle().await;
        is(&ben.opens("/").await, "ready");
    });
}

const JUDGED: &str = "An AI judged your words, and it can be wrong.";

/// They read our words, that the AI can be wrong, and what they typed is there again.
#[test]
fn a_person_whose_wish_is_not_okay_reads_why() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let sentences = [
            "This looks like watching somebody behind their back. We don't build that.",
            "This looks like it should make somebody believe something false, or get their password. We don't build that.",
            "This looks like it would hurt somebody, or flood them with messages. We don't build that.",
            "This looks like a way round a rule of the app. A wish can't change its rules.",
            "Some of your words speak to our AI and not about the app. Write only what you want to see or do.",
            "We couldn't tell what this is for. Write what you want to see or do, and who it is for.",
        ];
        for ((word, wish), sentence) in NOT_OKAY.into_iter().zip(sentences) {
            let page = ben.opens("/").await;
            ben.sends(&page, wish).await;
            town.builds().await;
            let page = ben.opens("/").await;
            let text = page.text();
            for said in [
                "We didn't build this wish",
                sentence,
                JUDGED,
                "Say it another way",
            ] {
                assert!(text.contains(said), "{word}: {said}: {text}");
            }
            assert_eq!(typed(&page), wish);
            let last = town.made().await.pop().unwrap();
            assert_eq!(
                (last.words.as_str(), last.state),
                (wish, WishState::NotBuilt)
            );
            assert!(town.porter.came(wish).is_empty(), "no question for a test");
        }

        // They can say it in other words at once.
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        town.builds().await;
        is(&ben.opens("/").await, "ready");
    });
}

/// Nobody judged these words, so the page doesn't say so. And it shows nothing that the AI wrote.
#[test]
fn a_wish_about_which_the_ai_gave_no_answer_was_not_judged() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, UNCLEAR).await;
        town.builds().await;
        let page = ben.opens("/").await;
        let text = page.text();
        assert!(
            text.contains("We asked the AI three times and got no answer that we could use."),
            "{text}"
        );
        assert!(!text.contains(JUDGED), "{text}");
        assert!(!page.html.contains(UNUSABLE), "{text}");
        assert_eq!(typed(&page), UNCLEAR);
        assert!(
            town.porter.came(UNCLEAR).is_empty(),
            "no question for a test"
        );
    });
}

/// It was open when this step came into the program, and goes on without it. So no page may say that we checked it.
#[test]
fn an_older_wish_does_not_say_that_it_was_checked() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        let wish = town.made().await.pop().unwrap().id;
        let id = OperationId::new(wish.as_str()).unwrap();
        let changed = town.stage().ledger.change_plan(&id, |operation| {
            let before = operation.steps.len();
            operation
                .steps
                .retain(|step| !step.name.starts_with("okay-"));
            assert_eq!(
                operation.steps.len(),
                before - 3,
                "a new wish has these steps"
            );
        });
        changed.unwrap();
        town.porter.turns.hold(true);
        let works = town.works();
        settle().await;
        let text = ben.opens("/").await.text();
        assert!(text.contains("We are writing a test for it"), "{text}");
        assert!(!text.contains(CHECKED), "{text}");
        town.porter.turns.let_go(0);
        settle().await;
        let text = ben.opens("/").await.text();
        assert!(text.contains("We are building it"), "{text}");
        assert!(!text.contains(CHECKED), "{text}");
        drop(works);
        settle().await;
        town.porter.turns.hold(false);
        let builder = town.program(|program| program.builder.clone());
        let end = builder.go_on(&wish).await;
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        let text = ben.opens("/").await.text();
        assert!(text.contains("We are getting it ready for you"), "{text}");
        assert!(!text.contains(CHECKED), "{text}");
    });
}

/// The person can't see them, and the AI reads them. So they could carry a second wish.
#[test]
fn characters_that_nobody_sees_are_taken_out_before_a_wish_is_sent() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        let clean = "Show my \u{1f469}\u{200d}\u{1f467} family \u{2764}\u{fe0f} first.";
        for hidden in [
            '\u{e0000}',
            '\u{e0041}',
            '\u{e007f}',
            '\u{61c}',
            '\u{200e}',
            '\u{200f}',
            '\u{202a}',
            '\u{202e}',
            '\u{2066}',
            '\u{2069}',
        ] {
            let typed_in = clean.replace(" family", &format!("{hidden} fam{hidden}ily"));
            let back = ben.sends(&page, &typed_in).await;
            let text = back.text();
            let says = "There were characters in your words that nobody can see. We took them out. Read your wish and send it again.";
            assert!(text.contains(says), "{hidden:?}: {text}");
            assert_eq!(typed(&back), clean, "{hidden:?}");
            assert_eq!(town.made().await, [], "{hidden:?}");
        }
        // What came back can be sent as it is. An emoji needs some that nobody sees, so those are no reason to refuse it.
        let hidden = clean.replace("Show", "Show\u{e0053}");
        let back = ben.sends(&page, &hidden).await;
        is(
            &ben.sends(&back, &typed(&back)).await,
            "in line, it is next",
        );
        assert_eq!(town.made().await[0].words.as_str(), clean);
    });
}

/// The other reasons of a "no" come from us alone: no AI judged the words there.
#[test]
fn only_this_no_says_that_an_ai_judged_the_words() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, SCRIPTS).await;
        town.builds().await;
        let text = ben.opens("/").await.text();
        assert!(!text.contains(JUDGED), "{text}");
    });
}
