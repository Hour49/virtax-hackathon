//! What the tests of the pages leave open: two tabs that are about different wishes, answers that get lost, and
//! trouble with one wish.

use crate::browser::{MANAGE, Numbers};
use crate::buttons::kept;
use crate::elsewhere::FROM_ELSEWHERE;
use crate::outside::Trouble;
use crate::stage::{ANA, BEN, play, settle};
use crate::town::{CLOCK, SCRIPTS, STEPS, Town, fields, is, reads, shown, typed};
use control::frame::SESSION_COOKIE;
use control::manage::wishes::place::KnownNames;
use control::manage::wishes::words::VERSION;
use control::manage::wishes::work::{self, Wishing};
use control::manage::wishes::{Parts, Wishes};
use http::{Response, StatusCode};
use std::collections::BTreeSet;
use std::pin::pin;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::operation::OperationState;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::updates::ReleaseError;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::version::WishState;
use yours_sharing::joins;
use yours_sharing::openings::Openings;
use yours_testkit::build::operation;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::orders::{Order, in_every_order};

/// The page about the app has a form for another wish, and nobody can send one now.
#[test]
fn while_a_wish_is_open_the_first_page_is_about_it() {
    play(async {
        let (town, mut ben) = kept().await;
        let kept = town.made().await[0].id.clone();
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        for path in ["/?app", &format!("/?again={kept}"), "/?still"] {
            is(&ben.opens(path).await, "in line, it is next");
        }
    });
}

/// A move leads to `/?app`, so that page must not depend on what became of a wish. "We can't show this" would read
/// as if the move had failed.
#[test]
fn trouble_with_a_wish_does_not_hide_the_app() {
    play(async {
        let (town, mut ben) = kept().await;
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        town.outside.forget();
        ben.opens("/").await;
        // The last look at an operation is the one of the builder, and only it knows how far the wish is.
        let calls = town.outside.calls();
        let look = calls.iter().rposition(|name| *name == "operation");
        for (path, shows) in [
            ("/", "no answer from the stores"),
            ("/?app", "their own app, trouble with a wish"),
        ] {
            town.outside.forget();
            town.outside.trouble(look.unwrap(), Trouble::Lost);
            reads(&ben.opens(path).await, shows);
        }
    });
}

/// Without an app of their own, "Make a wish" is all that this page says. But one of theirs is open.
#[test]
fn nobody_is_asked_for_a_wish_while_one_can_be_open() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        town.outside.forget();
        ben.opens("/?app").await;
        let calls = town.outside.calls();
        let look = calls.iter().rposition(|name| *name == "operation");
        town.outside.forget();
        town.outside.trouble(look.unwrap(), Trouble::Lost);
        is(&ben.opens("/?app").await, "no answer from the stores");
    });
}

/// Nobody can say if their wish is still open. So they are asked, and then they get there.
#[test]
fn trouble_with_a_wish_does_not_close_the_way_back() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, CLOCK).await;
        town.outside.forget();
        ben.chooses(&old, "main").await;
        let calls = town.outside.calls();
        let look = calls.iter().rposition(|name| *name == "operation");
        let fails = || {
            town.outside.forget();
            town.outside.trouble(look.unwrap(), Trouble::Lost);
        };
        fails();
        let question = ben.chooses(&old, "main").await;
        is(&question, "another app ends the wish");
        fails();
        is(&ben.presses(&question, "/use").await, "the normal app");
    });
}

/// They pressed it before, in another tab or before they went back in the browser. Meanwhile they try something, and
/// another move to the same app would end that.
#[test]
fn whoever_is_there_already_loses_nothing() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, CLOCK).await;
        town.builds().await;
        let question = ben.chooses(&old, "main").await;
        is(&question, "another app ends the wish");
        let page = ben.presses(&question, "/use").await;
        is(&page, "the normal app");
        ben.sends(&page, CLOCK).await;
        town.builds().await;
        let before = town.rows().await;
        for page in [&old, &question] {
            is(&ben.chooses(page, "main").await, "ready");
            assert_eq!(town.rows().await, before);
        }
    });
}

