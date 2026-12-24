//! Which requests a check may cause: addresses, forms and redirects of a page that nobody trusts.

use crate::site::{Site, page, redirect, steps};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Does one step on the page `/assignments?class=7b`, which the check reaches through a redirect. It
/// gives the word for the step and what was asked then.
fn on_the_list(main: &str, step: Value) -> (String, Vec<String>) {
    let site = Site::new()
        .on("GET /start", redirect(302, "/assignments?class=7b"))
        .page("/assignments?class=7b", main);
    let steps_of_it = json!([{"open": "/start"}, {"expect_status": 200}, step]);
    let (mut words, site) = steps(site, steps_of_it);
    (words.remove(2), site.asked().split_off(2))
}

fn click(address: &str) -> (String, Vec<String>) {
    let address = address.replace('&', "&amp;").replace('"', "&quot;");
    let link = format!("<a href=\"{address}\">Open</a>");
    on_the_list(&link, json!({"follow": {"link": "Open"}}))
}

fn save(form: &str) -> (String, Vec<String>) {
    on_the_list(
        form,
        json!({"submit": {"form": {"label": "Save"}, "fields": []}}),
    )
}

fn asks(request: &str) -> (String, Vec<String>) {
    ("ok".to_owned(), vec![request.to_owned()])
}

fn refused() -> (String, Vec<String>) {
    ("request_failed".to_owned(), vec![])
}

/// An address on the page, and what a browser asks for. We encode more than a browser does, with the
/// same meaning.
const ADDRESSES: [(&str, &str); 8] = [
    (
        "/assignment?id=5&from=list",
        "GET /assignment?id=5&from=list",
    ),
    ("assignment?id=5", "GET /assignment?id=5"),
    ("?class=8a", "GET /assignments?class=8a"),
    ("", "GET /assignments?class=7b"),
    (" /assignment?id=5 ", "GET /assignment?id=5"),
    (
        "/pupils?name=Ana Mără",
        "GET /pupils?name=Ana%20M%C4%83r%C4%83",
    ),
    // In a query, a plus is a space.
    (
        "/pupils?name=Ana+M%C4%83r%C4%83",
        "GET /pupils?name=Ana%20M%C4%83r%C4%83",
    ),
    ("/a+b?at=10:00", "GET /a%2Bb?at=10%3A00"),
];

/// Addresses that lead out of the app, or that a server and we could read differently.
const REFUSED: [&str; 14] = [
    "http://other.test/a",
    "HTTPS://other.test/a",
    "//other.test/a",
    // For a browser, the next two are the same as the one before.
    "/\\other.test/a",
    "/\t/other.test/a",
    "/a\tb",
    "javascript:alert(1)",
    "mailto:ana@example.test",
    "./a",
    "../a",
    "/a/../manage",
    // The encoded question mark belongs to the path, so a server reads this as `/manage`.
    "/a%3F/../manage",
    "/a?q=100%",
    "/a?q=%00",
];

/// What a document may not hold, and a page may.
const FINE_ON_A_PAGE: [&str; 8] = [
    "",
    "a",
    "/a#item",
    "/a#",
    "/a b",
    "/Ana Mără",
    "/a\t",
    "/a\n",
];

const FORMS: [(&str, Option<&str>); 13] = [
    (
        "<form method=\"POST\" action=\"/a\"><button>Save</button></form>",
        Some("POST /a"),
    ),
    (
        "<form method=\"post\"><button>Save</button></form>",
        Some("POST /assignments?class=7b"),
    ),
    (
        "<form method=\"post\" action=\"\"><button>Save</button></form>",
        Some("POST /assignments?class=7b"),
    ),
    (
        "<form action=\"/a\"><button formmethod=\"post\" formaction=\"/b\">Save</button></form>",
        Some("POST /b"),
    ),
    ("<form action=\"/a\"><button>Save</button></form>", None),
    (
        "<form method=\"get\" action=\"/a\"><button>Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a\" enctype=\"multipart/form-data\"><button>Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a\" enctype=\"text/plain\"><button>Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a\"><button formmethod=\"get\">Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a\"><button formenctype=\"text/plain\">Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"//other.test/a\"><button>Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a%3F/../manage\"><button>Save</button></form>",
        None,
    ),
    (
        "<form method=\"post\" action=\"/a\"><button formaction=\"//other.test/a\">Save</button></form>",
        None,
    ),
];

/// A page that moves all its addresses with a `base`.
const MOVED: &str = r#"<!doctype html>
<html>
<head>
<base href="/other/">
</head>
<body>
<main>
<a href="/a">Open</a>
<form method="post" action="/a"><button>Save</button></form>
</main>
</body>
</html>"#;

