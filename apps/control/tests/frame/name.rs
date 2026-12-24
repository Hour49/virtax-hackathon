//! The product has a name. Our pages say it, and the app in the frame doesn't.

use crate::browser::{APP, Ours, Shown, TRY, selector, text};
use crate::stage::{ANA, play};
use control::frame::{StartSteps, Starting};
use control::shell::site::Site;
use http::Request;
use scraper::Html;
use std::sync::Arc;
use yours_testkit::system::FakeIds;

fn title(html: &str) -> String {
    let page = Html::parse_document(html);
    let what = selector("title");
    page.select(&what).flat_map(|one| one.text()).collect()
}

#[test]
fn a_tab_says_the_name_after_what_the_page_is() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        assert_eq!(title(&ana.open(APP, "/").await.html), "Sign in · Wishtree");
        ana.signs_in(ANA).await;
        ours.stage.tries(ANA, "steps").await;
        for (host, path, begins) in [(APP, "/", "Your app"), (APP, "/normal", "The normal app")] {
            let page: Shown = ana.open(host, path).await;
            assert_eq!(title(&page.html), format!("{begins} · Wishtree"));
        }
        let trial = title(&ana.open(TRY, "/").await.html);
        assert_eq!(trial, "Try your new version · Wishtree");
        let lost = title(&ana.open(APP, "/nowhere").await.html);
        assert_eq!(lost, "There is no such page · Wishtree");
    });
}

/// These two are the first that a stranger sees.
#[test]
fn the_first_pages_say_what_this_is() {
    play(async {
        let sign_in = Ours::new().await.browser().open(APP, "/").await.html;
        let page = Starting {
            ids: Arc::new(FakeIds::default()),
            steps: Arc::new(StartSteps::default()),
        };
        let answer = page.answer(Request::new(vec![])).await;
        let starting = String::from_utf8(answer.into_body()).unwrap();
        assert_eq!(title(&starting), "The app is starting · Wishtree");
        for page in [sign_in, starting] {
            let text = text(&page);
            for words in ["Wishtree", "Apps that become yours"] {
                assert!(text.contains(words), "{words}: {page}");
            }
        }
    });
}
