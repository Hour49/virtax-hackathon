//! Random addresses, the code that opens one, and when it is over.

use crate::stage::{ANA, BEN, HOST, Stage, all, enter, play, text};
use control::frame::Pages;
use control::router::{OurPage, OurPages, Show, ViewError};
use yours_core::choice::{Notice, WhyNot};
use yours_core::ids::UpdateId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::secret::Secret;
use yours_core::text::Text;
use yours_core::version::{UpdateState, UsedBefore};
use yours_testkit::build::{main_app, person, release, version};
use yours_testkit::fleet::private;
use yours_updates::plan::new_update;

const APP: &str = "the main app of release-1";

fn label(address: &str) -> &str {
    let label = address.strip_suffix(HOST).unwrap();
    label.strip_suffix('.').unwrap()
}

#[test]
fn the_code_becomes_a_cookie_for_this_address_only() {
    play(async {
        let stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        assert!(!view.enter.expose().contains(label(&view.address)));
        let answer = stage.ask(enter(&view)).await;
        assert_eq!(answer.status(), 303, "{}", text(&answer));
        assert_eq!(all(&answer, "location"), ["/"]);
        let cookies = all(&answer, "set-cookie");
        assert_eq!(cookies.len(), 1);
        let mut parts = cookies[0].split(';').map(str::trim);
        let pair = parts.next().unwrap();
        assert!(pair.starts_with("__Host-"), "{pair}");
        let mut rest: Vec<String> = parts.map(str::to_lowercase).collect();
        rest.retain(|part| !part.starts_with("max-age=") && !part.starts_with("expires="));
        rest.sort();
        assert_eq!(
            rest,
            [
                "httponly",
                "partitioned",
                "path=/",
                "samesite=none",
                "secure"
            ]
        );
        assert!(stage.watch.leases().is_empty());
    });
}

#[test]
fn a_code_works_once_on_its_own_address_and_for_a_minute() {
    play(async {
        let stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        let other = stage.view(ANA, Show::Current).await.unwrap();
        let mut guessed = view.clone();
        let code = view.enter.expose();
        let last = if code.ends_with('0') { "1" } else { "0" };
        guessed.enter = Secret::new(format!("{}{last}", &code[..code.len() - 1]));
        let guessed = stage.ask(enter(&guessed)).await;
        assert_eq!(stage.ours(&guessed), OurPage::NotOpen);
        stage.enter(view.clone()).await;
        let again = stage.ask(enter(&view)).await;
        assert_eq!(stage.ours(&again), OurPage::NotOpen);

        let mut mixed = other.clone();
        mixed.address = view.address;
        let mixed = stage.ask(enter(&mixed)).await;
        assert_eq!(stage.ours(&mixed), OurPage::NotOpen);

        let last_moment = stage.view(ANA, Show::Current).await.unwrap();
        let late = stage.view(ANA, Show::Current).await.unwrap();
        stage.clock.pass(59);
        stage.enter(last_moment).await;
        stage.clock.pass(1);
        let late = stage.ask(enter(&late)).await;
        assert_eq!(stage.ours(&late), OurPage::NotOpen);
        assert!(stage.watch.leases().is_empty());
    });
}

/// Another view, no cookie, a made-up one, and one that a page on a neighbour address can plant:
/// that one can't have the `__Host-` name.
#[test]
fn a_cookie_opens_only_its_own_address() {
    play(async {
        let stage = Stage::new().await;
        let ana = stage.opens(ANA, Show::Current).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let (name, value) = ana.cookie.split_once('=').unwrap();
        let planted = name.strip_prefix("__Host-").unwrap();
        let cookies = [
            Some(ben.cookie.clone()),
            None,
            Some(format!("{name}=")),
            Some(format!("{name}={}", "0".repeat(value.len()))),
            Some(format!("{planted}={value}")),
        ];
        for cookie in cookies {
            let mut request = ana.page("/");
            request.headers_mut().remove("cookie");
            if let Some(cookie) = &cookie {
                let cookie = cookie.parse().unwrap();
                request.headers_mut().insert("cookie", cookie);
            }
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::NotOpen, "{cookie:?}");
        }
        assert!(stage.watch.leases().is_empty());
        // The app's own cookies next to ours change nothing.
        let mut request = ana.page("/");
        let both = format!("theme=dark; {}; x=1", ana.cookie);
        request
            .headers_mut()
            .insert("cookie", both.parse().unwrap());
        assert_eq!(text(&stage.ask(request).await), APP);
        stage.watch.assert_clean();
    });
}

