//! "This is taking longer than usual" (spec 03, "When the data takes too long"). The watch says that
//! Access gave up a read, and the app answers as it likes.

use crate::stage::{ANA, BEN, Plan, Stage, Tab, all, hello, html, play, text};
use control::router::{GivenBack, OurPage, Saves, Show};
use http::Response;
use yours_core::ports::guest::{DialError, Page};

const AGAIN: OurPage = OurPage::SlowData { loads_again: true };
const NO_MORE: OurPage = OurPage::SlowData { loads_again: false };

type Shown = Response<Vec<u8>>;

/// A browser loads the page again only with this header, and an app can't send it.
fn refresh(answer: &Shown) -> Vec<&str> {
    all(answer, "refresh")
}

async fn assert_loads_again(tab: &Tab, path: &str, what: &str) {
    let answer = tab.get(path).await;
    assert_eq!(tab.stage.ours(&answer), AGAIN, "{what}");
    // No address in it, so it is the same page again.
    assert_eq!(refresh(&answer), ["2"], "{what}");
}

async fn assert_stays(tab: &Tab, path: &str, what: &str) {
    let answer = tab.get(path).await;
    assert_eq!(tab.stage.ours(&answer), NO_MORE, "{what}");
    assert!(refresh(&answer).is_empty(), "{what}");
}

/// The page of the class app when it hears "refused".
fn refused() -> Page {
    html(403, "The data service refused this request.")
}

fn moves_on(to: &str) -> Page {
    let mut page = html(303, "");
    page.headers.push(("location".to_owned(), to.to_owned()));
    page
}

/// Whatever the app makes of it, as long as it is no page that somebody can use.
#[test]
fn a_view_whose_data_took_too_long_shows_our_page_and_loads_again_once() {
    let why = || "a planned failure".to_owned();
    let plans = [
        ("refused", Plan::Page(refused())),
        ("400", Plan::Page(html(400, ""))),
        ("500", Plan::Page(html(500, ""))),
        ("502", Plan::Page(html(502, "Page unavailable"))),
        ("a bad redirect", Plan::Page(moves_on("https://evil.test/"))),
        ("no answer", Plan::Fails(DialError::NoAnswer { why: why() })),
        ("too large", Plan::Fails(DialError::TooLarge)),
        ("never", Plan::Never),
    ];
    play(async {
        for (what, plan) in plans {
            let stage = Stage::new().await;
            stage.moves_to(ANA, "steps").await;
            let tab = stage.opens(ANA, Show::Current).await;
            stage.watch.plan("/homework", plan);
            stage.watch.data_takes_too_long(true);
            assert_loads_again(&tab, "/homework", what).await;
            // The repeat, and then somebody who tries by hand.
            assert_stays(&tab, "/homework", what).await;
            assert_stays(&tab, "/homework", what).await;
            // Each time the app was asked once.
            assert_eq!(stage.watch.sent().len(), 3, "{what}");
            stage.watch.assert_clean();
        }
    });
}

#[test]
fn the_repeat_shows_the_page_when_the_stall_is_over() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        for _ in 0..2 {
            stage.watch.plan("/", Plan::Page(refused()));
            stage.watch.data_takes_too_long(true);
            assert_loads_again(&tab, "/", "the first look").await;
            // The view has shown a page of the app since, so a later stall gets its own repeat.
            stage.watch.plan("/", Plan::Page(html(200, "homework")));
            stage.watch.data_takes_too_long(false);
            assert_eq!(tab.shows("/").await, "homework");
        }
        stage.watch.assert_clean();
    });
}

/// It could do without that data, or it went on to another page.
#[test]
fn an_app_that_copes_with_it_is_shown() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.data_takes_too_long(true);
        for page in [html(200, "without the news"), moves_on("/start")] {
            stage.watch.plan("/", Plan::Page(page.clone()));
            let answer = tab.get("/").await;
            assert_eq!(answer.status(), page.status);
            assert_eq!(*answer.body(), page.body);
            assert!(refresh(&answer).is_empty());
        }
        stage.watch.assert_clean();
    });
}

/// It fails, is slow, or says itself that its data took too long. We saw nothing of the kind.
#[test]
fn nothing_that_a_version_says_gets_a_repeat() {
    let mut says_so = html(503, "This is taking longer than usual");
    says_so
        .headers
        .push(("Refresh".to_owned(), "0; url=/again".to_owned()));
    let why = "it hung up".to_owned();
    let plans = [
        Plan::Page(says_so),
        Plan::Page(html(502, "")),
        Plan::Page(html(504, "")),
        Plan::Fails(DialError::NoAnswer { why }),
        Plan::Never,
    ];
    let failed = OurPage::Failed {
        offers_normal_app: true,
        typed: None,
    };
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        for plan in plans {
            stage.watch.plan("/", plan);
            let answer = tab.get("/").await;
            assert_eq!(stage.ours(&answer), failed);
            assert!(refresh(&answer).is_empty());
        }
        // Its own "refused" stays its own page too.
        stage.watch.plan("/", Plan::Page(refused()));
        let answer = tab.get("/").await;
        assert_eq!(answer.status(), 403);
        assert_eq!(text(&answer), text_of(&refused()));
    });
}

