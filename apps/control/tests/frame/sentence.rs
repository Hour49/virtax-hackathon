//! The sentence of whoever mounts `control` stands on each page of ours, and never in the frame.

use crate::around::{closed_frame, inside};
use crate::browser::{APP, NASTY, Ours, TRY, assert_harmless, selector, text};
use crate::stage::{ANA, HOST, play};
use control::frame::{ManagePage, NORMAL_APP, Says};
use http::Request;
use scraper::Html;
use std::sync::Arc;
use yours_testkit::live::{LiveCall, LiveFault};

/// As somebody reads it. Each page has it once, before everything else.
fn sentences(html: &str) -> Vec<String> {
    assert_harmless(html);
    let (page, what) = (Html::parse_document(html), selector(".sentence"));
    let found: Vec<String> = page.select(&what).map(|one| one.text().collect()).collect();
    for one in &found {
        assert!(text(html).starts_with(one.as_str()), "{html}");
    }
    found
}

/// All kinds of pages that we have on our three addresses.
async fn pages(ours: &Arc<Ours>) -> Vec<(&'static str, String)> {
    let (mut stranger, mut ana) = (ours.browser(), ours.browser());
    let mut pages = vec![
        ("the sign-in", stranger.open(APP, "/").await.html),
        ("the bare address", stranger.open(HOST, "/").await.html),
        ("try, signed out", stranger.open(TRY, "/").await.html),
        ("her app", ana.signs_in(ANA).await.html),
        ("the normal app", ana.open(APP, NORMAL_APP).await.html),
        ("no such page", ana.open(APP, "/nowhere").await.html),
        ("no trial", ana.open(TRY, "/").await.html),
    ];
    ours.stage.tries(ANA, "steps").await;
    pages.push(("her trial", ana.open(TRY, "/").await.html));
    ours.stage
        .live
        .faults
        .next(LiveCall::Session, LiveFault::Fails);
    pages.push(("our trouble", ana.open(APP, "/").await.html));
    let manage = ours.frame.manage_page(&ManagePage {
        says: Says::Fine,
        title: "My wishes",
        body: "<main><h1>My wishes</h1></main>".to_owned(),
        again_after: None,
    });
    pages.push(("manage", String::from_utf8(manage.into_body()).unwrap()));
    pages
}

#[test]
fn it_stands_on_each_page_of_ours_as_text() {
    play(async {
        for sentence in ["Demo without virtax: containers stand in.", NASTY] {
            let ours = Ours::with(|settings| settings.sentence = Some(sentence.to_owned())).await;
            for (which, html) in pages(&ours).await {
                assert_eq!(sentences(&html), [sentence], "{which}: {html}");
            }
        }
        // Without one, there isn't even an empty line.
        for (which, html) in pages(&Ours::new().await).await {
            assert!(sentences(&html).is_empty(), "{which}: {html}");
        }
    });
}

/// Neither in the app nor in what we say in its place.
#[test]
fn it_is_never_in_the_frame() {
    play(async {
        let sentence = "Containers stand in";
        let ours = Ours::with(|settings| settings.sentence = Some(sentence.to_owned())).await;
        let page = ours.browser().signs_in(ANA).await;
        assert!(page.html.contains(sentence), "{}", page.html);
        let app = inside(&ours, &page).await;
        assert!(!app.is_empty() && !app.contains(sentence), "{app}");

        // Without the cookie, we answer there ourselves.
        let (address, _) = closed_frame(&page);
        let request = Request::get("/").header("host", &address);
        let answer = ours.stage.router.answer(request.body(vec![]).unwrap());
        let answer = answer.await;
        assert_eq!(answer.status(), 403);
        let html = String::from_utf8(answer.into_body()).unwrap();
        assert!(!html.is_empty() && !html.contains(sentence), "{html}");
    });
}
