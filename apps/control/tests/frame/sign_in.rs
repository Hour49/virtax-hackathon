//! Who somebody is: the list of invented people, the session and its cookie.

use crate::browser::{APP, Browser, NASTY, Ours, TRY, people, selector};
use crate::stage::{ANA, play};
use control::frame::{SIGN_IN, SIGN_OUT, TestPerson};
use yours_core::access::Role;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_testkit::build::person;
use yours_testkit::live::{LiveCall, LiveFault};

#[test]
fn a_visitor_chooses_one_of_the_test_people_and_nothing_else() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        let page = visitor.open(APP, "/").await;
        assert_eq!(page.status, 200);
        assert!(!page.has_frame(), "nobody is signed in: {}", page.html);
        let field = format!("form[action=\"{SIGN_IN}\"] [name=\"person\"][value]");
        let options = format!("{field}, form[action=\"{SIGN_IN}\"] select[name=\"person\"] option");
        let ids: Vec<_> = people().iter().map(|one| one.id.to_string()).collect();
        assert_eq!(page.all(&options, "value"), ids);
        for one in people() {
            assert!(page.text().contains(&one.name), "{}", one.name);
        }
        // No view was opened for a stranger, and no machine was asked for.
        assert!(ours.stage.watch.leases().is_empty());
        for id in ["", "teacher-1", "nobody", NASTY] {
            let answer = visitor.signs_in(id).await;
            assert_eq!(answer.status, 403, "{id}");
            assert_eq!(visitor.person(APP).await, None, "{id}");
        }
    });
}

/// Ten equal buttons say nothing about who is who. A group without people is left out.
#[test]
fn the_people_are_grouped_by_what_they_are_in_the_school() {
    play(async {
        let one = |id: &str, role| TestPerson {
            id: person(id),
            name: format!("The name of {id}"),
            role,
            about: None,
        };
        let mut all = vec![
            one("teacher-2", Role::Teacher),
            one("parent-1", Role::Parent),
            one("pupil-2", Role::Pupil),
            one("teacher-1", Role::Teacher),
            one("pupil-1", Role::Pupil),
        ];
        let groups = [
            ("Pupils", vec!["pupil-2", "pupil-1"]),
            ("Teachers", vec!["teacher-2", "teacher-1"]),
            ("Parents", vec!["parent-1"]),
        ];
        for left in [3, 2] {
            let ours = Ours::with(|settings| settings.people.clone_from(&all)).await;
            let mut visitor = ours.browser();
            let page = visitor.open(APP, "/").await;
            let (parsed, form) = (page.parsed(), format!("form[action=\"{SIGN_IN}\"]"));
            let group = selector(&format!("{form} fieldset"));
            let (legend, button) = (selector("legend"), selector("button[name=\"person\"]"));
            let mut found = vec![];
            for group in parsed.select(&group) {
                let legend = group.select(&legend).next().unwrap();
                let buttons = group.select(&button).map(|button| {
                    let id = button.attr("value").unwrap();
                    let name = button.text().collect::<String>();
                    assert_eq!(name, format!("The name of {id}"));
                    id.to_owned()
                });
                found.push((
                    legend.text().collect::<String>(),
                    buttons.collect::<Vec<_>>(),
                ));
            }
            let expected = groups[..left].iter();
            let expected = expected.map(|(name, ids)| {
                let ids = ids.iter().map(|id| (*id).to_owned());
                ((*name).to_owned(), ids.collect::<Vec<_>>())
            });
            assert_eq!(found, expected.collect::<Vec<_>>());
            // Each button still works.
            assert!(visitor.signs_in("pupil-1").await.has_frame());
            all.retain(|one| one.role != Role::Parent);
        }
    });
}

#[test]
fn signing_in_opens_a_session_for_a_week() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let page = ana.signs_in(ANA).await;
        assert_eq!((page.status, page.path.as_str()), (200, "/"));
        assert!(page.has_frame() && page.text().contains("Ana Mără"));
        let session = ana.session(APP).await.unwrap();
        assert_eq!(session.person.as_str(), ANA);
        let week = 7 * 24 * 60 * 60;
        assert_eq!(session.until, ours.stage.clock.now().plus(week));
        ours.stage.clock.pass(week - 1);
        assert!(ana.open(APP, "/").await.has_frame());
        ours.stage.clock.pass(1);
        let later = ana.open(APP, "/").await;
        assert!(!later.has_frame());
        later.form_id(SIGN_IN);
    });
}

/// Nobody knows who they are yet, so a limit for them would be a limit for everybody.
#[test]
fn a_crowd_of_strangers_pushes_nobody_out_of_the_sign_in() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let form = ana.open(APP, "/").await.form_id(SIGN_IN);
        for _ in 0..5000 {
            let answer = ours.frame.answer(ours.browser().get(APP, "/")).await;
            assert_eq!(answer.status(), 200);
        }
        let fields = [(control::frame::FORM_ID, form.as_str()), ("person", ANA)];
        assert!(ana.send(ana.post(APP, SIGN_IN, &fields)).await.has_frame());
    });
}

