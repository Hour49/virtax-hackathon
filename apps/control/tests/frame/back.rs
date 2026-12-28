//! "Back" in the browser. It loads our page anew, which has a new random address for the app, and gives the frame the address that it had
//! before. So our policy names earlier addresses, too. What real browsers do is in `evidence/browser/back.js`. Here is which addresses
//! are named, and what stands there. `Browser` compares the policy of every page of ours with the whole rule.

use crate::around::{Opened, closed_frame, enters};
use crate::browser::{APP, Browser, Ours, Shown, TRY, all, directives, header, split, text};
use crate::stage::{ANA, BEN, HOST, play};
use control::frame::{NORMAL_APP, Pages, SESSION_COOKIE, SIGN_OUT};
use control::router::OurPages;
use http::{HeaderValue, Request};
use std::sync::Arc;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_testkit::build::person;

/// Our three pages with the app in them, and what Ana sees there.
const PAGES: [(&str, &str, &str); 3] = [
    (APP, "/", "steps"),
    (APP, NORMAL_APP, "the main app of release-1"),
    (TRY, "/", "colours"),
];

/// Ana uses "steps" and tries "colours".
async fn school() -> Arc<Ours> {
    let ours = Ours::new().await;
    ours.stage.moves_to(ANA, "steps").await;
    ours.stage.tries(ANA, "colours").await;
    ours
}

/// The addresses of the app that the policy of this page names, in order.
fn named(page: &Shown) -> Vec<String> {
    let policy = directives(&page.policy);
    let all = of_the_app(&page.html, &policy["frame-src"]);
    let all = all.split(' ');
    all.map(|one| split(&format!("{one}/")).0).collect()
}

/// Without the last one, if it is the frame in which somebody points at a place (spec 12, part 2).
fn of_the_app(html: &str, named: &str) -> String {
    let point = all(html, "[data-point]", "data-point").pop();
    let rest = point.and_then(|point| named.strip_suffix(&format!(" {point}")));
    rest.unwrap_or(named).to_owned()
}

/// A person at another page of ours presses "back". The frame is at `before` then, and our page has made a new address for it.
async fn goes_back(browser: &mut Browser, host: &str, path: &str) -> (Shown, String) {
    let page = browser.open(host, path).await;
    let (new, _) = closed_frame(&page);
    (page, new)
}

/// And if the page is hostile and moves its frame there itself, with something in the address, only its own version hears it.
#[test]
fn after_back_the_app_is_there_again() {
    play(async {
        let ours = school().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        for (host, path, app) in PAGES {
            let before = enters(&ours, &ana.open(host, path).await).await;
            before.asks(&ours, "/").await;
            let own = ours.stage.last_sent().serves;
            let (page, new) = goes_back(&mut ana, host, path).await;
            assert_eq!(named(&page), [new, before.address.clone()]);
            let answer = before.asks(&ours, "/?with=data").await;
            assert_eq!(answer.into_body(), app.as_bytes(), "{host}{path}");
            let sent = ours.stage.last_sent();
            assert_eq!(sent.request.path, "/?with=data");
            assert_eq!(sent.serves, own);
        }
        ours.stage.watch.assert_clean();
    });
}

/// Each time, our page makes an address that its frame never asks for. Those must not push the right one out.
#[test]
fn however_often_somebody_goes_back_the_app_is_there() {
    play(async {
        let ours = school().await;
        let mut ana = ours.browser();
        let before = enters(&ours, &ana.signs_in(ANA).await).await;
        for _ in 0..20 {
            let (page, new) = goes_back(&mut ana, APP, "/").await;
            assert_eq!(named(&page), [new, before.address.clone()]);
        }
    });
}

#[test]
fn a_page_names_no_more_than_the_newest_eight() {
    play(async {
        let ours = school().await;
        let mut ana = ours.browser();
        let mut before = vec![];
        let mut page = ana.signs_in(ANA).await;
        for _ in 0..10 {
            before.insert(0, enters(&ours, &page).await.address);
            page = ana.open(APP, "/").await;
        }
        assert_eq!(named(&page)[1..], before[..8]);
    });
}

/// So no version can move its frame to the normal app or to a trial, and nobody finds an address of another browser.
#[test]
fn each_page_of_ours_in_each_browser_has_its_own_addresses() {
    play(async {
        let ours = school().await;
        let mut browsers = [ours.browser(), ours.browser()];
        let mut before = vec![];
        for (number, browser) in browsers.iter_mut().enumerate() {
            browser.signs_in(ANA).await;
            for (host, path, _) in PAGES {
                let frame = enters(&ours, &browser.open(host, path).await).await;
                before.push((number, host, path, frame.address));
            }
        }
        for (number, host, path, address) in before {
            let (page, new) = goes_back(&mut browsers[number], host, path).await;
            assert_eq!(named(&page), [new, address], "{number}: {host}{path}");
        }
    });
}