#[test]
fn requests_stay_in_the_app() {
    for (address, request) in ADDRESSES {
        assert_eq!(click(address), asks(request), "{address:?}");
    }
    // Without a slash at its start, an address goes on from the folder of the page.
    let site = Site::new()
        .on("GET /week/51", redirect(302, "52"))
        .page("/week/52", "");
    let (words, _) = steps(site, json!([{"open": "/week/51"}, {"expect_status": 200}]));
    assert_eq!(words, ["ok", "ok"]);
    for address in REFUSED {
        assert_eq!(click(address), refused(), "{address:?}");
        for status in [301, 302, 303, 307, 308] {
            let site = Site::new().on("GET /start", redirect(status, address));
            let (words, site) = steps(site, json!([{"open": "/start"}, {"expect_status": 200}]));
            assert_eq!(words, ["request_failed", "-"], "{status} to {address:?}");
            assert_eq!(site.asked(), ["GET /start"]);
        }
    }
    let examples =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/route-examples.json");
    let examples: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(examples).unwrap()).unwrap();
    assert!(!examples.is_empty());
    for example in examples {
        let path = example["path"].as_str().unwrap();
        if example["valid"] == true {
            assert_eq!(click(path), asks(&format!("GET {path}")), "{path:?}");
        } else if !FINE_ON_A_PAGE.contains(&path) {
            assert_eq!(click(path), refused(), "{path:?}");
        }
    }
    for (form, request) in FORMS {
        let expected = request.map_or_else(refused, asks);
        assert_eq!(save(form), expected, "{form}");
    }
    for step in [
        json!({"follow": {"link": "Open"}}),
        json!({"submit": {"form": {"label": "Save"}, "fields": []}}),
    ] {
        let site = Site::new().on("GET /", page(200, MOVED));
        let (words, site) = steps(site, json!([{"open": "/"}, {"expect_status": 200}, step]));
        assert_eq!(words, ["ok", "ok", "request_failed"], "{step}");
        assert_eq!(site.asked(), ["GET /"]);
    }
}

/// `/1` leads to `/2`, and so on. At the end is a page that only teachers may see.
fn chain(statuses: &[u16]) -> Site {
    let mut site = Site::new();
    for (number, status) in (1..).zip(statuses) {
        let next = redirect(*status, &format!("/{}", number + 1));
        site = site.on(&format!("GET /{number}"), next);
    }
    let end = format!("GET /{}", statuses.len() + 1);
    site.on(&end, page(403, "<main>For teachers</main>"))
}

#[test]
fn redirects_end() {
    let open = json!([{"open": "/1"}, {"expect_status": 403}]);
    let (words, site) = steps(chain(&[301, 302, 303, 307, 308]), open.clone());
    assert_eq!(words, ["ok", "ok"]);
    assert_eq!(site.asked().len(), 6);
    let (words, site) = steps(chain(&[302; 6]), open.clone());
    assert_eq!(words, ["request_failed", "-"]);
    assert_eq!(site.asked().len(), 6);

    let circle = Site::new()
        .on("GET /1", redirect(302, "/2"))
        .on("GET /2", redirect(302, "/1"));
    let (words, site) = steps(circle, open);
    assert_eq!(words, ["request_failed", "-"]);
    assert_eq!(site.asked().len(), 6);

    // The first redirect after a form counts too.
    let form = "<form method=\"post\" action=\"/a\"><button>Save</button></form>";
    for (more, expected) in [(4, ["ok", "ok", "ok"]), (5, ["ok", "request_failed", "-"])] {
        let site = chain(&vec![302; more]).page("/", form);
        let submit = json!({"submit": {"form": {"label": "Save"}, "fields": []}});
        let site = site.on("POST /a", redirect(303, "/1"));
        let (words, _) = steps(site, json!([{"open": "/"}, submit, {"expect_status": 403}]));
        assert_eq!(words, expected, "{more} more");
    }

    // The name of a header can be written in any way.
    let mut answer = redirect(302, "/2").unwrap();
    answer.headers[0].0 = "Location".to_owned();
    let (words, _) = steps(
        chain(&[]).on("GET /0", Ok(answer)),
        json!([{"open": "/0"}, {"expect_status": 404}]),
    );
    assert_eq!(words, ["ok", "ok"]);

    // Without an address, a redirect is a page like any other.
    let moved = Site::new().on("GET /1", page(302, "<main>It moved</main>"));
    let text = json!({"expect_text": {"target": {"page": true}, "contains": "It moved"}});
    let (words, _) = steps(moved, json!([{"open": "/1"}, {"expect_status": 302}, text]));
    assert_eq!(words, ["ok", "ok", "ok"]);
}

#[test]
fn an_address_ends_at_its_hash() {
    for (address, request) in [
        ("/assignments#assignment-5", "GET /assignments"),
        ("?class=8a#assignment-5", "GET /assignments?class=8a"),
        ("#main", "GET /assignments?class=7b"),
        ("/a#/../b", "GET /a"),
    ] {
        assert_eq!(click(address), asks(request), "{address}");
    }
    let form = "<form method=\"post\" action=\"/a#assignment-5\"><button>Save</button></form>";
    assert_eq!(save(form), asks("POST /a"));
    let site = Site::new().on("GET /1", redirect(302, "/assignments#assignment-5"));
    let site = site.page("/assignments", "");
    let (words, site) = steps(site, json!([{"open": "/1"}, {"expect_status": 200}]));
    assert_eq!(words, ["ok", "ok"]);
    assert_eq!(site.asked(), ["GET /1", "GET /assignments"]);
}
