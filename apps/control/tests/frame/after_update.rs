//! What our bar says after an update: one plain sentence, from the ledger and the live database.

use crate::around::inside;
use crate::browser::{APP, Browser, Ours, Shown, TRY, all, header, selector, text};
use crate::stage::{ANA, BEN, NICO, ZOE, play};
use control::frame::{NORMAL_APP, Pages};
use control::router::{OurPage, OurPages};
use std::sync::Arc;
use yours_core::choice::{Notice, WhyNot};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

const CAME: &str = "The app was updated, and your version came along.";
const STAYS: &str = "The app was updated. You keep your old version for now, because the new one did not \
     work in our tests.";
const LEFT: &str = "The app was updated, and your version could not come along, because it did not work in \
     our tests. This is the normal app. Your wish and everything you saved are kept.";
const UPDATED: &str = "The app was updated.";

const PEOPLE: [(&str, Option<&str>, &str); 4] = [
    (ANA, Some("steps"), CAME),
    (BEN, Some("colours"), STAYS),
    (ZOE, Some("notes"), LEFT),
    (NICO, None, UPDATED),
];

async fn school() -> Arc<Ours> {
    let ours = Ours::with(|settings| {
        for id in [ZOE, NICO] {
            settings.people.push(crate::browser::pupil(id, id));
        }
    })
    .await;
    ours.stage.adds("notes", "release-1").await;
    for (name, version, _) in PEOPLE {
        if let Some(version) = version {
            ours.stage.moves_to(name, version).await;
        }
    }
    ours
}

/// The sentences around the app. A screen reader reads each one out (`role=status`).
fn notices(page: &Shown) -> Vec<String> {
    let (parsed, status) = (page.parsed(), selector("[role=\"status\"]"));
    let all = parsed.select(&status);
    all.map(|one| text(&one.html())).collect()
}

async fn opens(browser: &mut Browser) -> Vec<String> {
    let page = browser.open(APP, "/").await;
    assert!(page.has_frame(), "{}", page.html);
    notices(&page)
}

/// Everybody is signed in and has seen the app before the update.
async fn after_the_update() -> (Arc<Ours>, Vec<(Browser, &'static str)>) {
    let ours = school().await;
    let mut browsers = vec![];
    for (name, _, says) in PEOPLE {
        let mut browser = ours.browser();
        let page = browser.signs_in(name).await;
        assert_eq!(notices(&page), [""; 0], "nothing has happened yet");
        browsers.push((browser, says));
    }
    ours.stage.updates().await;
    (ours, browsers)
}

#[test]
fn the_first_page_after_an_update_says_what_happened_to_this_person() {
    play(async {
        let (ours, browsers) = after_the_update().await;
        let shows = [
            "steps-2",
            "colours",
            "the main app of release-2",
            "the main app of release-2",
        ];
        for ((mut browser, says), shows) in browsers.into_iter().zip(shows) {
            let page = browser.open(APP, "/").await;
            assert_eq!(notices(&page), [says]);
            // It is true.
            assert_eq!(inside(&ours, &page).await, shows);
        }
    });
}

/// Good news, and news that changes nothing for the person, is told once. Whoever lost their version for
/// now hears it until they choose something, so that nobody wonders where it is.
#[test]
fn it_is_said_once_but_a_lost_version_until_the_person_chooses() {
    play(async {
        let (ours, browsers) = after_the_update().await;
        for (mut browser, says) in browsers {
            assert_eq!(opens(&mut browser).await, [says]);
            for _ in 0..2 {
                let later = opens(&mut browser).await;
                if says == LEFT {
                    assert_eq!(later, [LEFT]);
                } else {
                    assert_eq!(later, [""; 0], "{says}");
                }
            }
        }
        let mut zoe = ours.browser();
        zoe.signs_in(ZOE).await;
        ours.stage.back_to_main(ZOE).await;
        assert_eq!(opens(&mut zoe).await, [""; 0]);
    });
}

/// "Seen" means that our page around the app was there, with the sentence in it.
#[test]
fn only_a_page_that_said_it_counts() {
    play(async {
        let (ours, browsers) = after_the_update().await;
        let live = &ours.stage.live.faults;
        for (mut browser, says) in browsers {
            live.next(LiveCall::Access, LiveFault::Fails);
            let failed = browser.open(APP, "/").await;
            assert_eq!((failed.status, failed.has_frame()), (502, false));
            // These have no news of a version.
            let normal = browser.open(APP, NORMAL_APP).await;
            assert_eq!(notices(&normal), [""; 0]);
            browser.open(TRY, "/").await;
            assert_eq!(opens(&mut browser).await, [says]);
        }
    });
}

/// Whoever comes for the first time has seen no older app, so "updated" would only puzzle them. What
/// happened to somebody's own version is news in every browser.
#[test]
fn a_browser_that_never_saw_the_older_release_hears_only_about_a_version() {
    play(async {
        let (ours, _) = after_the_update().await;
        for (name, _, says) in PEOPLE {
            let mut other = ours.browser();
            let page = other.signs_in(name).await;
            let news: &[&str] = if says == UPDATED { &[] } else { &[says] };
            assert_eq!(notices(&page), news, "{name}");
        }
    });
}

/// At a computer that several people use, what one of them has seen says nothing about the next one.
#[test]
fn what_one_person_has_seen_does_not_count_for_another() {
    play(async {
        let (_ours, browsers) = after_the_update().await;
        let mut shared = browsers.into_iter().next().unwrap().0;
        assert_eq!(opens(&mut shared).await, [CAME]);
        let page = shared.submits("/", control::frame::SIGN_OUT, &[]).await;
        assert!(!page.has_frame());
        assert_eq!(notices(&shared.signs_in(BEN).await), [STAYS]);
        shared.submits("/", control::frame::SIGN_OUT, &[]).await;
        // Nico never looked at the older app here, only Ana did.
        assert_eq!(notices(&shared.signs_in(NICO).await), [""; 0]);
    });
}

/// Otherwise everybody would hear the same news again on each day until the next update.
#[test]
fn the_browser_still_knows_it_when_it_was_closed() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        // Nothing of ours but the session and what was seen is set by this page.
        let mut request = ana.get(APP, "/");
        let session = format!(
            "{}={}",
            control::frame::SESSION_COOKIE,
            ana.session(APP).await.unwrap().key.expose()
        );
        request
            .headers_mut()
            .insert("cookie", session.parse().unwrap());
        let answer = ours.frame.answer(request).await;
        let cookie = header(&answer, "set-cookie").to_lowercase();
        let life = cookie.split("max-age=").nth(1).unwrap_or("0");
        let life: u64 = life.split(';').next().unwrap().trim().parse().unwrap();
        assert!(life >= 90 * 24 * 60 * 60, "{cookie}");
        // Whoever reads the cookies of this computer learns nobody's name from it.
        assert!(
            !cookie.contains(ANA) && !cookie.contains("release"),
            "{cookie}"
        );
    });
}

