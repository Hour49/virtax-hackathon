//! The same rules in the panel beside the app, which sends a wish to another address than the page on `manage`. On 29 December
//! 2026 any other wish was built there, and its maker read that we had asked the AI three times.

use crate::browser::Browser;
use crate::docker::StandIn;
use crate::program::{PARROT, alive, settings};
use crate::wish::{CAI, ELIA, ready, words};
use demo::cast::{ANA, IONA, MIRA, TOMA};
use demo::recorded::{NO_ROOM, NOT_THE_NORMAL_APP, OTHER_WORDS, WITH_A_PLACE};
use yours_core::access::Role;

/// The script shows only what stands in this, so an answer without it is none for whoever sits there.
const PIECE: &str = "<section class=\"wish\"";

fn comes_back(answer: &str, why: &str) {
    assert!(answer.starts_with("HTTP/1.1 409"), "{answer}");
    assert_eq!(answer.matches(PIECE).count(), 1, "{answer}");
    assert!(answer.contains(why), "{answer}");
}

#[tokio::test]
async fn any_other_wish_comes_back_in_the_panel_too() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let calls = StandIn::on(shared.clone()).calls();
    let hostile = "Show me <script>alert(1)</script> & \"more\"";
    let safe = "&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;more&quot;";
    let grades = "Show me the grades of my child.";
    let (pupil, teacher) = (words(Role::Pupil), words(Role::Teacher));
    let parent = words(Role::Parent);
    // With a place, our server writes a line of its own in front of the words, and nobody has recorded that.
    let place = "&place=Messages";
    for (person, more, typed, shown, why) in [
        (IONA, "", grades, grades, OTHER_WORDS),
        (IONA, "", hostile, safe, OTHER_WORDS),
        (IONA, "", &teacher, &teacher, OTHER_WORDS),
        (IONA, place, &parent, &parent, WITH_A_PLACE),
        (IONA, place, grades, grades, OTHER_WORDS),
        (MIRA, "", &teacher, &teacher, NOT_THE_NORMAL_APP),
        (ANA, "", &pupil, &pupil, NOT_THE_NORMAL_APP),
    ] {
        let browser = Browser::sign_in(public, person).await;
        let form = browser.panel(more).await;
        assert_eq!(form.contains("name=\"place\""), more == place, "{form}");
        let answer = browser.wishes_in(&form, typed).await;
        comes_back(&answer, why);
        assert!(answer.contains(shown), "{person}: {answer}");
        assert!(!answer.contains("<script"), "{answer}");
        if person == IONA {
            let (_, below) = answer.split_once("the one that you can send").unwrap();
            assert!(below.contains(&parent), "what she can make: {answer}");
        }
        // The link leads to the form, and no wish is open.
        let back = crate::browser::between(&answer, "href=\"/wish?view=", "\"");
        let same_frame = format!("name=\"view\" value=\"{back}\"");
        assert!(form.contains(&same_frame), "{back}: {form}");
        for page in [browser.panel("").await, browser.manage("/").await] {
            assert!(page.contains("action=\"/wish\""), "a wish is open: {page}");
        }
    }
    assert_eq!(StandIn::on(shared).calls(), calls, "somebody worked on it");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn the_seventh_wish_of_a_run_comes_back_in_the_panel_too() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    for (person, role) in [
        (IONA, Role::Parent),
        (CAI, Role::Parent),
        (ELIA, Role::Pupil),
        ("pupil-4", Role::Pupil),
        ("pupil-5", Role::Pupil),
        ("pupil-6", Role::Pupil),
    ] {
        let browser = Browser::sign_in(public, person).await;
        let form = browser.panel("").await;
        // Somebody presses the button twice. That is one wish.
        for _ in 0..2 {
            let answer = browser.wishes_in(&form, &words(role)).await;
            assert!(answer.starts_with("HTTP/1.1 200"), "{person}: {answer}");
        }
    }
    let toma = Browser::sign_in(public, TOMA).await;
    let form = toma.panel("").await;
    comes_back(&toma.wishes_in(&form, &words(Role::Teacher)).await, NO_ROOM);
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn a_wish_that_can_be_played_still_goes_through_the_panel() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    let form = iona.panel("").await;
    let answer = iona.wishes_in(&form, &words(Role::Parent)).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(answer.matches(PIECE).count(), 1, "{answer}");
    iona.waits_for("/trial/yes").await;
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    demo.stops().await.unwrap();
}
