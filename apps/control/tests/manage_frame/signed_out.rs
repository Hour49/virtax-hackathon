//! A page of ours is still open, and its session has ended: somebody has signed out in another tab, or chosen
//! another person. A button on it then says so. It can't send the browser to `app`, because our own policy
//! stops a form there.

use crate::browser::{APP, Browser, MANAGE};
use crate::site::{PAGE, Stand, YES};
use crate::stage::{ANA, BEN, play};
use control::frame::{FORM_ID, SIGN_IN, SIGN_OUT};
use http::HeaderValue;

/// Ana's open page, after this happened in another tab. The text is the ID of its form.
async fn after(stand: &Stand, chooses: Option<&str>) -> (Browser, String) {
    let mut ana = stand.ours.browser();
    ana.signs_in(ANA).await;
    let form = ana.open(MANAGE, PAGE).await.form_id(YES);
    ana.submits("/", SIGN_OUT, &[]).await;
    if let Some(person) = chooses {
        ana.signs_in(person).await;
    }
    (ana, form)
}

#[test]
fn a_button_says_that_the_session_has_ended() {
    play(async {
        let stand = Stand::new().await;
        for chooses in [None, Some(BEN), Some(ANA)] {
            let (mut ana, form) = after(&stand, chooses).await;
            let page = ana.send(ana.post(MANAGE, YES, &[(FORM_ID, &form)])).await;
            assert_eq!((page.status, page.host.as_str()), (403, MANAGE));
            let text = page.text();
            for part in ["not signed in here any more", "Nothing was changed"] {
                assert!(text.contains(part), "{text}");
            }
            assert_eq!(stand.done(), 0);
            // A link may go where a form may not: to the sign-in, or to whoever is signed in now.
            assert_eq!(page.all("a", "href"), ["/"]);
            let next = ana.open(MANAGE, "/").await;
            match chooses {
                None => drop(next.form_id(SIGN_IN)),
                Some(_) => assert_eq!(ana.person(MANAGE).await.as_deref(), chooses),
            }
        }
    });
}

/// Whatever the button is for: nobody asks for the path before.
#[test]
fn it_is_so_for_every_button_on_manage() {
    play(async {
        let stand = Stand::new().await;
        let (mut ana, form) = after(&stand, None).await;
        for path in ["/wish", "/trial/yes", "/trial/no", "/use", "/updates/stop"] {
            let page = ana.send(ana.post(MANAGE, path, &[(FORM_ID, &form)])).await;
            assert_eq!((page.status, page.host.as_str()), (403, MANAGE), "{path}");
            assert!(page.text().contains("not signed in"), "{}", page.text());
        }
        assert_eq!(stand.done(), 0);
    });
}

/// Only our own form has our policy, so only that one needs the page. Everything else goes on to `app`.
#[test]
fn whoever_does_not_press_our_button_is_sent_to_the_sign_in() {
    play(async {
        let stand = Stand::new().await;
        let (mut ana, form) = after(&stand, None).await;
        assert_eq!(ana.open(MANAGE, PAGE).await.host, APP);
        for origin in [
            None,
            Some("https://evil.test"),
            Some("https://app.yours.test"),
        ] {
            let mut request = ana.post(MANAGE, YES, &[(FORM_ID, &form)]);
            request.headers_mut().remove("origin");
            if let Some(origin) = origin {
                let origin = HeaderValue::from_static(origin);
                request.headers_mut().insert("origin", origin);
            }
            assert_eq!(ana.send(request).await.host, APP, "{origin:?}");
        }
        assert_eq!(stand.done(), 0);
    });
}
