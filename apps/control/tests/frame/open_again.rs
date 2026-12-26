//! "Open again" in our bar. Two pages of ours in the frame send people there, and each time it has to help. The bar
//! of a trial has the link, too.

use crate::around::inside;
use crate::browser::{APP, Browser, Ours, Shown, TRY, header, selector, text};
use crate::stage::{ANA, Stage, play};
use control::frame::{Pages, SIGN_OUT};
use control::router::{OurPage, OurPages};
use http::Request;
use std::sync::Arc;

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
    who.open(&tab.host, &link).await
}

/// The made-up random numbers begin again with our program, and real ones never come twice. So others open the app first,
/// and this browser gets high ones, in its cookies and as an address, which the next program doesn't reach.
async fn others_come_first(ours: &Arc<Ours>) {
    for _ in 0..20 {
        ours.browser().signs_in("pupil-2").await;
    }
}

/// What stands below the bar. `None`: there is no app.
async fn app_in(ours: &Ours, page: &Shown) -> Option<String> {
    match page.has_frame() {
        true => Some(inside(ours, page).await),
        false => None,
    }
}

/// A browser has one session. Whoever signs out in a second tab and chooses somebody else is that person in the first
/// tab, too. That one doesn't try a version.
#[test]
fn whoever_chose_another_person_in_a_second_tab_opens_that_ones_app_again() {
    let main = Some("the main app of release-1");
    for (host, says, app) in [
        (APP, "You are Dorian O'Vale", main),
        (TRY, "You are not trying a new version", None),
    ] {
        play(async {
            let ours = Ours::new().await;
            ours.stage.moves_to(ANA, "colours").await;
            ours.stage.tries(ANA, "steps").await;
            let mut visitor = ours.browser();
            visitor.signs_in(ANA).await;
            let first_tab = visitor.open(host, "/").await;
            let frame = enters(&ours.stage, &first_tab).await;
            visitor.submits("/", SIGN_OUT, &[]).await;
            visitor.signs_in("pupil-2").await;

            let said = clicks(&ours.stage, &frame).await;
            assert_eq!(said, OurPage::SignedOut { typed: None });
            let page = opens_again(&mut visitor, &first_tab, &said).await;
            let text = page.text();
            assert!(text.contains(says), "{host}: {text}");
            assert_eq!(app_in(&ours, &page).await.as_deref(), app);
        });
    }
}

/// Our program forgets every open page when it starts again. The sessions and the trials are in the database, so
/// everybody is still signed in, and still tries what they tried.
#[test]
fn whoever_clicks_after_a_restart_opens_the_same_app_again() {
    for (host, says, app) in [
        (APP, "You are Ana Mără", "colours"),
        (TRY, "You are trying a new version", "steps"),
    ] {
        play(async {
            let before = Ours::new().await;
            others_come_first(&before).await;
            before.stage.moves_to(ANA, "colours").await;
            before.stage.tries(ANA, "steps").await;
            let mut ana = before.browser();
            ana.signs_in(ANA).await;
            let tab = ana.open(host, "/").await;
            let frame = enters(&before.stage, &tab).await;
            let mut stage = before.stage.clone();
            stage.restart().await;
            let ours = Ours::around(stage, |_| {}, |_, _| None);
            ana.ours = ours.clone();

            let said = clicks(&ours.stage, &frame).await;
            assert_eq!(said, OurPage::NotOpen);
            let page = opens_again(&mut ana, &tab, &said).await;
            let text = page.text();
            assert!(text.contains(says), "{host}: {text}");
            assert_eq!(app_in(&ours, &page).await.as_deref(), Some(app));
        });
    }
}

/// `demo/start` and the profile `offline` have the sessions in the memory of our program, too. So whoever tries the app
/// alone and starts it again is asked who they are, and nothing of theirs is left.
#[test]
fn after_a_restart_of_the_demo_they_choose_who_they_are_again() {
    play(async {
        let before = Ours::new().await;
        others_come_first(&before).await;
        before.stage.moves_to(ANA, "steps").await;
        let mut ana = before.browser();
        let tab = ana.signs_in(ANA).await;
        let frame = enters(&before.stage, &tab).await;
        // Everything is new, also what stands in for the database.
        let ours = Ours::new().await;
        ana.ours = ours.clone();

        let said = clicks(&ours.stage, &frame).await;
        assert_eq!(said, OurPage::NotOpen);
        let page = opens_again(&mut ana, &tab, &said).await;
        let text = page.text();
        assert!(text.contains("Who do you want to be?"), "{text}");
        let page = ana.signs_in(ANA).await;
        assert_eq!(inside(&ours, &page).await, "the main app of release-1");
    });
}
