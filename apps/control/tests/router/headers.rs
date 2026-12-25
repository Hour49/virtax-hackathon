//! What goes through between the browser and the app, and what we add (spec 03, "Browser
//! protection").

use crate::stage::{ANA, BEN, OURS, Plan, Stage, all, enter, hello, html, play, text};
use control::router::{OurPage, Show};
use http::Response;
use std::collections::BTreeMap;
use yours_core::ports::guest::Page;

/// Every header that may leave the router, and `set-cookie` on the way into a view.
const KNOWN: [&str; 8] = [
    "cache-control",
    "connection-allowlist",
    "content-length",
    "content-security-policy",
    "content-type",
    "location",
    "referrer-policy",
    "x-content-type-options",
];

/// Of every answer of the router, also of our own pages and redirects. `Stage::ask` calls it.
pub fn assert_protected(answer: &Response<Vec<u8>>) {
    let only = |name: &str| {
        let values = all(answer, name);
        assert_eq!(values.len(), 1, "{name}: {values:?}");
        values[0].to_lowercase()
    };
    assert_eq!(only("x-content-type-options"), "nosniff");
    assert_eq!(only("referrer-policy"), "same-origin");
    assert_eq!(only("cache-control"), "no-store");
    let allowlist: String = only("connection-allowlist").replace(' ', "");
    assert_eq!(allowlist, "(response-origin);redirects=allow");
    assert_safe_policy(&only("content-security-policy"));
    for name in answer.headers().keys() {
        let is_cookie = name == "set-cookie" && answer.status() == 303;
        // Only two pages of ours load themselves again, slow data and a machine that starts. The header names no address.
        let is_again = name == "refresh"
            && answer.status() == 503
            && text(answer).starts_with(OURS)
            && ["2", "5"].contains(&all(answer, "refresh").join(" ").as_str());
        let is_known = is_cookie || is_again || KNOWN.contains(&name.as_str());
        assert!(is_known, "{name}");
    }
}

fn directives(policy: &str) -> BTreeMap<String, Vec<String>> {
    // A comma would begin a second policy, and browsers read headers that way.
    assert!(!policy.contains(','), "{policy}");
    let mut found = BTreeMap::new();
    for part in policy.split(';').filter(|part| !part.trim().is_empty()) {
        let mut words = part.split_whitespace().map(str::to_owned);
        let name = words.next().unwrap();
        // Browsers ignore the second one.
        let before = found.insert(name.clone(), words.collect());
        assert!(before.is_none(), "{name} is there twice");
    }
    found
}

/// Nothing from another address, and nothing that a default does not cover is forgotten.
fn assert_safe_policy(policy: &str) {
    let directives = directives(policy);
    for (name, sources) in &directives {
        let is_ours = |source: &String| {
            let words = ["'self'", "'none'", "'unsafe-inline'"];
            words.contains(&source.as_str())
        };
        let fine = match name.as_str() {
            // Our two outer pages and nobody else. A view that we know names only its own.
            "frame-ancestors" => {
                let ours = ["https://app.yours.test", "https://try.yours.test"];
                !sources.is_empty() && sources.iter().all(|one| ours.contains(&one.as_str()))
            }
            _ => !sources.is_empty() && sources.iter().all(is_ours),
        };
        assert!(fine, "{name} {sources:?}");
    }
    for name in ["default-src", "form-action", "base-uri", "frame-ancestors"] {
        assert!(directives.contains_key(name), "no {name} in {policy}");
    }
    // The class app has no scripts, so whatever runs there came from what somebody typed.
    assert_eq!(directives["script-src"], ["'none'"]);
    // Service workers would stay, and a page of a version opens nothing inside itself.
    for name in ["worker-src", "frame-src", "object-src"] {
        let sources = directives.get(name).unwrap();
        assert_eq!(*sources, ["'none'"], "{name}");
    }
}

pub fn ancestors(answer: &Response<Vec<u8>>) -> String {
    let policy = all(answer, "content-security-policy")[0];
    directives(policy)["frame-ancestors"].join(" ")
}

/// Only for an app that says so, and then also what is written into its pages.
#[test]
fn an_app_with_scripts_gets_its_own_and_no_others() {
    play(async {
        let mut stage = Stage::new().await;
        stage
            .restart_with(|settings, _| settings.app_has_scripts = true)
            .await;
        let key = stage.signs_in(ANA, "the session of Ana").await;
        let view = stage.router.view(&key, Show::Current).await.unwrap();
        let answer = stage.router.answer(enter(&view)).await;
        let policy = all(&answer, "content-security-policy")[0];
        let directives = directives(policy);
        assert_eq!(directives["script-src"], ["'self'", "'unsafe-inline'"]);
        assert_eq!(directives["worker-src"], ["'none'"]);
    });
}

