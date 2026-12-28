//! The outer page on `app.<host>`: one closed frame, and what stands around it.

use crate::browser::{APP, NASTY, Ours, Shown, TRY, header, split, text};
use crate::stage::{ANA, HOST, Stage, play};
use control::frame::{NORMAL_APP, SANDBOX, SIGN_OUT};
use http::{Request, Response};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

/// The address in the only frame, after checking that it is closed. `Browser` has compared what the policy of the page names.
pub fn closed_frame(page: &Shown) -> (String, String) {
    let sources = page.all("iframe", "src");
    assert_eq!(sources.len(), 1, "{}", page.html);
    let mut words: Vec<_> = page.all("iframe", "sandbox")[0]
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    words.sort();
    assert_eq!(words, SANDBOX);
    // No `allow-scripts`: the class app has none.
    assert_eq!(SANDBOX.as_slice(), ["allow-forms", "allow-same-origin"]);
    // `srcdoc` would show the app on our own address, and `allow` gives a camera or a place away.
    for attribute in ["srcdoc", "allow", "allowfullscreen", "name"] {
        let found = page.all(&format!("iframe[{attribute}]"), attribute);
        assert!(found.is_empty(), "{attribute}: {found:?}");
    }
    let (address, path) = split(&sources[0]);
    let label = address.strip_suffix(&format!(".{HOST}")).unwrap();
    assert!(!["app", "try", "manage"].contains(&label) && label.len() >= 16);
    (address, path)
}

/// A frame that somebody has opened. From now on the browser has this address for it, and a cookie.
pub struct Opened {
    pub address: String,
    cookie: String,
}

impl Opened {
    pub async fn asks(&self, ours: &Ours, path: &str) -> Response<Vec<u8>> {
        let request = Request::get(path).header("host", &self.address);
        let request = request.header("cookie", &self.cookie);
        ours.stage.ask(request.body(vec![]).unwrap()).await
    }
}

/// Goes into the frame as a browser does.
pub async fn enters(ours: &Ours, page: &Shown) -> Opened {
    let (address, enter) = closed_frame(page);
    let request = Request::get(enter).header("host", &address);
    let answer = ours.stage.ask(request.body(vec![]).unwrap()).await;
    assert_eq!(answer.status(), 303);
    let cookie = header(&answer, "set-cookie");
    let cookie = cookie.split(';').next().unwrap().to_owned();
    Opened { address, cookie }
}

/// Goes into the frame as a browser does. The answer is what the app shows.
pub async fn inside(ours: &Ours, page: &Shown) -> String {
    let answer = enters(ours, page).await.asks(ours, "/").await;
    String::from_utf8(answer.into_body()).unwrap()
}

#[test]
fn everyone_sees_their_own_version_in_a_closed_frame() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let (mut ana, mut ben) = (ours.browser(), ours.browser());
        let of_ana = ana.signs_in(ANA).await;
        let of_ben = ben.signs_in("pupil-2").await;
        assert_eq!(inside(&ours, &of_ana).await, "steps");
        assert_eq!(inside(&ours, &of_ben).await, "the main app of release-1");
        ours.stage.watch.assert_clean();
    });
}

/// The policy and the frame go by the same setting.
#[test]
fn only_an_app_that_says_so_may_run_scripts() {
    play(async {
        let mut stage = Stage::new().await;
        stage
            .restart_with(|settings, _| settings.app_has_scripts = true)
            .await;
        let ours = Ours::around(stage, |_| {}, |_, _| None);
        let page = ours.browser().signs_in(ANA).await;
        let words = page.all("iframe", "sandbox");
        assert_eq!(words, ["allow-forms allow-same-origin allow-scripts"]);
    });
}

#[test]
fn every_page_opens_a_new_random_address() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let first = closed_frame(&ana.signs_in(ANA).await);
        let second = closed_frame(&ana.open(APP, "/").await);
        assert_ne!(first.0, second.0);
        assert_ne!(first.1, second.1);
    });
}

#[test]
fn a_person_with_a_version_can_open_the_normal_app_and_go_back() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let mut ana = ours.browser();
        let page = ana.signs_in(ANA).await;
        assert!(page.all("a", "href").contains(&NORMAL_APP.to_owned()));
        let normal = ana.open(APP, NORMAL_APP).await;
        assert_eq!(inside(&ours, &normal).await, "the main app of release-1");
        assert!(normal.all("a", "href").contains(&"/".to_owned()));
        // The person kept their version.
        assert_eq!(inside(&ours, &ana.open(APP, "/").await).await, "steps");
        let mut stranger = ours.browser();
        assert!(!stranger.open(APP, NORMAL_APP).await.has_frame());
    });
}

/// Pages in the frame can't move the tab, so the way to a new address is always outside of it.
#[test]
fn the_page_can_always_be_opened_again() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let page = ana.signs_in(ANA).await;
        assert!(
            page.all("a", "href").contains(&"/".to_owned()),
            "{}",
            page.html
        );
        page.form_id(SIGN_OUT);
    });
}

#[test]
fn we_say_when_a_version_cannot_start() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let mut ana = ours.browser();
        let notice = "could not start";
        assert!(!ana.signs_in(ANA).await.text().contains(notice));
        let change = |record: &mut yours_core::version::VersionRecord| record.cannot_start = true;
        ours.stage.change_version("steps", change).await;
        let page = ana.open(APP, "/").await;
        assert!(page.text().contains(notice), "{}", page.text());
        assert_eq!(inside(&ours, &page).await, "the main app of release-1");
    });
}

#[test]
fn a_page_that_cannot_be_made_is_an_error_and_has_no_frame() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        let live = &ours.stage.live.faults;
        for call in [LiveCall::Access, LiveCall::Live] {
            live.next(call, LiveFault::Fails);
            let page = ana.open(APP, "/").await;
            assert_eq!((page.status, page.has_frame()), (502, false), "{call:?}");
            assert_eq!(live.left(), 0);
        }
        ours.stage
            .ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        let page = ana.open(APP, "/").await;
        assert_eq!((page.status, page.has_frame()), (502, false));
        assert!(!page.html.contains("planned"), "{}", page.html);
        assert_eq!(ana.person(APP).await.as_deref(), Some(ANA));
    });
}

/// `Browser` looks at each page for markup that came from a text. This one has the worst name.
#[test]
fn a_name_is_only_a_text() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        assert!(visitor.open(APP, "/").await.text().contains(NASTY));
        let page = visitor.signs_in("parent-1").await;
        assert!(page.text().contains(NASTY), "{}", page.html);
        closed_frame(&page);
    });
}
