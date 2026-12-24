//! What a person hears about their wish when they open the app (spec 03): that it is ready to try, or that it was not
//! built. One line at a time. `tests/wishes/heard.rs` has the same with a real builder.

use crate::after_update::notices;
use crate::browser::{APP, Browser, MANAGE, Ours, Shown, TRY, header, pupil, selector};
use crate::stage::{ANA, BEN, ZOE, play};
use control::frame::{NORMAL_APP, SIGN_OUT};
use std::sync::Arc;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{family, person};
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const READY: &str = "Your wish is ready. Try it";
const NOT_BUILT: &str = "We didn't build your wish. See why";
const CAME: &str = "The app was updated, and your version came along.";
const NO_START: &str = "Your version could not start, so this is the normal app.";
const NOTHING: [&str; 0] = [];

async fn opens(browser: &mut Browser) -> Shown {
    let page = browser.open(APP, "/").await;
    assert!(page.has_frame(), "{}", page.html);
    page
}

async fn hears(browser: &mut Browser) -> Vec<String> {
    notices(&opens(browser).await)
}

/// The wish of this person came to nothing.
async fn is_not_built(ours: &Ours, id: &str, author: &str) {
    let change = |record: &mut VersionRecord| {
        record.author = person(author);
        record.state = WishState::NotBuilt;
        record.build = None;
    };
    ours.stage.change_version(id, change).await;
}

/// Where the links in the line lead.
fn leads_to(page: &Shown) -> Vec<String> {
    page.all("[role=\"status\"] a", "href")
}

async fn with_zoe() -> Arc<Ours> {
    Ours::with(|settings| settings.people.push(pupil(ZOE, "Zoe"))).await
}

#[test]
fn a_wish_that_is_ready_is_said_until_the_trial_is_over() {
    play(async {
        let ours = Ours::new().await;
        let mut ben = ours.browser();
        assert_eq!(notices(&ben.signs_in(BEN).await), NOTHING);
        ours.stage.tries(BEN, "steps").await;
        for _ in 0..2 {
            let page = opens(&mut ben).await;
            assert_eq!(notices(&page), [READY]);
            assert_eq!(leads_to(&page), [format!("https://{TRY}/")]);
        }
        // Where they are already, or where they went on purpose, it would only be in the way.
        assert_eq!(notices(&ben.open(APP, NORMAL_APP).await), NOTHING);
        assert_eq!(notices(&ben.open(TRY, "/").await), NOTHING);
        ours.stage.clock.pass(3600);
        assert_eq!(hears(&mut ben).await, NOTHING);
    });
}

#[test]
fn a_wish_that_was_not_built_is_said_once_in_each_browser() {
    play(async {
        let ours = Ours::new().await;
        is_not_built(&ours, "colours", ANA).await;
        for _ in 0..2 {
            let mut ana = ours.browser();
            let page = ana.signs_in(ANA).await;
            assert_eq!(notices(&page), [NOT_BUILT]);
            assert_eq!(leads_to(&page), [format!("https://{MANAGE}/")]);
            assert_eq!(hears(&mut ana).await, NOTHING);
        }
        // The next one is news again.
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        ours.stage.adds("notes", "release-1").await;
        assert_eq!(hears(&mut ana).await, NOTHING);
        is_not_built(&ours, "notes", ANA).await;
        assert_eq!(hears(&mut ana).await, [NOT_BUILT]);
        assert_eq!(hears(&mut ana).await, NOTHING);
    });
}

/// Only a page with the line in it counts.
#[test]
fn a_page_that_did_not_say_it_leaves_it_for_the_next_one() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        is_not_built(&ours, "colours", ANA).await;
        assert_eq!(notices(&ana.open(APP, NORMAL_APP).await), NOTHING);
        ours.stage.tries(ANA, "steps").await;
        assert_eq!(notices(&ana.open(TRY, "/").await), NOTHING);
        assert_eq!(hears(&mut ana).await, [READY]);
        ours.stage.clock.pass(3600);
        assert_eq!(hears(&mut ana).await, [NOT_BUILT]);
    });
}

/// The ledger has the wishes of everybody, and a browser can have several people.
#[test]
fn nobody_hears_about_the_wish_of_somebody_else() {
    play(async {
        let ours = Ours::new().await;
        is_not_built(&ours, "colours", ANA).await;
        let mut shared = ours.browser();
        assert_eq!(notices(&shared.signs_in(BEN).await), NOTHING);
        shared.submits("/", SIGN_OUT, &[]).await;
        assert_eq!(notices(&shared.signs_in(ANA).await), [NOT_BUILT]);
        shared.submits("/", SIGN_OUT, &[]).await;
        // What Ana has heard here says nothing about Ben's.
        is_not_built(&ours, "steps", BEN).await;
        assert_eq!(notices(&shared.signs_in(BEN).await), [NOT_BUILT]);
    });
}

/// It is old news when they have made another wish since.
#[test]
fn only_the_latest_wish_counts() {
    play(async {
        let ours = Ours::new().await;
        is_not_built(&ours, "steps", ANA).await;
        assert_eq!(notices(&ours.browser().signs_in(ANA).await), NOTHING);
    });
}

