//! Golden path 1: a user makes a wish, tries it on a fork, accepts it, and is routed to their version. Others stay
//! on the main app.
//!
//! Everything goes through the front door of the whole program, as a browser would send it, and each click is on
//! something that stands on the page before. The pages, the router, the background work, the builder, the check
//! runner and its visits, the trials, the access check and the data endpoint are the real ones. virtax, the
//! databases, the ledger, the clock and the AI are fakes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod after_an_update;
mod app;
mod author;
mod broken_page;
mod browser;
mod place;
mod places_at_home;
mod pointing;
mod pointing_more;
#[allow(dead_code)]
#[path = "../shell/stage.rs"]
mod shell;
mod town;
mod trial_saves;

mod visitors;
mod widget;

use author::{SAVED_BY_THE_TEST, WISH};
use browser::Page;
use serde_json::json;
use town::{Person, Town, at};
use yours_core::ids::BuildHash;
use yours_core::serves::{AppVersion, Serves};
use yours_core::version::{BuiltOn, VersionRecord, WishState};
use yours_testkit::build::{person, release};

/// `pupil-2`, who makes the wish.
const BEN: &str = "Dorian O'Vale Class 7a";
/// `pupil-3`, in the same class.
const ZOE: &str = "Élia Vânt Class 7a";
const NO_TRIAL: &str = "You are not trying a new version";

/// Is this the normal app, as everybody has it?
#[track_caller]
fn is_the_normal_app(inside: &Page) {
    assert_eq!((inside.status, inside.heading().as_str()), (200, "Home"));
    assert!(!inside.has_link("Steps"), "{}", inside.text());
}

/// They open the app again, click in the tab that was open all the time, and look at their wishes.
async fn has_only_the_normal_app(who: &mut Person) {
    let (ours, inside) = who.opens_the_app().await;
    is_the_normal_app(&inside);
    assert!(ours.text().contains("The normal app"), "{}", ours.text());
    let open = format!("http://{}/", who.inside.host);
    is_the_normal_app(&who.browser.opens(&open).await);
    let wishes = who.browser.follows(&ours, "Make a wish").await;
    assert_eq!(wishes.heading(), "Make a wish");
    assert!(!wishes.html.contains(WISH), "{}", wishes.text());
}

/// Types the wish and waits until it is ready to try.
async fn wishes(who: &mut Person) -> Page {
    let (ours, _) = who.opens_the_app().await;
    let page = who.browser.follows(&ours, "Make a wish").await;
    assert_eq!(page.heading(), "Make a wish");
    let typed = [("words", WISH)];
    let page = who.browser.presses(&page, "Send my wish", &typed).await;
    let (headings, page) = who.waits(page).await;
    let expected = ["Your wish is in line", "We are working on your wish"];
    // The program may begin before the first page is there.
    let headings: Vec<_> = headings.iter().map(String::as_str).collect();
    assert!(
        headings.ends_with(&[expected[1], "Your wish is ready to try"]),
        "{headings:?}"
    );
    assert!(
        headings.len() == 2 || headings[0] == expected[0],
        "{headings:?}"
    );
    assert!(page.text().contains(WISH), "{}", page.text());
    page
}

/// Opens the trial and saves a step in it. The answer is our page around the trial, and the page with the step.
async fn tries(who: &mut Person, page: &Page, step: &str) -> (Page, Page) {
    let ours = who.browser.follows(page, "Try it").await;
    assert_eq!(ours.heading(), "You are trying a new version");
    let inside = who.browser.looks_into(&ours).await;
    let steps = who.browser.follows(&inside, "Steps").await;
    assert_eq!(steps.heading(), "Steps");
    // What the test saved stayed in its own school.
    assert!(steps.text().contains("nothing yet"), "{}", steps.text());
    let typed = [("step", step)];
    let steps = who.browser.presses(&steps, "Save step", &typed).await;
    assert!(steps.text().contains(step), "{}", steps.text());
    (ours, steps)
}

/// Which app their row in the live database says.
async fn uses(town: &Town, id: &str) -> AppVersion {
    let people = town.rows().await.people;
    let row = people.into_iter().find(|(who, _)| *who == person(id));
    row.unwrap().1.version().clone()
}

