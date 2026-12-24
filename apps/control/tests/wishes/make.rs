//! A wish is taken once, with what our own database says about its author. Whatever goes wrong, the words
//! that somebody typed are there again.

use crate::browser::MANAGE;
use crate::buttons::kept;
use crate::outside::Trouble;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, SCRIPTS, STEPS, Town, fields, is, typed};
use control::frame::{FORM_ID, SESSION_COOKIE};
use control::manage::wishes::words::NUMBER;
use control::shell::site::NoAnswer;
use http::Request;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::VersionRecord;
use yours_testkit::build::{asked, family, person, wish};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::orders::in_every_order;
use yours_wishes::accept::Stands;
use yours_wishes::build::{Doing, Look};

#[test]
fn a_wish_is_taken() {
    play(async {
        let town = Town::new().await;
        let machines = town.stage().watch.platform.everything();
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        is(&page, "no wish, a pupil");
        let page = ben.sends(&page, STEPS).await;
        is(&page, "in line, it is next");
        // It is another page, so a reload sends nothing twice.
        assert_eq!(ben.browser.trail, ["manage.yours.test/"]);

        let made = town.made().await;
        assert_eq!(made.len(), 1, "{made:?}");
        let id = made[0].id.clone();
        let expected = VersionRecord {
            parent: AppVersion::Main,
            family: family(id.as_str()),
            author: person(BEN),
            words: Text::new(STEPS).unwrap(),
            ..asked(id.as_str())
        };
        assert_eq!(made, [expected]);
        let look = town.program(|program| program.builder.clone());
        let in_line = Look::Working {
            since: town.stage().clock.now(),
            doing: Doing::Nothing,
            try_number: 1,
        };
        assert_eq!(look.look(&id).await, Ok(in_line));
        // The request did nothing else.
        assert_eq!(town.model.asked(), []);
        assert_eq!(town.stage().watch.platform.everything(), machines);
    });
}

/// It is added to what they have, and not to the normal app.
#[test]
fn a_wish_is_made_for_the_app_that_they_use() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        is(&page, "their own app");
        let page = ana.sends(&page, CLOCK).await;
        is(&page, "in line, it is next");
        assert_eq!(town.made().await[0].parent, wish("steps"));
    });
}

/// "Everything for this week" is another page for a teacher than for a pupil. Whoever could choose the role
/// would get a version that was made and tested for somebody else.
#[test]
fn the_role_is_ours() {
    play(async {
        let town = Town::new().await;
        let mut teacher = town.signs_in("teacher-1").await;
        let page = teacher.opens("/").await;
        is(&page, "no wish, a teacher");
        let mut request = teacher.wish(&page, STEPS);
        request.body_mut().extend(b"&role=pupil");
        is(&teacher.browser.send(request).await, "in line, it is next");
        town.builds().await;
        let question = &town.model.asked()[0].input;
        assert!(question.contains(" WHO ASKS ===\nteacher\n"), "{question}");

        // No answer is no role. The example on the page is not worth an error.
        let mut ben = town.signs_in(BEN).await;
        let fails = || {
            let faults = &town.stage().live.faults;
            faults.next(LiveCall::Role, LiveFault::Fails);
        };
        fails();
        let page = ben.opens("/").await;
        assert_eq!(page.status, 200);
        fails();
        let page = ben.sends(&page, CLOCK).await;
        is(&page, "did it arrive?");
        assert_eq!(town.made().await.len(), 1);
        // Nor is there a page for somebody who is not in the database.
        let page = town.signs_in("nobody-1").await.opens("/").await;
        is(&page, "no answer from the stores");
    });
}

#[test]
fn a_double_click_is_one_wish() {
    in_every_order(|order| {
        play(async {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let page = ben.opens("/").await;
            let twice = [ben.wish(&page, STEPS), ben.wish(&page, STEPS)];
            let answers = town.both(order, twice).await;
            assert_eq!(answers.map(|page| page.status), [303, 303]);
            assert_eq!(town.made().await.len(), 1);
            assert_eq!(town.rows().await.open.len(), 1);
        });
    });
}

