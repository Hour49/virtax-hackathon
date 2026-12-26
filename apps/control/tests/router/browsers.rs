//! What real browsers do that a made-up one forgets. A second reader found these with Chromium and
//! Firefox against the first build.

use crate::forms::given_back;
use crate::headers::ancestors;
use crate::stage::{ANA, Plan, Stage, Tab, all, hello, html, play, text};
use control::router::{GivenBack, OurPage, Show, Typed};
use http::{HeaderValue, Method, Request};
use yours_core::ports::live::LiveStore;

/// Our pages that belong to no known view can be shown by both of our outer pages.
const BOTH: &str = "https://app.yours.test https://try.yours.test";

/// What a browser sends as `Origin` with a form of an https page to the page's own address. From the
/// Fetch Standard, "append a request `Origin` header": only `no-referrer` hides it there.
/// https://fetch.spec.whatwg.org/#append-a-request-origin-header
const ORIGIN_IS_SENT: [(&str, bool); 8] = [
    ("no-referrer", false),
    ("no-referrer-when-downgrade", true),
    ("same-origin", true),
    ("origin", true),
    ("strict-origin", true),
    ("origin-when-cross-origin", true),
    ("strict-origin-when-cross-origin", true),
    ("unsafe-url", true),
];

/// The browser does what the policy of the page says that it shows. With each other policy, the test
/// shows what would happen to the save.
#[test]
fn a_browser_can_save_with_the_policy_that_we_send() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let page = tab.get("/").await;
        let ours = all(&page, "referrer-policy")[0];
        assert!(ORIGIN_IS_SENT.contains(&(ours, true)), "{ours}");
        let form = tab.form().await;
        for (policy, is_sent) in ORIGIN_IS_SENT {
            let mut save = tab.save("/steps", &format!("_form_id={form}&text=hello"));
            if !is_sent {
                let null = HeaderValue::from_static("null");
                save.headers_mut().insert("origin", null);
            }
            let answer = stage.ask(save).await;
            assert_eq!(answer.status() == 200, is_sent, "{policy}");
        }
        stage.watch.assert_clean();
    });
}

/// A hostile page can set cookies for the parent domain, and the browser sends them along to every
/// later address. Only `__Host-view` counts, and nobody else can set that one.
#[test]
fn cookies_of_somebody_else_change_nothing() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let ours = tab.cookie.clone().into_bytes();
        let foreign: [&[u8]; 7] = [
            "a=é".as_bytes(),
            b"\xff\xfe=\x80",
            b"no value",
            b"=",
            b"",
            b"a=\"; __Host-viewer=1",
            b"__host-view=other",
        ];
        for one in foreign {
            let before = [one, b"; ", &ours].concat();
            let after = [&ours, b"; ".as_slice(), one].concat();
            for cookies in [vec![before], vec![after], vec![one.to_vec(), ours.clone()]] {
                let mut request = tab.page("/");
                request.headers_mut().remove("cookie");
                for cookie in &cookies {
                    let cookie = HeaderValue::from_bytes(cookie).unwrap();
                    request.headers_mut().append("cookie", cookie);
                }
                let answer = stage.ask(request).await;
                assert_eq!(answer.status(), 200, "{cookies:?}");
            }
        }
        // Ours has to be there once, and whole.
        let twice = [&ours, b"; ".as_slice(), &ours].concat();
        let broken = [&ours, b"\xff".as_slice()].concat();
        for cookie in [twice, broken, b"a=1".to_vec()] {
            let mut request = tab.page("/");
            let cookie = HeaderValue::from_bytes(&cookie).unwrap();
            request.headers_mut().insert("cookie", cookie);
            assert_eq!(stage.ours(&stage.ask(request).await), OurPage::NotOpen);
        }
        stage.watch.assert_clean();
    });
}

fn form_over() -> OurPage {
    given_back(GivenBack::FormOver, &[("text", "hello")])
}

