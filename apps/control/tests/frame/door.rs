//! The address without a label, `localhost:8080` say. Everybody types it first, and the app is not there.

use crate::browser::{APP, Ours, all};
use crate::stage::{ANA, HOST, play};
use control::frame::{FORM_ID, SIGN_IN};
use http::Request;

#[test]
fn the_address_without_a_label_leads_to_the_app() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        let page = visitor.open(HOST, "/").await;
        assert_eq!((page.status, page.has_frame()), (200, false));
        assert_eq!(page.all("a", "href"), [format!("https://{APP}/")]);
        assert_eq!(page.all("h1", "id").len(), 1);
        // The name, what this is, and the link: whoever comes here has never heard of it.
        assert_eq!(
            page.text(),
            "Wishtree Apps that become yours A school app that everybody can change for themselves: write a wish, \
             try what comes out, and keep it if you like it. Open Wishtree"
        );
        assert!(page.html.contains("<title>Welcome · Wishtree</title>"));
        // It is a sign and no part of the app: it knows nobody, and leaves nothing behind.
        assert!(visitor.cookies.is_empty(), "{:?}", visitor.cookies);
        assert!(page.all("form, button, input", "name").is_empty());
        assert!(ours.stage.watch.leases().is_empty());
    });
}

#[test]
fn nothing_else_is_there() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        for path in ["/normal", "/_hand-over", "/sign-in", "/favicon.ico"] {
            // With her cookies too: a page there must not become a second place where she is signed in.
            let mut request = ana.get(HOST, path);
            let cookies = ana.get(APP, "/").headers()["cookie"].clone();
            request.headers_mut().insert("cookie", cookies);
            let page = ana.send(request).await;
            assert_eq!((page.status, page.has_frame()), (404, false), "{path}");
        }
        let form = ours.browser().open(APP, "/").await.form_id(SIGN_IN);
        let fields = [(FORM_ID, form.as_str()), ("person", ANA)];
        let mut other = ours.browser();
        for path in ["/", SIGN_IN] {
            let page = other.send(other.post(HOST, path, &fields)).await;
            assert_eq!(page.status, 404, "{path}");
            assert!(other.cookies.is_empty());
        }
    });
}

/// The link comes from the settings. Whoever sends another port in `Host` can't choose where it leads.
#[test]
fn the_link_does_not_repeat_what_the_browser_sent() {
    play(async {
        let ours = Ours::new().await;
        for host in ["yours.test:81", "YOURS.test"] {
            let request = Request::get("/").header("host", host);
            let answer = ours.frame.answer(request.body(vec![]).unwrap()).await;
            assert_eq!(answer.status(), 200, "{host}");
            let html = String::from_utf8(answer.into_body()).unwrap();
            assert_eq!(all(&html, "a", "href"), [format!("https://{APP}/")]);
        }
    });
}
