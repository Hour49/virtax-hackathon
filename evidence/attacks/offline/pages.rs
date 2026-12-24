//! X9 and X10: what a hostile page can do to the person who looks at it, and to the next one.

use crate::http1::between;
use crate::room::{ANA, BEN, WORK_OF_ANA};
use crate::town::{Town, session_key};
use crate::{Attack, Defence};
use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_OUT};
use control::shell::site::{Answered, Site};
use http::{Method, Request};
use std::sync::Arc;
use yours_core::ports::live::LiveStore;
use yours_core::secret::Secret;
use yours_testkit::build::school_time;

/// Stands in front of our page, and repairs in a request what the checks behind it would refuse.
struct Repairs {
    page: Arc<dyn Site>,
    /// As a browser sends it from our own page.
    origin: String,
    without: &'static [Defence],
}

impl Repairs {
    /// The right ID, from the page that this session gets.
    async fn form_id(&self, request: &Request<Vec<u8>>) -> String {
        let page = Request::get("/")
            .header("host", &request.headers()["host"])
            .header("cookie", &request.headers()["cookie"]);
        let page = self.page.answer(page.body(vec![]).unwrap()).await;
        let page = String::from_utf8(page.into_body()).unwrap();
        let field = format!("name=\"{FORM_ID}\" value=\"");
        let form = page.split_once(&format!("action=\"{SIGN_OUT}\"")).unwrap();
        between(form.1, &field, "\"").to_owned()
    }
}

impl Site for Repairs {
    fn answer<'a>(&'a self, mut request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            if request.method() == Method::POST {
                if self.without.contains(&Defence::Origin) {
                    let origin = self.origin.parse().unwrap();
                    request.headers_mut().insert("origin", origin);
                }
                if self.without.contains(&Defence::FormId) {
                    let id = self.form_id(&request).await;
                    *request.body_mut() = format!("{FORM_ID}={id}").into_bytes();
                }
            }
            self.page.answer(request).await
        })
    }
}

/// The hostile page has a form that goes to our address. The browser sends Ana's cookie with it. On
/// `localhost` no browser does, because each name there is a site of its own, but on a real domain they
/// would be one site.
#[tokio::test]
async fn our_own_button_from_an_app_page() {
    let attack = Attack {
        name: "X9",
        what: "our button \"sign out\", pressed by a form in an app page",
        without: &[
            &[],
            &[Defence::Origin],
            &[Defence::FormId],
            &[Defence::Origin, Defence::FormId],
        ],
        works: |without| without.len() == 2,
    };
    let plays = async |without| {
        let repairs = |page, host: &str| -> Arc<dyn Site> {
            let origin = format!("http://app.{host}");
            Arc::new(Repairs {
                page,
                origin,
                without,
            })
        };
        let town = Town::new(false, repairs).await;
        let frame = town.opens(ANA).await;
        let body = format!("{FORM_ID}={}", "0".repeat(64));
        let form = format!(
            "POST {SIGN_OUT} HTTP/1.1\r\nHost: app.{}\r\nConnection: close\r\nOrigin: http://{}\r\n\
             Cookie: {SESSION_COOKIE}={}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
             Content-Length: {}\r\n\r\n{body}",
            town.host,
            frame.address,
            session_key(ANA),
            body.len()
        );
        town.sends(&form).await;
        let key = Secret::new(session_key(ANA));
        let session = town.live.session(&key, school_time()).await.unwrap();
        town.closes().await;
        session.is_none()
    };
    attack.runs(plays).await;
}

/// **In a shared machine this attack works.** That is why a version is shared only after a review.
#[tokio::test]
async fn a_page_that_keeps_what_it_showed() {
    let attack = Attack {
        name: "X10",
        what: "a page keeps the work of one person and shows it to the next one",
        without: &[&[], &[Defence::OwnMachine]],
        works: |without| !without.is_empty(),
    };
    let plays = async |without: &'static [Defence]| {
        let shared = without.contains(&Defence::OwnMachine);
        let town = Town::new(shared, |page, _| page).await;
        let (ana, ben) = (town.opens(ANA).await, town.opens(BEN).await);
        let own = town.shows(&ana, "/hostile?do=keep").await;
        assert!(own.contains(WORK_OF_ANA), "{own}");
        // It did keep it, or Ben would see nothing for another reason.
        assert!(
            town.shows(&ana, "/hostile?do=kept")
                .await
                .contains(WORK_OF_ANA)
        );
        let shown = town.shows(&ben, "/hostile?do=kept").await;
        town.closes().await;
        shown.contains(WORK_OF_ANA)
    };
    attack.runs(plays).await;
}