/// Only our own page can show a view: `app`, or `try` for a trial. Also our pages inside the frame.
#[test]
fn only_our_page_can_put_a_view_into_a_frame() {
    play(async {
        let stage = Stage::new().await;
        let epoch = stage.tries(ANA, "steps").await;
        let app = stage.opens(ANA, Show::Current).await;
        let trial = stage.opens(ANA, Show::Trial).await;
        assert_eq!(ancestors(&app.get("/").await), "https://app.yours.test");
        assert_eq!(ancestors(&trial.get("/").await), "https://try.yours.test");
        let no = yours_core::ports::live::AccessChange::EndTrial { epoch };
        stage.change(ANA, no).await;
        let over = trial.get("/").await;
        assert_eq!(stage.ours(&over), OurPage::Moved);
        assert_eq!(ancestors(&over), "https://try.yours.test");
        let view = stage.view(BEN, Show::Current).await.unwrap();
        let entry = stage.ask(enter(&view)).await;
        assert_eq!(ancestors(&entry), "https://app.yours.test");
    });
}

/// The watch refuses every header to the app that is not on the list. Here is what goes through.
#[test]
fn the_app_gets_the_headers_on_the_list_and_no_others() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let mut request = tab.page("/");
        for (name, value) in [
            ("accept", "text/html"),
            ("accept-language", "ro"),
            ("user-agent", "a browser"),
            ("referer", "https://app.yours.test/"),
            ("x-app-pass", "pass-1"),
            ("x-app-form-id", "00000000000000000000000000000001"),
            ("x-app-step", "1"),
            ("x-app-person", BEN),
            ("x-virtax-machine", "machine-1"),
            ("forwarded", "for=10.0.0.1"),
            ("x-forwarded-for", "10.0.0.1"),
            ("connection", "keep-alive, x-app-pass"),
            ("upgrade", "websocket"),
            ("if-none-match", "\"1\""),
            ("range", "bytes=0-1"),
            ("expect", "100-continue"),
        ] {
            request.headers_mut().insert(name, value.parse().unwrap());
        }
        assert_eq!(stage.ask(request).await.status(), 200);
        let sent = stage.last_sent();
        assert_eq!(sent.header("accept"), Some("text/html"));
        assert_eq!(sent.header("accept-language"), Some("ro"));
        assert_ne!(
            sent.header("x-app-form-id"),
            Some("00000000000000000000000000000001")
        );
        let form = tab.form().await;
        tab.post("/", &format!("_form_id={form}")).await;
        let sent = stage.last_sent();
        let kind = sent.header("content-type");
        assert_eq!(kind, Some("application/x-www-form-urlencoded"));
        stage.watch.assert_clean();
    });
}

/// `assert_protected` looks at the answer: ours are there once, and nothing else is.
#[test]
fn the_browser_gets_none_of_the_apps_dangerous_headers() {
    let headers = [
        ("Content-Type", "text/html; charset=utf-8"),
        ("Set-Cookie", "a=1"),
        ("set-cookie", "__Host-view=stolen; Path=/; Secure"),
        ("Refresh", "0; url=https://evil.test/"),
        ("Link", "<https://evil.test/>; rel=preconnect"),
        ("Alt-Svc", "h3=\"evil.test:443\""),
        ("Report-To", "{}"),
        ("Reporting-Endpoints", "a=\"https://evil.test/\""),
        ("NEL", "{}"),
        ("Content-Security-Policy", "default-src *"),
        ("Content-Security-Policy-Report-Only", "default-src *"),
        ("Connection-Allowlist", "(\"*://*:*/*\")"),
        ("Referrer-Policy", "unsafe-url"),
        ("X-Content-Type-Options", "sniff"),
        ("Cache-Control", "public, max-age=31536000"),
        ("Clear-Site-Data", "\"*\""),
        ("Service-Worker-Allowed", "/"),
        ("Access-Control-Allow-Origin", "*"),
        ("Transfer-Encoding", "chunked"),
        ("Content-Length", "3"),
        ("X-App-Pass", "pass-1"),
        ("Location", "/next"),
    ];
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        for status in [200, 303, 404] {
            let mut page = html(status, "hello");
            let headers = headers.iter();
            page.headers = headers
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            stage.watch.plan("/bad", Plan::Page(page));
            let save = format!("_form_id={form}");
            for answer in [tab.get("/bad").await, tab.post("/bad", &save).await] {
                assert_eq!(answer.status(), status);
                assert_eq!(text(&answer), "hello");
                assert!(all(&answer, "set-cookie").is_empty());
                let kind = all(&answer, "content-type");
                assert_eq!(kind, ["text/html; charset=utf-8"]);
                let length = all(&answer, "content-length");
                assert!(length.is_empty() || length == ["5"], "{length:?}");
            }
        }
        stage.watch.assert_clean();
    });
}