fn is_private(serves: &Serves, wish: &VersionRecord, id: &str) -> bool {
    matches!(serves, Serves::Private { version, person: who, .. } if *version == wish.id && *who == person(id))
}

#[tokio::test(start_paused = true)]
async fn a_sentence_becomes_an_app_of_ones_own() {
    let town = Town::new().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    has_only_the_normal_app(&mut zoe).await;
    has_only_the_normal_app(&mut ben).await;

    let ready = wishes(&mut ben).await;
    has_only_the_normal_app(&mut zoe).await;
    let (trial, _) = tries(&mut ben, &ready, "Read the first page").await;
    let tried = town.last_served();
    let checked = town.wish().await;
    assert!(is_private(&tried.serves, &checked, "pupil-2"), "{tried:?}");
    // Until they say yes, nothing has changed for anybody.
    is_the_normal_app(&ben.opens_the_app().await.1);
    has_only_the_normal_app(&mut zoe).await;
    assert_eq!(town.records(&checked).await, [].into());

    let question = ben.browser.follows(&trial, "Yes, keep it").await;
    assert_eq!(question.heading(), "Keep this version?");
    assert_eq!(uses(&town, "pupil-2").await, AppVersion::Main);
    let done = ben.browser.presses(&question, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now");

    // Their way to the app leads to their version now, with what they saved while they tried it.
    let ours = ben.browser.follows(&done, "Open my app").await;
    let label = format!("Your version: {WISH}");
    assert!(ours.text().contains(&label), "{}", ours.text());
    let inside = ben.browser.looks_into(&ours).await;
    let steps = ben.browser.follows(&inside, "Steps").await;
    assert!(
        steps.text().contains("Read the first page"),
        "{}",
        steps.text()
    );

    // It is to the byte what they tried and what passed the test.
    let (live, accepted) = (town.last_served(), town.wish().await);
    assert!(is_private(&live.serves, &accepted, "pupil-2"), "{live:?}");
    assert_eq!(live.files, tried.files);
    assert_eq!(
        accepted,
        VersionRecord {
            state: accepted.state,
            ..checked
        }
    );
    assert_eq!(accepted.state, WishState::Accepted);
    let build = accepted.build.as_ref().unwrap();
    assert_eq!(build.files, live.files, "it changed both files of the app");
    let on = BuiltOn::Release(release("release-1"));
    assert_eq!(
        BuildHash::of(&on, &live.files, &build.check).unwrap(),
        build.hash
    );

    // Others stay on the main app, and their rows are as they were.
    has_only_the_normal_app(&mut zoe).await;
    for (who, row) in town.rows().await.people {
        let is_ben = who == person("pupil-2");
        assert_eq!(*row.version() != AppVersion::Main, is_ben, "{who}");
    }
    // The test saved something, too, and that was never in the live database.
    let expected = [(person("pupil-2"), json!("Read the first page"))];
    assert_eq!(town.records(&accepted).await, expected.into());
    assert!(!steps.text().contains(SAVED_BY_THE_TEST));
    // One question if the wish is okay, one for the test, one for the code and one about what the AI decided. Nobody asked
    // again.
    let asked = town.author.model.asked();
    let asked: Vec<_> = asked.iter().map(|one| one.prompt.as_str()).collect();
    assert_eq!(
        asked,
        ["wish-okay", "wish-check", "wish-code", "wish-cards"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_no_changes_nothing() {
    let town = Town::new().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let (before, things) = (town.rows().await, town.things());
    let ready = wishes(&mut ben).await;
    let (trial, steps) = tries(&mut ben, &ready, "Read the first page").await;
    let question = ben.browser.follows(&trial, "No, remove it").await;
    assert_eq!(question.heading(), "Remove this version?");
    let over = ben.browser.presses(&question, "Remove it", &[]).await;
    assert_eq!(over.heading(), "This trial is over");

    has_only_the_normal_app(&mut zoe).await;
    let (ours, inside) = ben.opens_the_app().await;
    is_the_normal_app(&inside);
    assert!(!ours.has_link("Try your new version"), "{}", ours.text());
    // What is still open of the trial shows and saves nothing any more.
    let again = ben.browser.opens(&at("try", "/")).await;
    assert_eq!((again.status, again.heading().as_str()), (404, NO_TRIAL));
    let typed = [("step", "Read the second page")];
    let late = ben.browser.presses(&steps, "Save step", &typed).await;
    assert_ne!(late.status, 200, "{}", late.text());

    let (after, wish) = (town.rows().await, town.wish().await);
    assert_eq!(wish.state, WishState::Refused);
    assert_eq!(town.records(&wish).await, [].into());
    for (row, old) in after.people.iter().zip(&before.people) {
        assert_eq!((&row.0, row.1.version()), (&old.0, old.1.version()));
        assert_eq!(row.1.stored_trial(), None, "{}", row.0);
    }
    assert_eq!(after.open, before.open);
    assert_eq!(town.things(), things, "something of the wish is left");
}

/// The wish is Ben's alone, while he tries it and when it is his app.
#[tokio::test(start_paused = true)]
async fn nobody_else_sees_opens_or_answers_it() {
    let town = Town::new().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let ready = wishes(&mut ben).await;
    let (trial, steps) = tries(&mut ben, &ready, "Read the first page").await;
    let (yes, no) = (
        ben.browser.follows(&trial, "Yes, keep it").await,
        ben.browser.follows(&trial, "No, remove it").await,
    );
    let wish = town.wish().await;
    let forms = [(&yes, "Keep it"), (&no, "Remove it")];
    strangers_get_nothing(&town, &mut zoe, &wish, &trial, &steps, &forms).await;

    let done = ben.browser.presses(&yes, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now");
    let (ours, inside) = ben.opens_the_app().await;
    let steps = ben.browser.follows(&inside, "Steps").await;
    // Ben goes to the normal app and could come back with this button.
    let back = ben.browser.presses(&done, "Use this", &[]).await;
    assert_eq!(back.heading(), "You use the normal app");
    let forms = [(&yes, "Keep it"), (&back, "Use this")];
    strangers_get_nothing(&town, &mut zoe, &wish, &ours, &steps, &forms).await;
}

/// Zoe, and somebody who is not signed in, with every address and every form that Ben has.
async fn strangers_get_nothing(
    town: &Town,
    zoe: &mut Person,
    wish: &VersionRecord,
    ours: &Page,
    steps: &Page,
    forms: &[(&Page, &str)],
) {
    let (before, records) = (town.rows().await, town.records(wish).await);
    let is_closed = |page: &Page| {
        for secret in [WISH, wish.id.as_str(), "Read the first page", "Next step"] {
            assert!(
                !page.html.contains(secret),
                "{secret} on {}{}: {}",
                page.host,
                page.path,
                page.html
            );
        }
    };
    let again = format!("/?again={}", wish.id);
    let mine = zoe.browser.opens(&at("manage", "/")).await;
    for path in ["/", "/?app", &again, "/trial/yes", "/trial/no"] {
        let page = zoe.browser.opens(&at("manage", path)).await;
        assert_eq!(page.heading(), "Make a wish", "{path}");
        is_closed(&page);
    }
    let page = zoe.browser.opens(&at("try", "/")).await;
    assert_eq!((page.status, page.heading().as_str()), (404, NO_TRIAL));
    is_closed(&page);

    let mut nobody = town.browser();
    for browser in [&mut zoe.browser, &mut nobody] {
        // The way into the frame, and the address behind it. Both came to Ben's browser.
        for address in [ours.frame(), format!("http://{}/steps", steps.host)] {
            let page = browser.opens(&address).await;
            assert_ne!(page.status, 200, "{address}: {}", page.text());
            is_closed(&page);
        }
        let (action, mut fields) = steps.form("Save step", &[]);
        fields.last_mut().unwrap().1 = "Written by somebody else".to_owned();
        let page = browser.sends(steps, &action, &fields).await;
        assert_ne!(page.status, 200, "{}", page.text());
        for (page, button) in forms {
            let (action, fields) = page.form(button, &[]);
            let answer = browser.sends(&mine, &action, &fields).await;
            assert_eq!(answer.status, 403, "{button}: {}", answer.text());
            is_closed(&answer);
        }
    }
    assert_eq!(town.rows().await, before);
    assert_eq!(town.records(wish).await, records);
    has_only_the_normal_app(zoe).await;
}