/// The yes was for the first wish, and it did not go through. "Keep this version?" would now be about the second one.
#[test]
fn trouble_with_an_old_answer_asks_nothing_about_a_newer_wish() {
    play(async {
        for answer in ["/trial/yes", "/trial/no"] {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let page = ben.opens("/").await;
            ben.sends(&page, STEPS).await;
            town.builds().await;
            let old = ben.opens(answer).await;
            let no = ben.opens("/trial/no").await;
            let page = ben.presses(&no, "/trial/no").await;
            ben.sends(&page, CLOCK).await;
            town.builds().await;
            let before = town.rows().await;
            let live = &town.stage().live;
            live.close_gate(&World::Live).await.unwrap();
            is(&ben.presses(&old, answer).await, "ready");
            assert_eq!(town.rows().await, before, "{answer}");
        }
    });
}

/// "We can't do this right now" would not be true: it is done.
#[test]
fn only_the_answer_got_lost() {
    play(async {
        for (question, action, shows) in [
            ("/trial/yes", "/trial/yes", "their own app"),
            ("/trial/no", "/trial/no", "the trial is over"),
            ("/", "/use", "the normal app"),
        ] {
            let (town, mut ben) = if action == "/use" {
                kept().await
            } else {
                let town = Town::new().await;
                let mut ben = town.signs_in(BEN).await;
                let page = ben.opens("/").await;
                ben.sends(&page, STEPS).await;
                town.builds().await;
                (town, ben)
            };
            let page = ben.opens(question).await;
            let faults = &town.stage().live.faults;
            for fault in [LiveFault::LostButDone, LiveFault::Fails] {
                faults.next(LiveCall::ChangeAccess, fault);
            }
            is(&ben.presses(&page, action).await, shows);
            assert_eq!(faults.left(), 0, "{action}");
        }
    });
}

/// They pressed a button while the program started. "The app is starting" loads itself again, and a browser opens the
/// address of the form for that.
#[test]
fn the_address_of_a_form_leads_to_the_first_page() {
    play(async {
        let (town, mut ben) = kept().await;
        let before = town.rows().await;
        for path in ["/wish", "/use"] {
            is(&ben.opens(path).await, "their own app");
            assert_eq!(ben.browser.trail.last().unwrap(), "manage.yours.test/");
        }
        assert_eq!(town.rows().await, before);
    });
}

/// Whoever pastes a longer text hears that it is too long, and has all of it. With this, a browser would only cut it.
#[test]
fn no_browser_cuts_what_they_type() {
    play(async {
        let (_town, mut ben) = kept().await;
        let form = ben.opens("/").await;
        let back = ben.sends(&form, &"ă".repeat(5_000)).await;
        is(&back, "too long");
        for page in [&form, &back] {
            assert_eq!(page.all("textarea[maxlength]", "maxlength"), [""; 0]);
        }
    });
}

/// No form of ours has such a version.
#[test]
fn a_form_about_nothing_changes_nothing() {
    play(async {
        let (town, mut ben) = kept().await;
        let before = town.rows().await;
        for (action, version) in [
            ("/trial/yes", "main"),
            ("/trial/no", ""),
            ("/use", ""),
            ("/use", "../steps"),
        ] {
            let request = ben.form(action, &[(VERSION.to_owned(), version.to_owned())]);
            let page = ben.browser.send(request).await;
            assert_eq!(page.status, 404, "{action} {version}");
        }
        assert_eq!(town.rows().await, before);
        assert_ne!(*town.row(BEN).await.version(), AppVersion::Main);
    });
}

/// Nobody points at a place here.
struct NoNames;

impl KnownNames for NoNames {
    fn today(&self) -> Answer<'_, BTreeSet<String>, ReleaseError> {
        Box::pin(async { Ok(BTreeSet::new()) })
    }
}

/// The pages without the program around them, so that a test can say what the frame said about the session.
fn pages_alone(town: &Town) -> Wishes {
    let stage = town.stage();
    let (builder, trials) =
        town.program(|program| (program.builder.clone(), program.trials.clone()));
    let wishing = work::Parts {
        builder: builder.clone(),
        trials: trials.clone(),
        ledger: stage.ledger.clone(),
        at_once: 1,
    };
    let of_openings = joins::Ports {
        store: stage.live.clone(),
        release: stage.live.clone(),
        ledger: stage.ledger.clone(),
        clock: stage.clock.clone(),
    };
    Wishes::new(Parts {
        frame: town.ours.frame.clone(),
        live: stage.live.clone(),
        ledger: stage.ledger.clone(),
        clock: stage.clock.clone(),
        ids: Arc::new(Numbers::default()),
        builder,
        trials,
        openings: Arc::new(Openings::new(of_openings, vec![])),
        wishing: Arc::new(Wishing::new(wishing)),
        names: Arc::new(NoNames),
        has_ai: true,
        note: None,
    })
}