/// The view is gone, so nobody can check who it is. But the text came with this very request, and
/// goes back to where it came from.
#[test]
fn text_is_given_back_when_the_view_is_unknown() {
    play(async {
        let mut stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let save = || tab.save("/steps", &format!("_form_id={form}&text=hello"));
        stage.restart().await;
        let answer = stage.ask(save()).await;
        assert_eq!(stage.ours(&answer), form_over());
        assert_eq!(ancestors(&answer), BOTH);

        let refused = |change: fn(&mut Request<Vec<u8>>)| {
            let mut request = save();
            change(&mut request);
            request
        };
        let cases = [
            refused(|request| *request.method_mut() = Method::PUT),
            refused(|request| {
                request.headers_mut().remove("origin");
            }),
            refused(|request| {
                let null = HeaderValue::from_static("null");
                request.headers_mut().insert("origin", null);
            }),
            refused(|request| {
                let other = HeaderValue::from_static("https://other.yours.test");
                request.headers_mut().insert("origin", other);
            }),
            refused(|request| {
                let text = HeaderValue::from_static("text/plain");
                request.headers_mut().insert("content-type", text);
            }),
            // Whoever sends both can write both. Only our own addresses get an answer with text.
            refused(|request| {
                let headers = request.headers_mut();
                headers.insert("host", HeaderValue::from_static("evil.test"));
                headers.insert("origin", HeaderValue::from_static("https://evil.test"));
            }),
            tab.page("/steps"),
        ];
        for request in cases {
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::NotOpen);
            assert_eq!(ancestors(&answer), BOTH);
        }
        let mut large = save();
        large.body_mut().resize((1 << 20) + 1, b'x');
        assert_eq!(stage.ours(&stage.ask(large).await), OurPage::TooLarge);
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

#[test]
fn text_is_given_back_when_the_session_has_ended() {
    play(async {
        let stage = Stage::new().await;
        let key = stage.signs_in(ANA, "ends").await;
        let view = stage.router.view(&key, Show::Current).await.unwrap();
        let tab = stage.enter(view).await;
        let form = tab.form().await;
        let save = format!("_form_id={form}&text=hello");
        // Without our cookie nobody is known here.
        let mut stranger = tab.save("/steps", &save);
        stranger.headers_mut().remove("cookie");
        assert_eq!(stage.ours(&stage.ask(stranger).await), form_over());

        stage.live.end_session(&key).await.unwrap();
        let over = |typed| OurPage::SignedOut { typed };
        assert_eq!(stage.ours(&tab.post("/steps", &save).await), over(hello()));
        assert_eq!(stage.ours(&tab.get("/steps").await), over(None));
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

async fn get(tab: &Tab, part: Option<&str>) -> String {
    let mut request = tab.page("/part");
    request.headers_mut().remove("sec-fetch-dest");
    if let Some(part) = part {
        let part = part.parse().unwrap();
        request.headers_mut().insert("sec-fetch-dest", part);
    }
    assert_eq!(tab.stage.ask(request).await.status(), 200);
    let sent = tab.stage.last_sent();
    sent.header("x-app-form-id").unwrap().to_owned()
}

/// A page with a hundred pictures would otherwise push out the forms of the pages before it.
#[test]
fn the_parts_of_a_page_use_up_no_forms() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let post = |form: String| {
            let tab = tab.clone();
            async move { tab.post("/", &format!("_form_id={form}&text=hello")).await }
        };
        for part in [
            "style", "image", "script", "font", "audio", "video", "track", "manifest",
        ] {
            let mut last = String::new();
            for _ in 0..40 {
                last = get(&tab, Some(part)).await;
            }
            assert_eq!(stage.ours(&post(last).await), form_over(), "{part}");
        }
        assert_eq!(post(form).await.status(), 200);
        for page in [Some("iframe"), Some("empty"), Some("something new"), None] {
            let form = get(&tab, page).await;
            assert_eq!(post(form).await.status(), 200, "{page:?}");
        }
        stage.watch.assert_clean();
    });
}

/// Where a redirect from `/days/steps?day=1` goes. The browser takes out the dots itself, and cannot
/// leave the address with them.
#[test]
fn a_relative_redirect_stays_on_the_same_address() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let go = |place: &str| {
            let mut page = html(303, "");
            page.headers.push(("Location".into(), place.into()));
            stage.watch.plan("/days/steps?day=1", Plan::Page(page));
        };
        for (place, whole) in [
            ("done", "/days/done"),
            ("done?at=12:30#top", "/days/done?at=12:30#top"),
            ("./done", "/days/./done"),
            ("../done", "/days/../done"),
            ("..//evil.test/", "/days/..//evil.test/"),
            ("evil.test/", "/days/evil.test/"),
            ("?day=2", "/days/steps?day=2"),
            ("#top", "/days/steps?day=1#top"),
        ] {
            go(place);
            let save = format!("_form_id={form}");
            for answer in [
                tab.get("/days/steps?day=1").await,
                tab.post("/days/steps?day=1", &save).await,
            ] {
                assert_eq!(answer.status(), 303, "{place}: {}", text(&answer));
                assert_eq!(all(&answer, "location"), [whole]);
            }
        }
        for place in [
            "https:evil.test",
            "javascript:alert(1)",
            "evil+scheme:x",
            "done\\..",
            "\\\\evil.test",
            "do\tne",
            "do ne",
            "done\u{7f}",
        ] {
            go(place);
            let answer = tab.get("/days/steps?day=1").await;
            assert_eq!(answer.status(), 502, "{place}");
            assert!(all(&answer, "location").is_empty());
        }
        stage.watch.assert_clean();
    });
}