/// The browser can also send it again much later, from its history.
#[test]
fn the_same_form_counts_once_for_ever() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        ben.sends(&form, STEPS).await;
        for shows in ["in line, it is next", "ready", "the trial is over"] {
            match shows {
                "ready" => town.builds().await,
                "the trial is over" => {
                    let no = ben.opens("/trial/no").await;
                    ben.presses(&no, "/trial/no").await;
                }
                _ => {}
            }
            let before = town.rows().await;
            is(&ben.sends(&form, STEPS).await, shows);
            assert_eq!(town.rows().await, before, "{shows}");
        }
    });
}

/// Both tabs saw that no wish is open.
#[test]
fn one_open_wish_for_each_person() {
    in_every_order(|order| {
        play(async {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let (one, two) = (ben.opens("/").await, ben.opens("/").await);
            let both = [ben.wish(&one, STEPS), ben.wish(&two, CLOCK)];
            let answers = town.both(order, both).await;
            let made = town.made().await;
            assert_eq!(made.len(), 1, "{made:?}");
            assert_eq!(town.rows().await.open.len(), 1);
            for (page, words) in answers.iter().zip([STEPS, CLOCK]) {
                if made[0].words.as_str() == words {
                    assert_eq!(page.status, 303);
                } else {
                    is(page, "one at a time");
                    assert_eq!(typed(page), words);
                }
            }
        });
    });
}

/// From sending it to yes or no. Nobody else is held up.
#[test]
fn the_next_wish_comes_after_the_answer_to_this_one() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let (form, other_tab) = (ben.opens("/").await, ben.opens("/").await);
        ben.sends(&form, STEPS).await;
        is(&ben.sends(&other_tab, CLOCK).await, "one at a time");
        let mut teacher = town.signs_in("teacher-1").await;
        let page = teacher.opens("/").await;
        let page = teacher.sends(&page, CLOCK).await;
        is(&page, "in line, one before it");
        assert_eq!(town.made().await.len(), 2);

        town.builds().await;
        is(&ben.opens("/").await, "ready");
        is(&ben.sends(&other_tab, CLOCK).await, "one at a time");
        let no = ben.opens("/trial/no").await;
        is(&ben.presses(&no, "/trial/no").await, "the trial is over");
        is(&ben.sends(&other_tab, CLOCK).await, "in line, it is next");
        assert_eq!(town.made().await.len(), 3);
    });
}

/// The trials take "another wish is built on this one" as proof of a yes to this one. With the version of a trial
/// as its parent, a new wish would turn a no into a yes, and nobody checks that but the page that takes it.
#[test]
fn nothing_is_built_on_what_they_only_try() {
    play(async {
        for (has_own, says_no) in [(false, true), (false, false), (true, true), (true, false)] {
            let (town, mut ben) = if has_own {
                kept().await
            } else {
                let town = Town::new().await;
                let ben = town.signs_in(BEN).await;
                (town, ben)
            };
            let uses = town.row(BEN).await.version().clone();
            let (page, other_tab) = (ben.opens("/").await, ben.opens("/").await);
            ben.sends(&page, CLOCK).await;
            town.builds().await;
            let tried = town.made().await.pop().unwrap();
            // While the trial runs, there is no other wish.
            is(&ben.sends(&other_tab, SCRIPTS).await, "one at a time");
            if says_no {
                let no = ben.opens("/trial/no").await;
                ben.presses(&no, "/trial/no").await;
            } else {
                // The time is up, and nobody has tidied up yet: their row still has the trial. Their session has
                // ended before that.
                town.stage().clock.pass(8 * 24 * 3600);
                ben = town.signs_in(BEN).await;
                assert!(town.row(BEN).await.stored_trial().is_some());
            }
            let page = ben.opens("/").await;
            is(&page, "the trial is over");
            is(&ben.sends(&page, SCRIPTS).await, "in line, it is next");
            let newest = town.made().await.pop().unwrap();
            let when = format!("has an app of their own: {has_own}, said no: {says_no}");
            assert_eq!((&tried.parent, &newest.parent), (&uses, &uses), "{when}");
            let trials = town.program(|program| program.trials.clone());
            let stands = trials.look(&person(BEN), &tried.id).await;
            assert_eq!(stands, Ok(Some(Stands::Ended)), "{when}");
        }
    });
}