/// The computer slept, and the code was over when the frame asked for the first time. The browser comes back to this page of ours, too.
#[test]
fn a_frame_that_was_refused_is_named_as_well() {
    play(async {
        let ours = school().await;
        let mut ana = ours.browser();
        let (address, enter) = closed_frame(&ana.signs_in(ANA).await);
        ours.stage.clock.pass(3600);
        let request = Request::get(enter).header("host", &address);
        let answer = ours.stage.ask(request.body(vec![]).unwrap()).await;
        assert_eq!(answer.status(), 403);
        let (page, new) = goes_back(&mut ana, APP, "/").await;
        assert_eq!(named(&page), [new, address]);
    });
}

#[derive(Debug, Clone, Copy)]
enum Meanwhile {
    TheyUseAnotherVersion,
    TheyTryAnotherOne,
    TheAppWasUpdated,
    TheySignedInAgain,
    SomebodyElseSignedIn,
    OurProgramStartedAgain,
}

impl Meanwhile {
    const ALL: [Self; 6] = [
        Self::TheyUseAnotherVersion,
        Self::TheyTryAnotherOne,
        Self::TheAppWasUpdated,
        Self::TheySignedInAgain,
        Self::SomebodyElseSignedIn,
        Self::OurProgramStartedAgain,
    ];

    async fn happens(self, browser: &mut Browser) {
        let stage = browser.ours.stage.clone();
        match self {
            Self::TheyUseAnotherVersion => {
                stage.moves_to(ANA, "colours").await;
            }
            Self::TheyTryAnotherOne => {
                let access = stage.live.access(&World::Live, &person(ANA)).await;
                let epoch = access.unwrap().unwrap().last_epoch();
                stage.change(ANA, AccessChange::EndTrial { epoch }).await;
                stage.adds("notes", "release-1").await;
                stage.tries(ANA, "notes").await;
            }
            Self::TheAppWasUpdated => stage.updates().await,
            Self::TheySignedInAgain | Self::SomebodyElseSignedIn => {
                browser.submits("/", SIGN_OUT, &[]).await;
                let is_ana = matches!(self, Self::TheySignedInAgain);
                browser.signs_in(if is_ana { ANA } else { BEN }).await;
            }
            Self::OurProgramStartedAgain => {
                let mut stage = stage;
                stage.restart().await;
                browser.ours = Ours::around(stage, |_| {}, |_, _| None);
                // The made-up random numbers begin again, too. Somebody else uses up those that this browser's cookies have.
                for _ in 0..50 {
                    browser.ours.browser().open(APP, "/").await;
                }
            }
        }
    }

    /// Whoever is at `try` now has something to try.
    fn has_a_trial(self) -> bool {
        match self {
            Self::TheyTryAnotherOne | Self::TheySignedInAgain | Self::OurProgramStartedAgain => {
                true
            }
            Self::TheyUseAnotherVersion | Self::TheAppWasUpdated | Self::SomebodyElseSignedIn => {
                false
            }
        }
    }
}

/// The page says how to go on, and no machine hears of the request, whatever a hostile page has put into its address.
async fn a_page_of_ours_stands_at(ours: &Arc<Ours>, before: &Opened, about: &str) {
    let machines = ours.stage.watch.leases();
    let shown = before.asks(ours, "/?with=data").await;
    let shown = Pages.html(&ours.stage.ours(&shown));
    let shown = text(&String::from_utf8(shown).unwrap());
    let way_on = "Press \"Open again\" above.";
    assert!(shown.contains(way_on), "{about}: {shown}");
    assert_eq!(ours.stage.watch.leases(), machines, "{about}");
    ours.stage.watch.assert_clean();
}