#[test]
fn what_a_person_typed_is_never_printed() {
    let typed = Typed(vec![("diary".into(), "a secret".into())]);
    let pages = [
        OurPage::SaveUnknown {
            typed: typed.clone(),
        },
        given_back(GivenBack::FormOver, &[("diary", "a secret")]),
        OurPage::Starting {
            typed: Some(typed.clone()),
        },
    ];
    let printed = format!("{typed:?} {pages:?}");
    assert!(!printed.contains("secret") && !printed.contains("diary"));
}

/// How a browser marks a request that a page of another site makes.
fn from_elsewhere(mut request: Request<Vec<u8>>, part: &str) -> Request<Vec<u8>> {
    let headers = request.headers_mut();
    headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
    headers.insert("sec-fetch-dest", part.parse().unwrap());
    request
}

/// On `localhost`, our outer page is another site than the app in its frame, so the cookie cannot say
/// `SameSite=Strict`. `Partitioned` keeps it to our outer page: what another site asks for comes without
/// it. That must cost nothing, or anyone could use up the places and forms of a person.
#[test]
fn a_request_of_another_site_costs_nothing() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let leases = stage.watch.leases().len();
        // More than a view has forms and a session has places.
        for number in 0..300 {
            let part = ["iframe", "document", "image", "empty"][number % 4];
            let mut request = from_elsewhere(tab.page("/"), part);
            request.headers_mut().remove("cookie");
            let answer = stage.ask(request).await;
            if part == "document" {
                // It learns nothing from that: a made-up address gets the same.
                assert_eq!(all(&answer, "location"), ["https://app.yours.test/"]);
            } else {
                assert_eq!(stage.ours(&answer), OurPage::NotOpen, "{part}");
            }
        }
        assert_eq!(stage.watch.leases().len(), leases);
        let answer = tab
            .post("/steps", &format!("_form_id={form}&text=hello"))
            .await;
        assert_eq!(answer.status(), 200, "{}", text(&answer));
        stage.watch.assert_clean();
    });
}

/// A browser that does not know `Partitioned` sends the cookie along. Then a save still needs our
/// origin, whatever else is right, and a page can be shown by nobody but us: `Stage::ask` looks at
/// `frame-ancestors` and that no header opens the answer to other origins.
#[test]
fn a_request_of_another_site_changes_nothing_even_with_the_cookie() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let body = format!("_form_id={form}&text=hello");
        let before = stage.watch.sent().len();
        for origin in [None, Some("null"), Some("https://evil.test")] {
            for part in ["iframe", "document", "empty"] {
                let mut save = from_elsewhere(tab.save("/steps", &body), part);
                save.headers_mut().remove("origin");
                if let Some(origin) = origin {
                    let origin = HeaderValue::from_static(origin);
                    save.headers_mut().insert("origin", origin);
                }
                let answer = stage.ask(save).await;
                // For a tab of its own the answer never depends on the cookie, so there it is the one of the door.
                let said = match part {
                    "document" => OurPage::NotOpen,
                    _ => OurPage::Refused,
                };
                assert_eq!(stage.ours(&answer), said, "{origin:?} {part}");
            }
        }
        assert_eq!(stage.watch.sent().len(), before);
        // A tab of its own is sent to our page, and no machine works for it.
        let tab_of_its_own = stage.ask(from_elsewhere(tab.page("/"), "document")).await;
        assert_eq!(
            all(&tab_of_its_own, "location"),
            ["https://app.yours.test/"]
        );
        assert_eq!(stage.watch.sent().len(), before);
        let answer = stage.ask(from_elsewhere(tab.page("/"), "iframe")).await;
        assert_eq!(ancestors(&answer), "https://app.yours.test");
        // The person's own save is still good.
        assert_eq!(tab.post("/steps", &body).await.status(), 200);
        stage.watch.assert_clean();
    });
}