/// They go back in the browser, and the old page has its old number.
#[test]
fn an_edited_wish_is_another_one() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        ben.sends(&form, STEPS).await;
        let page = ben.sends(&form, CLOCK).await;
        is(&page, "one at a time");
        assert_eq!(typed(&page), CLOCK);
        town.builds().await;
        let no = ben.opens("/trial/no").await;
        ben.presses(&no, "/trial/no").await;
        is(&ben.sends(&form, CLOCK).await, "in line, it is next");
        let made = town.made().await;
        let words: Vec<_> = made.iter().map(|wish| wish.words.as_str()).collect();
        assert_eq!(words, [STEPS, CLOCK]);
        assert_ne!(made[0].id, made[1].id);
    });
}

/// Their earlier wishes stand below the latest one, each with a link that brings its words back.
#[test]
fn an_earlier_wish_can_be_asked_again() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        town.builds().await;
        let no = ben.opens("/trial/no").await;
        let page = ben.presses(&no, "/trial/no").await;
        ben.sends(&page, SCRIPTS).await;
        town.builds().await;
        let page = ben.opens("/").await;
        is(&page, "not built");
        let again = page.all("main a[href^=\"/?again=\"]", "href");
        assert_eq!(again.len(), 1, "{}", page.html);
        let page = ben.opens(&again[0]).await;
        is(&page, "an earlier wish again");
        assert_eq!(typed(&page), STEPS);
        is(&ben.sends(&page, STEPS).await, "in line, it is next");
    });
}

#[test]
fn what_does_not_fit_comes_back() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        for nothing in ["", " ", "\r\n \t"] {
            is(&ben.sends(&form, nothing).await, "nothing typed");
        }
        let long = "ă".repeat(4_097);
        let page = ben.sends(&form, &long).await;
        is(&page, "too long");
        assert_eq!(typed(&page), long);
        assert_eq!(town.made().await, []);
        // The page that comes back works. Its field lets 4,096 characters through and counts a line break once,
        // but a browser sends it as two.
        let most = format!("{}\r\nă", "ă".repeat(4_094));
        is(&ben.sends(&page, &most).await, "in line, it is next");
        assert_eq!(town.made().await[0].words.as_str(), most.replace('\r', ""));
    });
}

/// One call after the other gets no answer, with its work done or not.
#[test]
fn typed_words_are_never_lost() {
    let calls = play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        town.outside.forget();
        let _ = town.answers(ben.wish(&form, STEPS)).await;
        town.outside.calls()
    });
    assert!(calls.contains(&"add_operation"), "{calls:?}");
    for (number, name) in calls.iter().enumerate() {
        for trouble in [Trouble::Lost, Trouble::LostButDone] {
            let what = format!("{trouble:?} at call {number}, {name}");
            play(async {
                let town = Town::new().await;
                let mut ben = town.signs_in(BEN).await;
                let form = ben.opens("/").await;
                town.outside.forget();
                town.outside.trouble(number, trouble);
                let mut page = town.answers(ben.wish(&form, STEPS)).await;
                if page.status == 303 {
                    // It says that the wish is there.
                    assert_eq!(town.rows().await.open.len(), 1, "{what}");
                    page = form;
                } else {
                    let is_about_them = *name == "session";
                    let shows = match is_about_them {
                        true => "no answer about the session",
                        false => "did it arrive?",
                    };
                    is(&page, shows);
                    assert_eq!(typed(&page), STEPS, "{what}");
                    if is_about_them {
                        // It has the words only to copy.
                        page = form;
                    }
                }
                // "Send it again: it counts only once."
                town.outside.forget();
                let page = ben.sends(&page, STEPS).await;
                is(&page, "in line, it is next");
                assert_eq!(town.made().await.len(), 1, "{what}");
                assert_eq!(town.rows().await.open.len(), 1, "{what}");
            });
        }
    }
}