/// So what a version stored in the browser stays behind.
#[test]
fn every_view_version_epoch_and_trial_has_an_address_of_its_own() {
    play(async {
        let stage = Stage::new().await;
        let mut addresses = vec![];
        for show in [Show::Current, Show::Current, Show::NormalApp] {
            addresses.push(stage.view(ANA, show).await.unwrap().address);
        }
        addresses.push(stage.view(BEN, Show::Current).await.unwrap().address);
        stage.tries(ANA, "steps").await;
        addresses.push(stage.view(ANA, Show::Trial).await.unwrap().address);
        stage.moves_to(ANA, "steps").await;
        addresses.push(stage.view(ANA, Show::Current).await.unwrap().address);
        stage.switch().await;
        addresses.push(stage.view(ANA, Show::Current).await.unwrap().address);
        for address in &addresses {
            let label = label(address);
            assert!((16..=63).contains(&label.len()), "{address}");
            let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
            assert!(label.chars().all(is_plain), "{address}");
        }
        let count = addresses.len();
        addresses.sort();
        addresses.dedup();
        assert_eq!(addresses.len(), count);
    });
}

/// Our page has to open a new view. The new version never appears on the old address.
#[test]
fn a_view_is_over_when_its_version_or_epoch_is() {
    play(async {
        let stage = Stage::new().await;
        let old = stage.opens(ANA, Show::Current).await;
        let way_out = stage.opens(ANA, Show::NormalApp).await;
        let ben = stage.opens(BEN, Show::Current).await;
        stage.moves_to(ANA, "steps").await;
        for tab in [&old, &way_out] {
            let answer = tab.get("/").await;
            assert_eq!(stage.ours(&answer), OurPage::Moved);
        }
        assert!(stage.watch.leases().is_empty());
        assert_eq!(ben.shows("/").await, APP);

        let steps = stage.opens(ANA, Show::Current).await;
        assert_eq!(steps.shows("/").await, "steps");
        // Away and back again: the version is the same, but the right to it is a new one.
        stage.back_to_main(ANA).await;
        stage.moves_to(ANA, "steps").await;
        assert_eq!(stage.ours(&steps.get("/").await), OurPage::Moved);
        stage.watch.assert_clean();
    });
}

#[test]
fn a_view_of_a_trial_ends_with_the_trial() {
    play(async {
        let stage = Stage::new().await;
        let current = stage.opens(ANA, Show::Current).await;
        let epoch = stage.tries(ANA, "steps").await;
        let first = stage.opens(ANA, Show::Trial).await;
        assert_eq!(first.shows("/").await, "steps");
        // The current version goes on next to it.
        assert_eq!(current.shows("/").await, APP);

        stage.change(ANA, AccessChange::EndTrial { epoch }).await;
        assert_eq!(stage.ours(&first.get("/").await), OurPage::Moved);

        stage.tries(ANA, "steps").await;
        assert_eq!(stage.ours(&first.get("/").await), OurPage::Moved);
        let second = stage.opens(ANA, Show::Trial).await;
        stage.clock.pass(3599);
        assert_eq!(second.shows("/").await, "steps");
        stage.clock.pass(1);
        assert_eq!(stage.ours(&second.get("/").await), OurPage::Moved);

        let epoch = stage.tries(ANA, "steps").await;
        let third = stage.opens(ANA, Show::Trial).await;
        let yes = AccessChange::Accept { epoch };
        stage.change(ANA, yes).await;
        assert_eq!(stage.ours(&third.get("/").await), OurPage::Moved);
        stage.watch.assert_clean();
    });
}

#[test]
fn there_is_no_view_without_a_session_or_a_trial() {
    play(async {
        let stage = Stage::new().await;
        let nobody = Secret::new("a made-up session".to_owned());
        let refused = stage.router.view(&nobody, Show::Current).await;
        assert_eq!(refused.unwrap_err(), ViewError::NoSession);
        stage.moves_to(ANA, "steps").await;
        let refused = stage.view(ANA, Show::Trial).await;
        assert_eq!(refused.unwrap_err(), ViewError::NoTrial);
        stage.tries(ANA, "colours").await;
        stage.clock.pass(3600);
        let refused = stage.view(ANA, Show::Trial).await;
        assert_eq!(refused.unwrap_err(), ViewError::NoTrial);
    });
}

