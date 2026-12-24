//! "Sign out" on the pages about wishes. It ends the session everywhere. The answer is a page of `manage` itself: our
//! own `form-action 'self'` stops a form that goes on to `app`, and the browser says nothing about it. `Browser`
//! fails when that happens.

use crate::browser::{APP, MANAGE, TRY, header};
use crate::elsewhere::FROM_ELSEWHERE;
use crate::outside::Trouble;
use crate::stage::{BEN, play};
use crate::town::{STEPS, Town, fields, is};
use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_IN, SIGN_OUT};

#[test]
fn whoever_signs_out_there_is_signed_out_everywhere() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        let page = ben.presses(&page, SIGN_OUT).await;
        assert_eq!((page.status, page.host.as_str()), (200, MANAGE));
        assert_eq!(page.text(), "You are signed out Sign in");
        assert_eq!(page.all("a", "href"), [format!("https://{APP}/")]);
        // The browser has forgotten the key here, and no other address knows it any more.
        let cookies = ben.browser.cookies.get(MANAGE).unwrap();
        assert!(!cookies.contains_key(SESSION_COOKIE), "{cookies:?}");
        for host in [APP, TRY, MANAGE] {
            assert_eq!(ben.browser.person(host).await, None, "{host}");
        }
        for host in [APP, MANAGE, TRY] {
            let page = ben.browser.open(host, "/").await;
            assert_eq!(page.host, APP, "{host}");
            page.form_id(SIGN_IN);
        }
    });
}

/// What waits there is not lost.
#[test]
fn their_wish_goes_on() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        let page = ben.sends(&page, STEPS).await;
        is(&page, "in line, it is next");
        assert_eq!(town.loads_again(&ben, "/").await, "10");
        let before = town.rows().await;
        ben.presses(&page, SIGN_OUT).await;
        assert_eq!(town.rows().await, before);
        let mut again = town.signs_in(BEN).await;
        is(&again.opens("/").await, "in line, it is next");
    });
}

/// Otherwise another page could sign somebody out, or put its own person in place of them.
#[test]
fn only_our_own_button_does_it() {
    play(async {
        let town = Town::new().await;
        let (mut ben, mut other) = (town.signs_in(BEN).await, town.signs_in(BEN).await);
        let page = ben.opens("/").await;
        let right = fields(&page, SIGN_OUT, None);
        for (way, change) in FROM_ELSEWHERE {
            let mut request = ben.form(SIGN_OUT, &right);
            change(&mut request);
            assert_eq!(ben.browser.send(request).await.status, 403, "{way}");
            assert_eq!(ben.browser.person(MANAGE).await.as_deref(), Some(BEN));
        }
        // The field of another session, of another button, and of the same button on `app`.
        let page = other.opens("/").await;
        let theirs = fields(&page, SIGN_OUT, None);
        let app = ben.browser.open(APP, "/").await.form_id(SIGN_OUT);
        let app = vec![(FORM_ID.to_owned(), app)];
        let wish = ben.opens("/").await;
        let mut wish = fields(&wish, "/wish", None);
        wish.retain(|(name, _)| name == FORM_ID);
        for wrong in [vec![], theirs, app, wish] {
            let request = ben.form(SIGN_OUT, &wrong);
            let page = ben.browser.send(request).await;
            assert_eq!(page.status, 403, "{wrong:?}");
            assert_eq!(ben.browser.person(MANAGE).await.as_deref(), Some(BEN));
        }
        // An address alone changes nothing either.
        assert_eq!(ben.opens(SIGN_OUT).await.status, 404);
        assert_eq!(ben.browser.person(MANAGE).await.as_deref(), Some(BEN));
    });
}

/// We don't know then whether the session has ended, so the page may not say so, and the browser keeps the key.
#[test]
fn a_store_without_an_answer_signs_nobody_out() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        town.outside.forget();
        ben.presses(&page, SIGN_OUT).await;
        let calls = town.outside.calls();
        let ends = calls.iter().position(|call| *call == "end_session");
        let ends = ends.expect("nobody ended the session");

        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        town.outside.forget();
        town.outside.trouble(ends, Trouble::Lost);
        let request = ben.form(SIGN_OUT, &fields(&page, SIGN_OUT, None));
        let manage = town.program(|program| program.sites.manage.clone());
        let answer = manage.answer(request).await;
        assert_eq!(answer.status(), 502);
        assert_eq!(header(&answer, "set-cookie"), "");
        let html = String::from_utf8(answer.into_body()).unwrap();
        assert!(!html.contains("You are signed out"), "{html}");
        assert_eq!(ben.browser.person(MANAGE).await.as_deref(), Some(BEN));
        assert_ne!(ben.opens("/").await.host, APP);
    });
}