/// Without a session, the frame sends a form on its way to `app`, or says that it did not work. Whoever sent a wish gets
/// its words back in both cases. Every other button gets what the frame says, and so does a foreign page.
#[test]
fn a_wish_comes_back_whatever_the_frame_says_about_the_session() {
    play(async {
        let town = Town::new().await;
        let (mut ben, pages) = (town.signs_in(BEN).await, pages_alone(&town));
        let form = ben.opens("/").await;
        for status in [StatusCode::SEE_OTHER, StatusCode::FORBIDDEN] {
            let says = || {
                let mut answer = Response::new(b"what the frame says".to_vec());
                *answer.status_mut() = status;
                Err(Box::new(answer))
            };
            let page = shown(pages.answer(&ben.wish(&form, STEPS), says()).await);
            is(&page, "signed out");
            assert_eq!(typed(&page), STEPS);

            let mut foreign = ben.wish(&form, STEPS);
            foreign.headers_mut().remove("origin");
            for other in [ben.form("/use", &[]), foreign] {
                let answer = pages.answer(&other, says()).await;
                assert_eq!(answer.status(), status);
                assert_eq!(answer.body(), b"what the frame says");
            }
        }
        assert_eq!(town.made().await, []);
    });
}

/// They have signed out in another tab. Our policy lets no form go on to `app`, so a browser would stay on the page and
/// say nothing. The frame has a page for that, and "Keep it", "Remove it" and "Use this" lead to it.
#[test]
fn whoever_is_signed_out_hears_it_after_every_button() {
    play(async {
        let (town, mut ben) = kept().await;
        let first = ben.opens("/").await;
        ben.sends(&first, CLOCK).await;
        town.builds().await;
        let pages = [
            ("/trial/yes", None, ben.opens("/trial/yes").await),
            ("/trial/no", None, ben.opens("/trial/no").await),
            ("/use", Some("main"), first),
        ];
        let key = ben.browser.cookies[MANAGE][SESSION_COOKIE].clone();
        let ended = town.stage().live.end_session(&Secret::new(key)).await;
        ended.unwrap();
        let before = town.rows().await;
        for (action, version, page) in pages {
            let request = ben.form(action, &fields(&page, action, version));
            let says = ben.browser.send(request).await;
            assert_eq!((says.status, says.host.as_str()), (403, MANAGE), "{action}");
            assert!(
                says.text().contains("not signed in here"),
                "{}",
                says.text()
            );
            assert_eq!(town.rows().await, before, "{action}");
        }
    });
}

/// It was sent while there was an AI. "Your wish was not sent" would not be true.
#[test]
fn a_wish_that_is_there_counts_also_without_an_ai() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        ben.sends(&form, CLOCK).await;
        town.starts_with(|ports| ports.ai = None).await;
        let before = town.rows().await;
        is(&ben.sends(&form, CLOCK).await, "in line, it is next");
        for other in [STEPS, ""] {
            is(&ben.sends(&form, other).await, "sent without an AI");
        }
        assert_eq!(town.rows().await, before);
    });
}

/// What they saved in the trial goes away with the wish, so the question says that. The one from before the trial
/// didn't, and it is no yes to it.
#[test]
fn nobody_loses_a_trial_without_having_read_it() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        ana.sends(&page, STEPS).await;
        let early = ana.chooses(&page, "colours").await;
        reads(&early, "another app of theirs ends the wish");
        town.builds().await;
        let before = town.rows().await;
        let question = ana.presses(&early, "/use").await;
        reads(&question, "another app ends what they try");
        assert_eq!(town.rows().await, before);
        is(&ana.presses(&question, "/use").await, "their own app");
        assert_eq!(town.row(ANA).await.stored_trial(), None);
    });
}