#[test]
fn a_view_ends_with_its_session() {
    play(async {
        let stage = Stage::new().await;
        let out = stage.signs_in(ANA, "signs out").await;
        let stays = stage.signs_in(ANA, "stays").await;
        let gone = stage.router.view(&out, Show::Current).await.unwrap();
        let gone = stage.enter(gone).await;
        let tab = stage.router.view(&stays, Show::Current).await.unwrap();
        let tab = stage.enter(tab).await;
        stage.live.end_session(&out).await.unwrap();
        let over = OurPage::SignedOut { typed: None };
        assert_eq!(stage.ours(&gone.get("/").await), over);
        assert_eq!(tab.shows("/").await, APP);
        stage.clock.pass(7 * 24 * 3600);
        assert_eq!(stage.ours(&tab.get("/").await), over);
        assert_eq!(stage.watch.leases().len(), 1);
    });
}

/// The way out of a broken version: the main app, with the epoch that the person has.
#[test]
fn the_normal_app_is_there_for_everyone_with_a_version() {
    play(async {
        let stage = Stage::new().await;
        let epoch = stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::NormalApp).await;
        assert_eq!(tab.view.notice, None);
        assert_eq!(tab.shows("/").await, APP);
        assert_eq!(stage.watch.leases(), [main_app("release-1")]);
        assert_eq!(stage.last_sent().page.pass.epoch, epoch);
        stage.watch.assert_clean();
    });
}

/// Our bar says whose version it is. The words come with the look at the version that chooses the machine, so
/// they are always about what the frame shows.
#[test]
fn a_view_of_a_version_has_the_words_of_its_wish_and_any_other_has_none() {
    play(async {
        let stage = Stage::new().await;
        for (id, words) in [("steps", "Show the steps."), ("colours", "More colours.")] {
            let words = Text::new(words).unwrap();
            stage
                .change_version(id, |record| record.words = words)
                .await;
        }
        stage.moves_to(ANA, "steps").await;
        stage.tries(ANA, "colours").await;
        let words = async |name: &str, show| {
            let words = stage.view(name, show).await.unwrap().words;
            words.map(|words| words.as_str().to_owned())
        };
        assert_eq!(words(BEN, Show::Current).await, None);
        assert_eq!(words(ANA, Show::NormalApp).await, None);
        let steps = words(ANA, Show::Current).await;
        assert_eq!(steps.as_deref(), Some("Show the steps."));
        let colours = words(ANA, Show::Trial).await;
        assert_eq!(colours.as_deref(), Some("More colours."));
        stage
            .change_version("steps", |record| record.cannot_start = true)
            .await;
        assert_eq!(words(ANA, Show::Current).await, None);
        assert!(stage.watch.leases().is_empty(), "no app was asked");
    });
}

#[test]
fn a_version_that_cannot_start_gives_way_to_the_main_app_with_a_notice() {
    play(async {
        let stage = Stage::new().await;
        let epoch = stage.moves_to(ANA, "steps").await;
        let before = stage.opens(ANA, Show::Current).await;
        stage
            .change_version("steps", |record| record.cannot_start = true)
            .await;
        let tab = stage.opens(ANA, Show::Current).await;
        assert_eq!(tab.view.notice, Some(Notice::VersionCannotStart));
        assert_eq!(tab.shows("/").await, APP);
        assert_eq!(stage.last_sent().page.pass.epoch, epoch);
        // The main app does not appear on the address of the version.
        assert_eq!(stage.ours(&before.get("/").await), OurPage::Moved);
        assert_eq!(stage.watch.leases(), [main_app("release-1")]);
        stage.watch.assert_clean();
    });
}

/// The update moved her to the main app. A trial that she opens there says nothing about that.
#[test]
fn whoever_was_left_behind_is_told_on_the_main_app_and_not_in_a_trial() {
    play(async {
        let stage = Stage::new().await;
        let last_epoch = stage.moves_to(ANA, "steps").await;
        stage.back_to_main(ANA).await;
        let id = UpdateId::new("last-update").unwrap();
        let mut update = new_update(id, release("release-0"), release("release-1"));
        update.state = UpdateState::Done;
        let version = version("steps");
        let before = UsedBefore {
            version,
            last_epoch,
        };
        update.used_before = [(person(ANA), before)].into();
        stage.ledger.save_update(&update).await.unwrap();
        let tab = stage.opens(ANA, Show::Current).await;
        assert_eq!(
            tab.view.notice,
            Some(Notice::VersionLeftBehind(WhyNot::NotSure))
        );
        stage.tries(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Trial).await;
        assert_eq!(tab.view.notice, None);
    });
}