/// Never an empty frame, and never an old app or the one of somebody else.
#[test]
fn at_an_address_that_is_over_stands_a_page_of_ours() {
    play(async {
        for meanwhile in Meanwhile::ALL {
            for (host, path, _) in PAGES {
                if matches!(meanwhile, Meanwhile::TheyTryAnotherOne) && host == APP {
                    continue; // Their own app goes on as it was.
                }
                let about = format!("{meanwhile:?}, {host}{path}");
                let mut browser = school().await.browser();
                browser.signs_in(ANA).await;
                let before = browser.open(host, path).await;
                let before = enters(&browser.ours, &before).await;
                meanwhile.happens(&mut browser).await;

                let page = browser.open(host, path).await;
                // Without a trial, `try` has a page that leads to the app, and no frame.
                assert_eq!(page.has_frame(), host == APP || meanwhile.has_a_trial());
                if page.has_frame() {
                    assert!(named(&page).contains(&before.address), "{about}");
                }
                a_page_of_ours_stands_at(&browser.ours, &before, &about).await;
            }
        }
    });
}

/// Two tabs show the list of people, and our server is slow for a moment. Somebody picks Ana in one tab, and Ben in the other before the
/// first answer is there. So the second request has no session that it could end, and Ana's goes on. But this browser is Ben's now.
#[test]
fn below_the_name_of_one_person_never_stands_the_app_of_another() {
    play(async {
        for path in ["/", NORMAL_APP] {
            let ours = school().await;
            let mut browser = ours.browser();
            browser.signs_in(ANA).await;
            let before = enters(&ours, &browser.open(APP, path).await).await;
            let jar = browser.cookies.get_mut(APP).unwrap();
            let session = Secret::new(jar.remove(SESSION_COOKIE).unwrap());
            browser.signs_in(BEN).await;
            let now = ours.stage.clock.now();
            let session = ours.stage.live.session(&session, now).await.unwrap();
            assert_eq!(session.unwrap().person, person(ANA));

            let page = browser.open(APP, path).await;
            assert!(page.text().contains("Dorian O'Vale"), "{}", page.text());
            assert!(named(&page).contains(&before.address), "{path}");
            a_page_of_ours_stands_at(&ours, &before, path).await;
        }
    });
}

/// The browser keeps the list, and whoever sits there can write anything into it. Only whole random names under our own host count.
#[test]
fn whatever_the_cookie_says_only_addresses_of_ours_are_named() {
    play(async {
        let ours = school().await;
        let mut ana = ours.browser();
        let before = enters(&ours, &ana.signs_in(ANA).await).await;
        let label = before.address.split('.').next().unwrap();
        let mut jar = ana.cookies[APP].iter();
        let (name, _) = jar.find(|(_, value)| *value == label).unwrap();
        let session = &ana.cookies[APP][SESSION_COOKIE];
        let other = "0123456789abcdef".repeat(2);
        let (short, long) = (&other[1..], format!("{other}0"));
        let capital = other.to_uppercase();
        let eight = [other.as_str(); 8];
        let cases: Vec<(String, Vec<&str>)> = vec![
            (String::new(), vec![]),
            (label.to_owned(), vec![label]),
            // Not known, as after a restart.
            (format!("{other}.{label}"), vec![&other, label]),
            (format!("{short}.{long}.{capital}.{other}"), vec![&other]),
            (format!("evil.test.*.'unsafe-inline'.{other}"), vec![&other]),
            (format!("{other} https://evil.test"), vec![]),
            (format!("{other},{other}"), vec![]),
            (format!("{other}; frame-src *"), vec![&other]),
            (format!("{}.{}", "g".repeat(32), "é".repeat(16)), vec![]),
            (vec![other.as_str(); 900].join("."), eight.to_vec()),
            // Two of them, so nobody knows which one is ours.
            (format!("{other}; {name}={other}"), vec![]),
        ];
        let policy = async |value: &[u8]| {
            let mut request = ana.get(APP, "/");
            let start = format!("{SESSION_COOKIE}={session}; {name}=");
            let cookie = HeaderValue::from_bytes(&[start.as_bytes(), value].concat()).unwrap();
            request.headers_mut().insert("cookie", cookie);
            let answer = ours.frame.answer(request).await;
            let html = String::from_utf8_lossy(answer.body());
            let (new, _) = split(&all(&html, "iframe", "src")[0]);
            let policy = header(&answer, "content-security-policy");
            let named = &directives(&policy)["frame-src"];
            (new, of_the_app(&html, named))
        };
        for (value, labels) in cases {
            let (new, policy) = policy(value.as_bytes()).await;
            let mut right = vec![format!("https://{new}")];
            right.extend(labels.iter().map(|label| format!("https://{label}.{HOST}")));
            assert_eq!(policy, right.join(" "), "{value}");
        }
        let (new, policy) = policy(b"\xff\xfe").await;
        assert_eq!(policy, format!("https://{new}"));
    });
}