/// One page is enough to sign in again and again: a script leaves out the cookie of the session before, so nothing
/// ends that one. Each is a row in the live database.
#[test]
fn a_stranger_can_not_leave_sessions_without_end() {
    play(async {
        let ours = Ours::new().await;
        let mut stranger = ours.browser();
        let form = stranger.open(APP, "/").await.form_id(SIGN_IN);
        let fields = [(control::frame::FORM_ID, form.as_str()), ("person", ANA)];
        let mut keys = std::collections::BTreeSet::new();
        for _ in 0..11_000 {
            let answer = ours
                .frame
                .answer(stranger.post(APP, SIGN_IN, &fields))
                .await;
            for cookie in answer.headers().get_all("set-cookie") {
                let pair = cookie.to_str().unwrap().split(';').next().unwrap();
                keys.insert(pair.split_once('=').unwrap().1.to_owned());
            }
        }
        let now = ours.stage.clock.now();
        let mut open = 0;
        for key in keys {
            let key = yours_core::secret::Secret::new(key);
            open += usize::from(ours.stage.live.session(&key, now).await.unwrap().is_some());
        }
        assert_eq!(open, 10_000, "after 11,000 requests of one stranger");
    });
}

/// A key from before the sign-in could be known to somebody else.
#[test]
fn every_sign_in_has_a_new_key_and_ends_the_old_session() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        visitor.signs_in(ANA).await;
        let old = visitor.session(APP).await.unwrap().key;
        let page = visitor.submits("/", SIGN_OUT, &[]).await;
        assert!(!page.has_frame());
        let now = ours.stage.clock.now();
        let live = &ours.stage.live;
        assert!(live.session(&old, now).await.unwrap().is_none());
        visitor.signs_in(ANA).await;
        let new = visitor.session(APP).await.unwrap().key;
        assert_ne!(old.expose(), new.expose());
        // The old cookie of a second browser opens nothing.
        let mut other = ours.browser();
        other.cookies.clone_from(&visitor.cookies);
        for value in other.cookies.get_mut(APP).unwrap().values_mut() {
            if value == new.expose() {
                value.clone_from(old.expose());
            }
        }
        assert!(!other.open(APP, "/").await.has_frame());
    });
}

/// `try` and `manage` have the same session, so it ends there too.
#[test]
fn signing_out_ends_the_session_everywhere() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "steps").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        assert!(ana.open(TRY, "/").await.has_frame());
        ana.submits("/", SIGN_OUT, &[]).await;
        for host in [APP, TRY] {
            assert!(!ana.open(host, "/").await.has_frame(), "{host}");
            assert_eq!(ana.person(host).await, None, "{host}");
        }
    });
}

/// "We don't know" is not "nobody is signed in": the page says that it failed, and keeps the cookie.
#[test]
fn a_store_that_fails_signs_nobody_in_or_out() {
    play(async {
        let ours = Ours::new().await;
        let faults = &ours.stage.live.faults;
        let mut ana = ours.browser();
        faults.next(LiveCall::Session, LiveFault::Fails);
        let failed = ana.signs_in(ANA).await;
        assert_eq!(failed.status, 502, "{}", failed.html);
        assert!(!failed.has_frame());
        ana.signs_in(ANA).await;
        let before = ana.cookies.clone();
        faults.next(LiveCall::Session, LiveFault::Fails);
        let failed = ana.open(APP, "/").await;
        assert_eq!(failed.status, 502, "{}", failed.html);
        assert!(!failed.has_frame());
        assert_eq!(ana.cookies, before);
        assert!(ana.open(APP, "/").await.has_frame());
        // The person hears that they may still be signed in.
        let form = ana.open(APP, "/").await.form_id(SIGN_OUT);
        let request = ana.post(APP, SIGN_OUT, &[(control::frame::FORM_ID, &form)]);
        // The first question to the store is who this is, the second one ends the session.
        for calls in 0..2 {
            for _ in 0..calls {
                ana.open(APP, "/").await;
            }
            faults.next(LiveCall::Session, LiveFault::Fails);
            let failed = ana.send(request.clone()).await;
            assert_eq!(failed.status, 502, "{}", failed.html);
            assert_eq!(ana.person(APP).await.as_deref(), Some(ANA));
        }
    });
}

/// A page on a neighbour address can plant cookies with any bytes on most hosts.
#[test]
fn cookies_of_somebody_else_change_nothing() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        let cookie = ana.get(APP, "/").headers()["cookie"].clone();
        let foreign: [&[u8]; 5] = ["a=é".as_bytes(), b"\xff\xfe=\x80", b"no value", b"=", b""];
        for one in foreign {
            for both in [[one, cookie.as_bytes()], [cookie.as_bytes(), one]] {
                let mut request = ana.get(APP, "/");
                let both = http::HeaderValue::from_bytes(&both.join(&b"; "[..])).unwrap();
                request.headers_mut().insert("cookie", both);
                assert!(ana.send(request).await.has_frame(), "{one:?}");
            }
        }
    });
}
