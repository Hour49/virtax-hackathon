//! What a trial does not save, and who says so.
//!
//! A trial saves only the small records of its own wish, so that a "no" can be undone completely. Every other save "is
//! refused with a clear notice" (spec 02, "What a trial may save"). The app can't give that notice: its machine hears
//! "refused" for everything.

use crate::app::{FORM, HANDS_IN, REFUSED};
use crate::browser::Page;
use crate::town::{Person, Town};
use serde_json::json;
use yours_testkit::model::Recording;

/// A wish about a form that the app has already, as wishes 7 and 10 of the ten are.
const WISH: &str = "Let me read my work once more before I hand it in.";

/// What the AI answers to this wish.
pub fn answers() -> [Recording; 2] {
    let answers = [("wish-check", check()), ("wish-code", change())];
    answers.map(|(prompt, text)| Recording::new(prompt, &text).about(WISH))
}

/// The test hands in work, as the person will.
fn check() -> String {
    let check = json!({
        "version": 1,
        "names": { "links": ["Read it again"], "headings": ["Read it again"], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/" },
            { "follow": { "link": "Read it again" } },
            { "submit": { "form": { "label": "Hand in" }, "fields": [{ "label": "Work", "value": "A test" }] } },
            { "expect_text": { "target": { "heading": "Read it again" }, "contains": "Handed in." } },
        ] }],
    });
    json!({ "says": "The test hands in work.", "check": check }).to_string()
}

fn change() -> String {
    format!(
        "CHANGE 1\n\
         FILE pages/home.php\nSEARCH\n<h1>Home</h1>\nREPLACE\n<h1>Home</h1>\n<p><a href=\"/again\">Read it again</a></p>\nEND\n\
         NEW pages/again.php\nCONTENT\n<section><h1>Read it again</h1>\n<p>{HANDS_IN}</p>\n\
         <form method=\"post\" action=\"/again\"><input type=\"hidden\" name=\"_form_id\" value=\"{FORM}\">\n\
         <label>Work <input name=\"work\"></label><button>Hand in</button></form></section>\nEND\nDONE\n"
    )
}

/// Hands in work on the new page of the app in the frame.
async fn hands_in(who: &mut Person, ours: &Page) -> Page {
    let inside = who.browser.looks_into(ours).await;
    let page = who.browser.follows(&inside, "Read it again").await;
    let typed = [("work", "What I saw in the forest")];
    who.browser.presses(&page, "Hand in", &typed).await
}

/// The order of events:
///
/// 1. A pupil makes a wish about handing in work. Its test hands in work, passes, and the wish is ready to try.
/// 2. They try it and press "Hand in". A trial doesn't save that, and that is right.
/// 3. Below our bar they read only what the app says about any refusal, "check your access". Nothing of ours says that it
///    is the trial. The page before it says "Only the new part can save something", and here the new part is the form. So a
///    version that is right looks broken, and "No, remove it" stands right above it.
/// 4. After a yes, the same button on the same page works.
#[tokio::test(start_paused = true)]
async fn somebody_who_tries_a_version_hears_from_us_what_a_trial_does_not_save() {
    let town = Town::new().await;
    let mut ben = town.signs_in("Dorian O'Vale Class 7a").await;
    let (ours, _) = ben.opens_the_app().await;
    let page = ben.browser.follows(&ours, "Make a wish").await;
    let typed = [("words", WISH)];
    let page = ben.browser.presses(&page, "Send my wish", &typed).await;
    let (_, ready) = ben.waits(page).await;
    assert_eq!(ready.heading(), "Your wish is ready to try");

    let bar = ben.browser.follows(&ready, "Try it").await;
    let in_the_trial = hands_in(&mut ben, &bar).await;

    let question = ben.browser.follows(&bar, "Yes, keep it").await;
    let done = ben.browser.presses(&question, "Keep it", &[]).await;
    let ours = ben.browser.follows(&done, "Open my app").await;
    let after_the_yes = hands_in(&mut ben, &ours).await;
    assert_eq!(after_the_yes.status, 200);
    let text = after_the_yes.text();
    assert!(text.contains("Handed in."), "{text}");

    let (bar, text) = (bar.text(), in_the_trial.text());
    assert!(!text.contains(REFUSED), "our bar: {bar}\nbelow it: {text}");
}