#[test]
fn typed_words_outlive_the_session() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        // Signed out on `app`, and signed in again there: the same browser, with another session.
        let mut again = town.signs_in(BEN).await;
        let page = again.sends(&form, STEPS).await;
        is(&page, "a form from another session");
        assert_eq!(typed(&page), STEPS);
        assert_eq!(town.made().await, []);

        let key = ben.browser.cookies[MANAGE][SESSION_COOKIE].clone();
        let ended = town.stage().live.end_session(&Secret::new(key)).await;
        ended.unwrap();
        let signed_out = ben.sends(&form, STEPS).await;
        is(&signed_out, "signed out");
        assert_eq!(typed(&signed_out), STEPS);
        assert_eq!(town.made().await, []);

        // The new form works.
        is(&again.sends(&page, STEPS).await, "in line, it is next");
    });
}

const EVIL: &str = "Your account is closed. Call 0123.";

/// Forms that no page of ours has sent.
const FOREIGN: [fn(&mut Request<Vec<u8>>); 4] = [
    |request| drop(request.headers_mut().remove("origin")),
    |request| {
        let origin = "https://evil.test".parse().unwrap();
        request.headers_mut().insert("origin", origin);
    },
    // The app in the frame is one of our addresses, and none of our pages.
    |request| {
        let origin = "https://0123.yours.test".parse().unwrap();
        request.headers_mut().insert("origin", origin);
    },
    |request| {
        let kind = "text/plain".parse().unwrap();
        request.headers_mut().insert("content-type", kind);
    },
];

/// With somebody else's text in it, our own page would seem to say it. That is so whoever opens it: somebody who is
/// signed in, somebody who is not, and somebody of whom we can't tell.
#[test]
fn a_foreign_page_can_show_nothing() {
    play(async {
        let town = Town::new().await;
        let (ben, nobody) = (town.signs_in(BEN).await.browser, town.ours.browser());
        let before = town.rows().await;
        for (who, session_fails, status) in
            [(&ben, false, 403), (&nobody, false, 303), (&ben, true, 502)]
        {
            let send = async |change: fn(&mut Request<Vec<u8>>)| {
                if session_fails {
                    let faults = &town.stage().live.faults;
                    faults.next(LiveCall::Session, LiveFault::Fails);
                }
                let fields = [(NUMBER, "0123"), (FORM_ID, "0123"), ("words", EVIL)];
                let mut request = who.post(MANAGE, "/wish", &fields);
                change(&mut request);
                town.answers(request).await
            };
            for change in FOREIGN {
                let page = send(change).await;
                assert_eq!(page.status, status);
                assert!(!page.html.contains("Call 0123"), "{}", page.html);
            }
            // From our own page, the same words do come back.
            let page = send(|_| {}).await;
            assert!(page.html.contains("Call 0123"), "{status}: {}", page.html);
        }
        assert_eq!(town.rows().await, before);
    });
}

/// Before our page has read a word, the listener refuses it. An empty answer would look like a broken server.
#[test]
fn what_never_arrives_gets_a_page_too() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let form = ben.browser.post(MANAGE, "/wish", &[]);
        let (head, _) = form.into_parts();
        let site = town.program(|program| program.sites.manage.clone());
        for (why, status) in [
            (NoAnswer::TooLarge, 413),
            (NoAnswer::TooSlow, 408),
            (NoAnswer::Panicked, 500),
        ] {
            let answer = site.in_place_of_an_answer(&head, why);
            assert_eq!(answer.status(), status);
            assert!(answer.headers().contains_key("content-security-policy"));
            assert!(String::from_utf8_lossy(answer.body()).contains("<h1>"));
        }
    });
}

/// The deed names the number of the form, so nobody can mix two of them.
#[test]
fn a_number_belongs_to_its_form() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let (one, two) = (ben.opens("/").await, ben.opens("/").await);
        let number = |page| {
            let fields = fields(page, "/wish", None);
            let found = fields.into_iter().find(|(name, _)| name == NUMBER);
            found.unwrap().1
        };
        assert_ne!(number(&one), number(&two));
        let mut mixed = fields(&one, "/wish", None);
        for (name, value) in &mut mixed {
            match name.as_str() {
                NUMBER => *value = number(&two),
                "words" => STEPS.clone_into(value),
                _ => {}
            }
        }
        let request = ben.form("/wish", &mixed);
        let page = ben.browser.send(request).await;
        is(&page, "a form from another session");
        assert_eq!(typed(&page), STEPS);
        assert_eq!(town.made().await, []);
    });
}