/// Nobody has tidied up yet, so the ledger still calls the old trial open. The page is about the newer wish.
#[test]
fn an_old_trial_does_not_hide_what_became_of_a_newer_wish() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        town.builds().await;
        town.stage().clock.pass(8 * 24 * 3600);
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        is(&page, "the trial is over");
        ben.sends(&page, SCRIPTS).await;
        town.builds().await;
        assert_eq!(town.made().await[0].state, WishState::Trying);
        let page = ben.opens("/").await;
        is(&page, "not built");
        assert_eq!(typed(&page), SCRIPTS);
    });
}

/// Its row says that it was not built. Only why, nobody can say, because somebody took its operation back by hand.
#[test]
fn a_wish_that_has_ended_does_not_end_again() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, SCRIPTS).await;
        town.builds().await;
        let wish = town.made().await.pop().unwrap();
        assert_eq!(wish.state, WishState::NotBuilt);
        let (ledger, build) = (&town.stage().ledger, operation(wish.id.as_str()));
        let taken_back = ledger.set_state(&build, OperationState::Undone).await;
        taken_back.unwrap();
        is(&ben.opens("/").await, "no answer from the stores");
        is(&ben.chooses(&old, "main").await, "the normal app");
    });
}

/// A wish is made for the app that they use. At the same moment, they leave that app in another tab.
#[test]
fn no_wish_is_made_for_an_app_that_they_leave() {
    let scene = |order: &mut Order, leaves_first: bool| {
        play(async {
            let town = Town::new().await;
            town.stage().moves_to(ANA, "steps").await;
            let mut ana = town.signs_in(ANA).await;
            let page = ana.opens("/").await;
            let leaves = ana.form("/use", &fields(&page, "/use", Some("main")));
            let mut presses = [ana.wish(&page, CLOCK), leaves];
            if leaves_first {
                presses.reverse();
            }
            town.both(order, presses).await;
            let made = town.made().await;
            assert_eq!(made.len(), 1, "{made:?}");
            assert_eq!(made[0].parent, *town.row(ANA).await.version());
            is(&ana.opens("/").await, "in line, it is next");
        });
    };
    // The first one has the lock before any call that `order` can hold back.
    for leaves_first in [false, true] {
        in_every_order(|order| scene(order, leaves_first));
    }
}

/// The stores don't answer when Ana presses. That is no reason for Ben to wait.
#[test]
fn trouble_of_one_person_holds_up_nobody_else() {
    play(async {
        for action in ["/wish", "/use"] {
            let town = Town::new().await;
            let (mut ana, mut ben) = (town.signs_in(ANA).await, town.signs_in(BEN).await);
            let (hers, his) = (ana.opens("/").await, ben.opens("/").await);
            let presses = match action {
                "/wish" => ana.wish(&hers, CLOCK),
                _ => ana.form(action, &fields(&hers, action, Some("steps"))),
            };
            town.outside.forget();
            // The first call is the one about her session.
            town.outside.trouble(1, Trouble::CrashBefore);
            let mut hangs = pin!(town.answers(presses));
            tokio::select! {
                page = &mut hangs => panic!("{action} was answered: {}", page.html),
                () = settle() => assert_eq!(town.outside.calls().len(), 2, "{action}"),
            }
            tokio::select! {
                page = town.answers(ben.wish(&his, STEPS)) => assert_eq!(page.status, 303),
                () = settle() => panic!("he waits for her {action}"),
            }
        }
    });
}

/// It could press all day, and their own buttons would have to wait for it each time.
#[test]
fn a_foreign_page_holds_up_nobody() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        for (way, change) in FROM_ELSEWHERE {
            let mut request = ana.form("/use", &fields(&page, "/use", Some("steps")));
            change(&mut request);
            town.outside.forget();
            assert_eq!(town.answers(request).await.status, 403, "{way}");
            assert_eq!(town.outside.calls(), ["session"], "{way}");
        }
    });
}

/// The whole way, from whoever mounts the program to the form.
#[test]
fn the_note_of_whoever_runs_the_program_stands_at_the_form() {
    play(async {
        let note = "The answers were recorded.\nNothing leaves this computer.";
        let town = Town::with(|ports| {
            ports.ai.as_mut().unwrap().note = Some(note.to_owned());
        })
        .await;
        let page = town.signs_in(BEN).await.opens("/").await;
        let shown = "<div id=\"ai\"><p>The answers were recorded.</p><p>Nothing leaves this computer.</p></div>";
        assert!(page.html.contains(shown), "{}", page.html);
    });
}
