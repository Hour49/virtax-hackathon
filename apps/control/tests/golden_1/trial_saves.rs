//! What a trial does not save, and who says so.
//!
//! A trial saves only the small records of its own wish, so that a "no" can be undone completely. Every other save "is
//! refused with a clear notice" (spec 02, "What a trial may save"). The app can't give that notice: its machine hears
//! "refused" for everything.

use crate::app::REFUSED;
use crate::author::ABOUT_A_FORM;
use crate::browser::Page;
use crate::town::{Person, Town};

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
/// 3. Without a page of ours they would read only what the app says about any refusal, "check your access". So a version
///    that is right would look broken, and "No, remove it" stands right above it.
/// 4. After a yes, the same button on the same page works.
#[tokio::test(start_paused = true)]
async fn somebody_who_tries_a_version_hears_from_us_what_a_trial_does_not_save() {
    let town = Town::new().await;
    let mut ben = town.signs_in("Dorian O'Vale Class 7a").await;
    let (ours, _) = ben.opens_the_app().await;
    let page = ben.browser.follows(&ours, "Make a wish").await;
    let typed = [("words", ABOUT_A_FORM)];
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

/// What they read in its place. The page is ours, so it says why, and what they typed is not lost.
#[tokio::test(start_paused = true)]
async fn our_page_says_that_it_is_only_a_trial_and_has_what_they_typed() {
    let town = Town::new().await;
    let mut ben = town.signs_in("Dorian O'Vale Class 7a").await;
    let (ours, _) = ben.opens_the_app().await;
    let page = ben.browser.follows(&ours, "Make a wish").await;
    let typed = [("words", ABOUT_A_FORM)];
    let page = ben.browser.presses(&page, "Send my wish", &typed).await;
    let (_, ready) = ben.waits(page).await;
    let bar = ben.browser.follows(&ready, "Try it").await;

    let page = hands_in(&mut ben, &bar).await;
    assert_eq!(page.heading(), "This is only a trial");
    let text = page.text();
    assert!(text.contains("What I saw in the forest"), "{text}");
}

/// Our page asks them to send it again after their yes. Whoever does that leaves this page, and no page on the way has the
/// text any more. So they have to hear it before they go, as they do before "Open again" (`frame/words.rs`: "Nobody may
/// find that out too late").
#[tokio::test(start_paused = true)]
async fn whoever_does_what_our_page_says_hears_first_that_the_text_is_gone_then() {
    let town = Town::new().await;
    let mut ben = town.signs_in("Dorian O'Vale Class 7a").await;
    let (ours, _) = ben.opens_the_app().await;
    let page = ben.browser.follows(&ours, "Make a wish").await;
    let typed = [("words", ABOUT_A_FORM)];
    let page = ben.browser.presses(&page, "Send my wish", &typed).await;
    let (_, ready) = ben.waits(page).await;
    let bar = ben.browser.follows(&ready, "Try it").await;
    let told = hands_in(&mut ben, &bar).await.text();
    assert!(told.contains("What I saw in the forest"), "{told}");

    let question = ben.browser.follows(&bar, "Yes, keep it").await;
    let done = ben.browser.presses(&question, "Keep it", &[]).await;
    let ours = ben.browser.follows(&done, "Open my app").await;
    let first = ben.browser.looks_into(&ours).await;
    let form = ben.browser.follows(&first, "Read it again").await;
    for later in [&question, &done, &ours, &first, &form] {
        assert!(!later.html.contains("What I saw"), "{}", later.text());
    }
    assert!(told.contains("Copy it before"), "{told}");
}