fn text_of(page: &Page) -> String {
    String::from_utf8(page.body.clone()).unwrap()
}

/// We never send a save again, so nothing about a save loads again either.
#[test]
fn a_save_never_loads_again() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        stage.watch.data_takes_too_long(true);
        let unknown = OurPage::SaveUnknown {
            typed: hello().unwrap(),
        };
        for (status, saves) in [
            (403, Saves::Known),
            (500, Saves::Known),
            (403, Saves::Uncertain),
        ] {
            stage.watch.plan("/send", Plan::Page(html(status, "no")));
            stage.watch.saves_are(saves);
            let answer = tab.post("/send", &body).await;
            assert!(refresh(&answer).is_empty());
            if status == 403 && saves == Saves::Known {
                // The app knows that nothing was saved, and says so.
                assert_eq!(
                    (answer.status().as_u16(), text(&answer)),
                    (403, "no".into())
                );
            } else {
                assert_eq!(stage.ours(&answer), unknown);
            }
        }
        // A form that we give back was not sent, and must stand still: the typed text is in it.
        let old = format!("_form_id={}&text=hello", "0".repeat(32));
        let answer = tab.post("/send", &old).await;
        let given_back = OurPage::GivenBack {
            why: GivenBack::FormOver,
            typed: hello().unwrap(),
        };
        assert_eq!(stage.ours(&answer), given_back);
        assert!(refresh(&answer).is_empty());

        // The save has used up nothing of the view.
        stage.watch.saves_are(Saves::Known);
        stage.watch.plan("/", Plan::Page(refused()));
        assert_loads_again(&tab, "/", "after the saves").await;
        stage.watch.assert_clean();
    });
}

/// The count is with the view, not with an address, a cookie or the page.
#[test]
fn a_hostile_version_gets_no_second_repeat() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.data_takes_too_long(true);
        let mut wants_more = refused();
        for (name, value) in [("Set-Cookie", "again=0"), ("Refresh", "0")] {
            let header = (name.to_owned(), value.to_owned());
            wants_more.headers.push(header);
        }
        for path in ["/", "/?again=0", "/other", "/last"] {
            stage.watch.plan(path, Plan::Page(wants_more.clone()));
        }
        stage.watch.plan("/on", Plan::Page(moves_on("/other")));
        assert_loads_again(&tab, "/", "the first").await;
        for path in ["/?again=0", "/other", "/"] {
            assert_stays(&tab, path, path).await;
        }
        // The browser goes from address to address, and that is no page of the app.
        for slow in [true, false] {
            stage.watch.data_takes_too_long(slow);
            assert_eq!(tab.get("/on").await.status(), 303);
            stage.watch.data_takes_too_long(true);
            assert_stays(&tab, "/last", "after a redirect").await;
        }
        stage.watch.assert_clean();
    });
}

/// A picture can't load the page again, and a script could ask for good ones all the time.
#[test]
fn only_the_page_itself_loads_again_and_counts() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/slow", Plan::Page(refused()));
        let part = async |path: &str, kind: &str| {
            let mut request = tab.page(path);
            let headers = request.headers_mut();
            headers.insert("sec-fetch-dest", kind.parse().unwrap());
            stage.ask(request).await
        };
        let kinds = ["image", "style", "script", "font", "empty"];
        stage.watch.data_takes_too_long(true);
        for kind in kinds {
            let answer = part("/slow", kind).await;
            assert_eq!(stage.ours(&answer), NO_MORE, "{kind}");
            assert!(refresh(&answer).is_empty(), "{kind}");
        }
        assert_loads_again(&tab, "/slow", "the parts used up nothing").await;
        stage.watch.data_takes_too_long(false);
        for kind in kinds {
            assert_eq!(part("/good", kind).await.status(), 200, "{kind}");
        }
        stage.watch.data_takes_too_long(true);
        assert_stays(&tab, "/slow", "the parts gave nothing back").await;
        stage.watch.assert_clean();
    });
}

/// Old browsers don't say what a request is for. Then it is taken for the page.
#[test]
fn a_browser_that_says_nothing_gets_the_repeat_too() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/", Plan::Page(refused()));
        stage.watch.data_takes_too_long(true);
        let mut request = tab.page("/");
        request.headers_mut().remove("sec-fetch-dest");
        let answer = stage.ask(request).await;
        assert_eq!(stage.ours(&answer), AGAIN);
        assert_eq!(refresh(&answer), ["2"]);
    });
}

#[test]
fn each_view_has_a_repeat_of_its_own() {
    play(async {
        let stage = Stage::new().await;
        stage.watch.plan("/", Plan::Page(refused()));
        let ana = stage.opens(ANA, Show::Current).await;
        let ben = stage.opens(BEN, Show::Current).await;
        stage.watch.data_takes_too_long(true);
        assert_loads_again(&ana, "/", "the first person").await;
        assert_loads_again(&ben, "/", "the second person").await;
        // "Open again" is a new view, and a person asked for it.
        let opened = stage.opens(ANA, Show::Current).await;
        assert_loads_again(&opened, "/", "a new view").await;
        assert_stays(&ana, "/", "the old view").await;
        stage.watch.assert_clean();
    });
}