/// If we can't find out what happened, the page fails as before, and nothing is guessed.
#[test]
fn a_ledger_that_fails_tells_nobody_a_wrong_story() {
    play(async {
        let (ours, browsers) = after_the_update().await;
        for (mut browser, says) in browsers {
            let faults = &ours.stage.ledger.faults;
            faults.next(LedgerCall::Read, LedgerFault::Fails);
            let page = browser.open(APP, "/").await;
            assert_eq!((page.status, page.has_frame()), (502, false));
            assert_eq!(opens(&mut browser).await, [says]);
        }
    });
}

/// All that we can say, word for word. The page in the frame has the same sentence as the bar.
#[test]
fn every_sentence_is_plain_and_says_why() {
    use Notice::{AppUpdated, OldVersionStays, VersionCameAlong, VersionLeftBehind};
    use WhyNot::{BuiltOnAnother, DidNotWork, LooksDifferent, NotSure};
    let kept = "This is the normal app. Your wish and everything you saved are kept.";
    let stays = "The app was updated. You keep your old version for now, because";
    let left = "The app was updated, and your version could not come along, because";
    let another = "it is built on another version that could not come along.";
    let cases = [
        (VersionCameAlong, CAME.to_owned()),
        (AppUpdated, UPDATED.to_owned()),
        (OldVersionStays(DidNotWork), STAYS.to_owned()),
        (
            OldVersionStays(LooksDifferent),
            format!("{stays} a page of the new one looks different."),
        ),
        (
            OldVersionStays(BuiltOnAnother),
            format!("{stays} {another}"),
        ),
        (
            OldVersionStays(NotSure),
            format!("{stays} we could not test the new one completely."),
        ),
        (VersionLeftBehind(DidNotWork), LEFT.to_owned()),
        (
            VersionLeftBehind(LooksDifferent),
            format!("{left} a page of it looks different now. {kept}"),
        ),
        (
            VersionLeftBehind(BuiltOnAnother),
            format!("{left} {another} {kept}"),
        ),
        (
            VersionLeftBehind(NotSure),
            format!("{left} we could not test it completely. {kept}"),
        ),
    ];
    for (notice, says) in cases {
        let page = OurPage::AfterUpdate { notice };
        assert_eq!(page.status(), 409);
        let heading = match notice {
            VersionCameAlong => "Your version came along",
            OldVersionStays(_) => "You keep your old version for now",
            VersionLeftBehind(_) => "Your version could not come along",
            AppUpdated | Notice::VersionCannotStart => "The app is newer now",
        };
        let html = String::from_utf8(Pages.html(&page)).unwrap();
        assert_eq!(all(&html, "h1", "id").len(), 1);
        let expected = format!("{heading} {says} Press \"Open again\" above.");
        assert_eq!(text(&html), expected, "{notice:?}");
    }
}

/// The page in the frame can't move the tab, so the button is above it.
#[test]
fn open_again_is_a_button_in_our_bar() {
    play(async {
        let (_ours, browsers) = after_the_update().await;
        for (mut browser, _) in browsers {
            let page = browser.open(APP, "/").await;
            let parsed = page.parsed();
            let buttons = selector("header a.button[href=\"/\"]");
            let buttons: Vec<_> = parsed.select(&buttons).collect();
            assert_eq!(buttons.len(), 1, "{}", page.html);
            assert_eq!(buttons[0].text().collect::<String>(), "Open again");
        }
    });
}