fn redirect(places: &[&str]) -> Page {
    let mut page = html(303, "");
    let places = places.iter();
    let places = places.map(|place| ("Location".to_owned(), (*place).to_owned()));
    page.headers.extend(places);
    page
}

#[test]
fn a_redirect_stays_on_the_same_address() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let address = tab.view.address.clone();
        let form = tab.form().await;
        let save = format!("_form_id={form}");
        let own = format!("https://{address}");
        let fine = [
            ("/steps?done=1#top".to_owned(), "/steps?done=1#top"),
            (format!("{own}/steps?x=//y"), "/steps?x=//y"),
            (own.clone(), "/"),
            // The only name that an app has for itself.
            ("http://localhost/steps?x=1".to_owned(), "/steps?x=1"),
            ("http://localhost".to_owned(), "/"),
        ];
        for (place, path) in &fine {
            stage.watch.plan("/go", Plan::Page(redirect(&[place])));
            for answer in [tab.get("/go").await, tab.post("/go", &save).await] {
                assert_eq!(answer.status(), 303);
                let places = all(&answer, "location");
                assert_eq!(places.len(), 1);
                let place = places[0].strip_prefix(&own).unwrap_or(places[0]);
                let place = if place.is_empty() { "/" } else { place };
                assert_eq!(place, *path);
            }
        }
        stage.watch.assert_clean();
    });
}

/// Browsers read `\` as `/`, and drop tabs and line ends.
#[test]
fn a_redirect_to_anywhere_else_is_not_passed_on() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let address = tab.view.address.clone();
        let form = tab.form().await;
        let save = format!("_form_id={form}&text=hello");
        let single = [
            "https://evil.test/".to_owned(),
            "//evil.test/".to_owned(),
            "/\\evil.test/".to_owned(),
            "\\\\evil.test/".to_owned(),
            "\\/evil.test/".to_owned(),
            "/\t/evil.test/".to_owned(),
            "/\n/evil.test/".to_owned(),
            "\t//evil.test/".to_owned(),
            " //evil.test/".to_owned(),
            "https:/\\evil.test/".to_owned(),
            "https:evil.test".to_owned(),
            format!("http://{address}/"),
            format!("https://{address}:81/"),
            format!("https://{address}.evil.test/"),
            format!("https://{address}@evil.test/"),
            format!("https://evil.test\\@{address}/"),
            "https://localhost/".to_owned(),
            "http://localhost:8080/".to_owned(),
            "http://localhost.evil.test/".to_owned(),
            "http://localhost@evil.test/".to_owned(),
            "http://localhost//evil.test/".to_owned(),
            "http://localhost\\evil.test/".to_owned(),
            "//localhost/".to_owned(),
            "https://app.yours.test/".to_owned(),
            "https://manage.yours.test/".to_owned(),
            "javascript:alert(1)".to_owned(),
            "data:text/html,hello".to_owned(),
            String::new(),
        ];
        let mut plans: Vec<Vec<&str>> = single.iter().map(|one| vec![one.as_str()]).collect();
        plans.push(vec!["/fine", "https://evil.test/"]);
        plans.push(vec!["/fine", "/fine"]);
        plans.push(vec![]);
        let unknown = OurPage::SaveUnknown {
            typed: hello().unwrap(),
        };
        let failed = OurPage::Failed {
            offers_normal_app: true,
            typed: None,
        };
        for places in plans {
            stage.watch.plan("/go", Plan::Page(redirect(&places)));
            let answer = tab.get("/go").await;
            assert_eq!(answer.status(), 502, "{places:?}");
            assert!(all(&answer, "location").is_empty());
            assert_eq!(stage.ours(&answer), failed);
            let answer = tab.post("/go", &save).await;
            assert_eq!(stage.ours(&answer), unknown);
        }
        stage.watch.assert_clean();
    });
}
