//! Our page around the app has a script since spec 12, and no other page of ours has one.

use crate::browser::{APP, MANAGE, NASTY, Ours, Shown, TRY, directives, selector};
use crate::stage::{ANA, BEN, play};
use control::frame::NORMAL_APP;
use std::collections::BTreeSet;
use yours_core::text::Text;
use yours_core::version::VersionRecord;

/// The text and the nonce of the only script on this page.
#[track_caller]
fn script(page: &Shown) -> (String, String) {
    let (parsed, scripts) = (page.parsed(), selector("script"));
    let found: Vec<_> = parsed.select(&scripts).collect();
    assert_eq!(found.len(), 1, "scripts on {}{}", page.host, page.path);
    let nonce = found[0].attr("nonce").unwrap_or_default().to_owned();
    (found[0].text().collect(), nonce)
}

/// `'unsafe-inline'` in place of the nonce makes this red.
#[test]
fn the_pages_around_the_app_run_one_script_and_only_with_the_nonce_of_this_answer() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "colours").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        let mut nonces = BTreeSet::new();
        for (host, path) in [(APP, "/"), (APP, NORMAL_APP), (TRY, "/"), (APP, "/")] {
            let page = ana.open(host, path).await;
            let (text, nonce) = script(&page);
            assert!(!text.trim().is_empty(), "{host}{path}");
            assert!(nonce.len() >= 32, "{host}{path}: {nonce:?}");
            let policy = directives(&page.policy);
            assert_eq!(policy["script-src"], format!("'nonce-{nonce}'"));
            assert_eq!(policy["connect-src"], "'self'");
            assert_eq!(policy["frame-ancestors"], "'none'");
            nonces.insert(nonce);
        }
        assert_eq!(nonces.len(), 4, "a nonce came twice");
    });
}

#[test]
fn no_other_page_of_ours_has_a_script() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let sign_in = ana.open(APP, "/").await;
        let app = ana.signs_in(ANA).await;
        script(&app);
        let no_trial = ana.open(TRY, "/").await;
        let nowhere = ana.open(APP, "/nowhere").await;
        let door = ana.open("yours.test", "/").await;
        for page in [sign_in, no_trial, nowhere, door] {
            assert!(!page.has_frame(), "{}{}", page.host, page.path);
            assert!(page.all("script", "nonce").is_empty(), "{}", page.html);
            let policy = directives(&page.policy);
            assert!(!policy.contains_key("script-src"), "{}", page.policy);
            assert!(!policy.contains_key("connect-src"), "{}", page.policy);
        }
    });
}

/// Text inside a script would need another way of escaping, so there is none: no name, no wish and no address of a frame.
#[test]
fn the_script_is_the_same_for_everybody() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let words = Text::new(NASTY).unwrap();
        let change = |record: &mut VersionRecord| record.words = words;
        ours.stage.change_version("steps", change).await;
        ours.stage.tries(ANA, "colours").await;
        let (mut ana, mut ben) = (ours.browser(), ours.browser());
        let (of_ana, of_ben) = (ana.signs_in(ANA).await, ben.signs_in(BEN).await);
        let trial = ana.open(TRY, "/").await;
        let text = script(&of_ana).0;
        assert_eq!(text, script(&of_ben).0);
        assert_eq!(text, script(&trial).0);
    });
}

/// Whoever has no scripts sees what they see today. The script hides these, and only when the widget is there.
#[test]
fn the_links_of_today_are_still_on_the_page() {
    play(async {
        let ours = Ours::with(|settings| settings.has_ai = true).await;
        ours.stage.moves_to(ANA, "steps").await;
        ours.stage.tries(ANA, "colours").await;
        let mut ana = ours.browser();
        let app = ana.signs_in(ANA).await;
        script(&app);
        let links = app.all("a", "href");
        for link in [
            NORMAL_APP.to_owned(),
            format!("https://{TRY}/"),
            format!("https://{MANAGE}/"),
        ] {
            assert!(links.contains(&link), "{link} in {links:?}");
        }
        let trial = ana.open(TRY, "/").await;
        script(&trial);
        let links = trial.all("a", "href");
        for path in ["/trial/yes", "/trial/no"] {
            let link = format!("https://{MANAGE}{path}");
            assert!(links.contains(&link), "{link} in {links:?}");
        }
    });
}
