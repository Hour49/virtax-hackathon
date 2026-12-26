//! "Open again" in our bar. Two pages of ours in the frame send people there, and each time it has to help.

use crate::around::inside;
use crate::browser::{APP, Browser, Ours, Shown, header, selector, text};
use crate::stage::{ANA, Stage, play};
use control::frame::{Pages, SIGN_OUT};
use control::router::{OurPage, OurPages};
use http::Request;

/// The first look into the frame of this tab. From then on, the browser has this address and this cookie for it.
async fn enters(stage: &Stage, tab: &Shown) -> (String, String) {
    let source = tab.all("iframe", "src").remove(0);
    let source = source.strip_prefix("https://").unwrap();
    let (host, path) = source.split_once('/').unwrap();
    let request = Request::get(format!("/{path}")).header("host", host);
    let answer = stage.ask(request.body(vec![]).unwrap()).await;
    let cookie = header(&answer, "set-cookie");
    (
        host.to_owned(),
        cookie.split(';').next().unwrap().to_owned(),
    )
}

/// A click on a link of the app in that frame. What comes is a page of ours.
async fn clicks(stage: &Stage, (host, cookie): &(String, String)) -> OurPage {
    let request = Request::get("/").header("host", host);
    let request = request.header("cookie", cookie).body(vec![]).unwrap();
    stage.ours(&stage.ask(request).await)
}

/// The page in the frame names the link, and it stands in the bar above. They press it.
async fn opens_again(who: &mut Browser, tab: &Shown, said: &OurPage) -> Shown {
    let said = text(&String::from_utf8(Pages.html(said)).unwrap());
    assert!(said.contains("Press \"Open again\" above."), "{said}");
    let link = {
        let (tab, links) = (tab.parsed(), selector("header.bar a"));
        let mut links = tab.select(&links);
        let again = links.find(|link| link.text().collect::<String>() == "Open again");
        again.unwrap().attr("href").unwrap().to_owned()
    };
    who.open(APP, &link).await
}

/// A browser has one session. Whoever signs out in a second tab and chooses somebody else is that person in the first
/// tab, too.
#[test]
fn whoever_chose_another_person_in_a_second_tab_opens_that_ones_app_again() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let mut visitor = ours.browser();
        let first_tab = visitor.signs_in(ANA).await;
        let frame = enters(&ours.stage, &first_tab).await;
        visitor.submits("/", SIGN_OUT, &[]).await;
        visitor.signs_in("pupil-2").await;

        let said = clicks(&ours.stage, &frame).await;
        assert_eq!(said, OurPage::SignedOut { typed: None });
        let page = opens_again(&mut visitor, &first_tab, &said).await;
        let text = page.text();
        assert!(text.contains("You are Dorian O'Vale"), "{text}");
        assert_eq!(inside(&ours, &page).await, "the main app of release-1");
    });
}

/// Our program forgets every open page when it starts again. The sessions are in the database, so everybody is still
/// signed in.
#[test]
fn whoever_clicks_after_a_restart_opens_their_own_app_again() {
    play(async {
        let before = Ours::new().await;
        before.stage.moves_to(ANA, "steps").await;
        let mut ana = before.browser();
        let tab = ana.signs_in(ANA).await;
        let frame = enters(&before.stage, &tab).await;
        let mut stage = before.stage.clone();
        stage.restart().await;
        let ours = Ours::around(stage, |_| {}, |_, _| None);
        // The made-up random numbers begin again, too. Somebody else uses up those that Ana's cookies have.
        for _ in 0..20 {
            ours.browser().open(APP, "/").await;
        }
        ana.ours = ours.clone();

        let said = clicks(&ours.stage, &frame).await;
        assert_eq!(said, OurPage::NotOpen);
        let page = opens_again(&mut ana, &tab, &said).await;
        let text = page.text();
        assert!(text.contains("You are Ana Mără"), "{text}");
        assert_eq!(inside(&ours, &page).await, "steps");
    });
}