/// A trial is a private fork with its own epoch, also of a shared version.
#[test]
fn a_shared_version_has_one_machine_and_a_trial_of_it_has_another() {
    play(async {
        let stage = Stage::new().await;
        stage.share("steps").await;
        for name in [ANA, BEN] {
            stage.moves_to(name, "steps").await;
            let tab = stage.opens(name, Show::Current).await;
            assert_eq!(tab.shows("/").await, "steps");
        }
        let id = version("steps");
        let shared = yours_core::serves::Serves::Shared {
            version: id.clone(),
        };
        assert_eq!(stage.watch.leases(), [shared.clone(), shared]);
        let machines: Vec<_> = stage.watch.sent().into_iter().collect();
        let used: Vec<_> = machines
            .iter()
            .map(|sent| &sent.page.pass.machine)
            .collect();
        assert_eq!(used[0], used[1]);

        let trial = stage.tries("teacher-1", "steps").await;
        let tab = stage.opens("teacher-1", Show::Trial).await;
        tab.shows("/").await;
        let fork = private(&id, &person("teacher-1"), trial);
        assert_eq!(stage.watch.leases().pop(), Some(fork));
        stage.watch.assert_clean();
    });
}

/// The approval counts for one build, and only until it is taken back.
#[test]
fn a_version_without_an_approval_runs_in_a_private_fork() {
    play(async {
        let stage = Stage::new().await;
        stage.share("steps").await;
        let epoch = stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        tab.shows("/").await;
        let ledger: &dyn yours_core::ports::ledger::Ledger = &*stage.ledger;
        let now = stage.clock.as_ref();
        let now = yours_core::ports::system::Clock::now(now);
        ledger.take_back(&Stage::hash("steps"), now).await.unwrap();
        tab.shows("/").await;
        let fork = private(&version("steps"), &person(ANA), epoch);
        assert_eq!(stage.watch.leases().pop(), Some(fork.clone()));

        // Another build under an old approval.
        stage.share("steps").await;
        let hash = Stage::hash("colours");
        let other = |record: &mut yours_core::version::VersionRecord| {
            record.build.as_mut().unwrap().hash = hash;
        };
        stage.change_version("steps", other).await;
        tab.shows("/").await;
        assert_eq!(stage.watch.leases().pop(), Some(fork));
        stage.watch.assert_clean();
    });
}

/// A page that was opened outside of our frame goes back into it. The address bar then shows ours.
#[test]
fn a_page_outside_the_frame_is_sent_back_into_it() {
    play(async {
        let stage = Stage::new().await;
        stage.tries(ANA, "steps").await;
        let places = [
            (Show::Current, "https://app.yours.test/"),
            (Show::NormalApp, "https://app.yours.test/"),
            (Show::Trial, "https://app.yours.test/"),
        ];
        for (show, place) in places {
            let tab = stage.opens(ANA, show).await;
            // Chromium leaves our cookie out here. Nobody may see from the answer if it was right, or if
            // there is such a view at all.
            for (cookie, address) in [
                (Some(tab.cookie.as_str()), tab.view.address.as_str()),
                (None, &tab.view.address),
                (None, "0123.yours.test"),
            ] {
                let mut request = tab.page("/steps?day=1");
                let headers = request.headers_mut();
                headers.insert("sec-fetch-dest", "document".parse().unwrap());
                headers.insert("host", address.parse().unwrap());
                if cookie.is_none() {
                    headers.remove("cookie");
                }
                let answer = stage.ask(request).await;
                assert_eq!(answer.status(), 303, "{}", text(&answer));
                assert_eq!(all(&answer, "location"), [place]);
            }
            tab.shows("/").await;
        }
        stage.watch.assert_clean();
    });
}

/// After a restart nobody can use an old address, and nothing of it reaches an app.
#[test]
fn a_restart_ends_every_view() {
    play(async {
        let mut stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.restart().await;
        let answer = stage.ask(tab.page("/")).await;
        assert_eq!(stage.ours(&answer), OurPage::NotOpen);
        assert!(stage.watch.leases().is_empty());
    });
}

/// Ana has the app open while our program starts again, and clicks. She did open that page here.
#[test]
fn whoever_clicks_after_a_restart_is_not_called_a_stranger() {
    play(async {
        let mut stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.restart().await;
        let answer = stage.ask(tab.page("/")).await;
        let html = String::from_utf8(Pages.html(&stage.ours(&answer))).unwrap();
        assert!(
            !html.contains("did not come from a page that you opened here"),
            "{html}"
        );
    });
}