#[test]
fn a_version_that_cannot_start_comes_before_everything() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        ours.stage.tries(ANA, "colours").await;
        let cannot = |cannot| move |record: &mut VersionRecord| record.cannot_start = cannot;
        ours.stage.change_version("steps", cannot(true)).await;
        let mut ana = ours.browser();
        assert_eq!(notices(&ana.signs_in(ANA).await), [NO_START]);
        assert_eq!(hears(&mut ana).await, [NO_START]);
        ours.stage.change_version("steps", cannot(false)).await;
        assert_eq!(hears(&mut ana).await, [READY]);
    });
}

/// First what happened to their app, then what they can do next. Each line is said, one at a time.
#[test]
fn news_of_an_update_comes_first_and_nothing_is_lost() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        is_not_built(&ours, "colours", ANA).await;
        ours.stage.updates().await;
        // What an update makes of an older wish is no new wish.
        let of_steps = |record: &mut VersionRecord| record.family = family("steps");
        ours.stage.change_version("steps-2", of_steps).await;
        let mut ana = ours.browser();
        assert_eq!(notices(&ana.signs_in(ANA).await), [CAME]);
        ours.stage.adds("notes", "release-2").await;
        ours.stage.tries(ANA, "notes").await;
        assert_eq!(hears(&mut ana).await, [READY]);
        ours.stage.clock.pass(3600);
        is_not_built(&ours, "notes", ANA).await;
        assert_eq!(hears(&mut ana).await, [NOT_BUILT]);
        assert_eq!(hears(&mut ana).await, NOTHING);
    });
}

#[test]
fn a_new_version_of_an_older_wish_hides_no_line() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        is_not_built(&ours, "colours", ANA).await;
        ours.stage.updates().await;
        let of_steps = |record: &mut VersionRecord| record.family = family("steps");
        ours.stage.change_version("steps-2", of_steps).await;
        let mut ana = ours.browser();
        assert_eq!(notices(&ana.signs_in(ANA).await), [CAME]);
        assert_eq!(hears(&mut ana).await, [NOT_BUILT]);
        assert_eq!(hears(&mut ana).await, NOTHING);
    });
}

/// Whoever lost their version hears it for days. That must not hide a wish that waits for them.
#[test]
fn a_lost_version_is_said_again_only_when_no_wish_is_ready() {
    play(async {
        let ours = with_zoe().await;
        ours.stage.adds("notes", "release-1").await;
        ours.stage.moves_to(ZOE, "notes").await;
        ours.stage.updates().await;
        ours.stage.adds("plans", "release-2").await;
        ours.stage.tries(ZOE, "plans").await;
        is_not_built(&ours, "colours", ZOE).await;
        let is_lost = |lines: &[String]| {
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(lines[0].contains("could not come along"), "{lines:?}");
        };
        let mut zoe = ours.browser();
        is_lost(&notices(&zoe.signs_in(ZOE).await));
        assert_eq!(hears(&mut zoe).await, [READY]);
        ours.stage.clock.pass(3600);
        for _ in 0..2 {
            is_lost(&hears(&mut zoe).await);
        }
        ours.stage.back_to_main(ZOE).await;
        assert_eq!(hears(&mut zoe).await, [NOT_BUILT]);
        assert_eq!(hears(&mut zoe).await, NOTHING);
    });
}

/// The app comes also without this line. And whoever didn't hear it hears it the next time.
#[test]
fn a_ledger_without_an_answer_only_puts_it_off() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        is_not_built(&ours, "colours", ANA).await;
        ours.ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        let first = ana.open(APP, "/").await;
        assert_eq!(ours.ledger.faults.left(), 0, "nobody asked the ledger");
        assert_eq!((first.status, first.has_frame()), (200, true));
        let lines = [notices(&first), hears(&mut ana).await].concat();
        assert_eq!(lines, [NOT_BUILT]);
    });
}

/// It is a line for the person alone: no words of theirs for whoever looks over their shoulder, and nothing in the
/// cookies of this computer that names them or the wish.
#[test]
fn neither_the_line_nor_the_browser_tells_what_the_wish_was() {
    play(async {
        let ours = Ours::new().await;
        is_not_built(&ours, "colours", ANA).await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        // A browser that has the session and nothing else.
        let mut request = ana.get(APP, "/");
        let key = ana.session(APP).await.unwrap().key;
        let session = format!("{}={}", control::frame::SESSION_COOKIE, key.expose());
        let session = session.parse().unwrap();
        request.headers_mut().insert("cookie", session);
        let answer = ours.frame.answer(request).await;
        let cookies: Vec<_> = answer
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|cookie| cookie.to_str().unwrap().to_lowercase())
            .collect();
        assert!(!cookies.is_empty());
        for cookie in &cookies {
            for word in [ANA, "colours", "notbuilt", "not_built", "step"] {
                assert!(!cookie.contains(word), "{word} in {cookie}");
            }
            // Until the next wish, nobody hears it again.
            let life = cookie.split("max-age=").nth(1).unwrap();
            let life: u64 = life.split(';').next().unwrap().parse().unwrap();
            assert!(life >= 90 * 24 * 60 * 60, "{cookie}");
        }
        assert_eq!(header(&answer, "content-type"), "text/html; charset=utf-8");
        let html = String::from_utf8(answer.into_body()).unwrap();
        let page = scraper::Html::parse_document(&html);
        let line = page.select(&selector("[role=\"status\"]")).next().unwrap();
        let line: String = line.text().collect();
        assert_eq!(line, NOT_BUILT);
    });
}
