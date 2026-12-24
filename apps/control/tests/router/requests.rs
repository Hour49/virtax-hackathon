//! One request, from the address to the answer (spec 03, "A request").

use crate::stage::{ANA, BEN, Plan, Stage, all, hello, html, play, settle, text};
use control::router::{OurPage, Saves, Show, Typed};
use http::HeaderValue;
use std::time::Duration;
use tokio::time::Instant;
use yours_core::formats::pass::MAX_LIFE;
use yours_core::ids::Hash;
use yours_core::lease::GivenBack;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::router::PageGate;
use yours_core::serves::{AppVersion, Serves};
use yours_testkit::build::{main_app, person, release, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault, private};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

const APP: &str = "the main app of release-1";

/// Golden path 1. The others stay on the main app.
#[test]
fn two_people_open_the_same_page_and_see_two_versions() {
    play(async {
        let stage = Stage::new().await;
        let steps = stage.moves_to(ANA, "steps").await;
        let colours = stage.moves_to(BEN, "colours").await;
        let ana = stage.opens(ANA, Show::Current).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let teacher = stage.opens("teacher-1", Show::Current).await;
        assert_eq!(ana.shows("/homework").await, "steps");
        assert_eq!(ben.shows("/homework").await, "colours");
        assert_eq!(teacher.shows("/homework").await, APP);
        let forks = [
            private(&version("steps"), &person(ANA), steps),
            private(&version("colours"), &person(BEN), colours),
            main_app("release-1"),
        ];
        assert_eq!(stage.watch.leases(), forks);
        stage.watch.assert_clean();
    });
}

/// Whatever their browser sends, and also while others have versions.
#[test]
fn a_person_without_a_version_never_starts_a_fork() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let ben = stage.opens(BEN, Show::Current).await;
        for (name, value) in [
            ("x-app-version", "steps"),
            ("x-app-person", ANA),
            ("x-app-pass", "pass-1"),
            ("x-forwarded-host", "try.yours.test"),
            ("authorization", "Bearer steps"),
        ] {
            let mut request = ben.page("/?version=steps&person=pupil-1");
            request.headers_mut().insert(name, value.parse().unwrap());
            assert_eq!(text(&stage.ask(request).await), APP, "{name}");
        }
        let form = ben.form().await;
        ben.post("/steps", &format!("version=steps&_form_id={form}"))
            .await;
        let leases = stage.watch.leases();
        assert_eq!(leases.len(), 7);
        assert!(leases.iter().all(|one| *one == main_app("release-1")));
        let sent = stage.watch.sent();
        assert!(sent.iter().all(|one| one.page.pass.person == person(BEN)));
        stage.watch.assert_clean();
    });
}

#[test]
fn the_pass_says_who_asks_for_what_and_until_when() {
    play(async {
        let stage = Stage::new().await;
        let epoch = stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        tab.shows("/").await;
        let first = stage.last_sent();
        let pass = &first.page.pass;
        assert_eq!(pass.person, person(ANA));
        assert_eq!(pass.app_version, wish("steps"));
        assert_eq!((pass.epoch, &pass.release), (epoch, &release("release-1")));
        assert!(!first.page.may_write);
        assert_eq!(first.page.form, None);

        tab.shows("/").await;
        let second = stage.last_sent();
        assert_ne!(second.page.pass.action, pass.action);
        assert_ne!(
            second.header("x-app-form-id"),
            first.header("x-app-form-id")
        );
        // The watch looks at the machine, the lease and the request ID of every pass.
        stage.watch.assert_clean();
    });
}

/// `contracts/pass`, "Action identity". The hash was made with Python's hashlib, not with our code.
#[test]
fn the_action_of_a_save_is_the_hash_of_what_was_sent() {
    let known = concat!(
        r#"["00000000000000000000000000000001","POST","/a%2Fb?x=1&y=%C3%A9","#,
        r#""X2Zvcm1faWQ9MDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDEmdGV4dD1hK2I_"]"#
    );
    let body = "_form_id=00000000000000000000000000000001&text=a+b?";
    let hash = action(
        "00000000000000000000000000000001",
        "/a%2Fb?x=1&y=%C3%A9",
        body,
    );
    assert_eq!(hash, Hash::of(known.as_bytes()));
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let path = "/a%2Fb?x=1&y=%C3%A9";
        let body = format!("_form_id={form}&text=a+b%3F&text=%c3%A9");
        assert_eq!(tab.post(path, &body).await.status(), 200);
        let sent = stage.last_sent();
        assert_eq!(sent.request.path, path);
        assert_eq!(sent.request.body, body.as_bytes());
        assert_eq!(sent.page.pass.action.0, action(&form, path, &body));
        assert!(sent.page.may_write);
        stage.watch.assert_clean();
    });
}

pub fn action(form: &str, path: &str, body: &str) -> Hash {
    let parts = [form, "POST", path, &base64(body.as_bytes())];
    Hash::of(serde_json::to_string(&parts).unwrap().as_bytes())
}

/// The URL alphabet without `=`.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let byte = |number: usize| u32::from(part.get(number).copied().unwrap_or_default());
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for number in 0..=part.len() {
            let letter = bits >> (18 - 6 * number) & 63;
            text.push(char::from(LETTERS[letter as usize]));
        }
    }
    text
}

/// The clock of the passes moves on while the machine starts. The watch refuses an old pass.
#[test]
fn the_pass_is_signed_after_the_wait() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.machines_take(Duration::from_secs(9));
        let asks = tokio::spawn(async move { tab.get("/").await });
        settle().await;
        stage.clock.pass(MAX_LIFE);
        assert_eq!(text(&asks.await.unwrap()), APP);
        stage.watch.assert_clean();
    });
}

#[test]
fn a_machine_gets_ten_seconds() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.machines_take(Duration::from_secs(11));
        let begin = Instant::now();
        let answer = tab.get("/").await;
        assert_eq!(stage.ours(&answer), OurPage::Starting { typed: None });
        assert_eq!(begin.elapsed().as_secs(), 10);
        assert!(stage.watch.sent().is_empty());
        stage.watch.machines_take(Duration::from_secs(9));
        assert_eq!(tab.shows("/").await, "steps");
        stage.watch.assert_clean();
    });
}

#[test]
fn a_machine_that_is_not_there_has_a_page_of_ours() {
    let starting = |typed| OurPage::Starting { typed };
    let failed = |typed| OurPage::Failed {
        offers_normal_app: true,
        typed,
    };
    type Says<'a> = &'a dyn Fn(Option<Typed>) -> OurPage;
    let answers: [(FleetFault, Says<'_>); 4] = [
        (FleetFault::Full, &starting),
        (FleetFault::StillStarting, &starting),
        (FleetFault::CannotStart, &failed),
        (FleetFault::Lost, &failed),
    ];
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        for (fault, page) in answers {
            stage.fleet.faults.next(FleetCall::Lease, fault);
            let answer = tab.get("/").await;
            assert_eq!(stage.ours(&answer), page(None), "{fault:?}");
            stage.fleet.faults.next(FleetCall::Lease, fault);
            let answer = tab.post("/", &body).await;
            assert_eq!(stage.ours(&answer), page(hello()), "{fault:?}");
        }
        stage.watch.machines_take(Duration::from_secs(11));
        let answer = tab.post("/", &body).await;
        assert_eq!(stage.ours(&answer), starting(hello()));
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

/// Nobody has to press anything until the machine is there. A form that comes again could save something twice, and
/// what somebody typed would be gone.
#[test]
fn only_a_page_view_that_waits_for_its_machine_loads_itself_again() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        let starts = || {
            stage
                .fleet
                .faults
                .next(FleetCall::Lease, FleetFault::StillStarting);
        };
        for from_a_frame in [true, false] {
            starts();
            let mut request = tab.page("/days?day=1");
            if from_a_frame {
                let headers = request.headers_mut();
                headers.insert("sec-fetch-dest", HeaderValue::from_static("iframe"));
            }
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::Starting { typed: None });
            // Without an address: it is the same page again.
            assert_eq!(all(&answer, "refresh"), ["5"], "{from_a_frame}");
        }
        starts();
        let answer = tab.post("/", &body).await;
        assert_eq!(stage.ours(&answer), OurPage::Starting { typed: hello() });
        assert!(all(&answer, "refresh").is_empty(), "a form");
        // "empty" is what a script in the page asks for.
        for part in ["image", "style", "script", "font", "empty"] {
            starts();
            let mut request = tab.page("/a-part");
            let part = HeaderValue::from_static(part);
            request.headers_mut().insert("sec-fetch-dest", part);
            let answer = stage.ask(request).await;
            assert_eq!(answer.status(), 503);
            assert!(all(&answer, "refresh").is_empty(), "a part of a page");
        }
        // Loading this one again would not help.
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::Lease, FleetFault::CannotStart);
        let answer = tab.get("/").await;
        assert_eq!(answer.status(), 502);
        assert!(all(&answer, "refresh").is_empty(), "a failure");
        // And now the machine is there.
        let answer = tab.get("/").await;
        assert_eq!(text(&answer), "steps");
        assert!(all(&answer, "refresh").is_empty(), "the app");
        stage.watch.assert_clean();
    });
}

/// A broken version never locks anyone out. In the main app there is nothing to offer.
#[test]
fn a_page_that_fails_offers_the_normal_app() {
    let why = || "a planned failure".to_owned();
    let plans = [
        Plan::Page(html(500, "what went wrong inside")),
        Plan::Page(html(503, "")),
        Plan::Fails(DialError::NotReached { why: why() }),
        Plan::Fails(DialError::NoAnswer { why: why() }),
        Plan::Fails(DialError::TooLarge),
        Plan::Page(html(200, vec![b'a'; (5 << 20) + 1])),
        Plan::Never,
    ];
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        for (name, offers_normal_app) in [(ANA, true), (BEN, false)] {
            let tab = stage.opens(name, Show::Current).await;
            for plan in &plans {
                let before = stage.watch.sent().len();
                stage.watch.plan("/broken", plan.clone());
                let answer = tab.get("/broken").await;
                let page = OurPage::Failed {
                    offers_normal_app,
                    typed: None,
                };
                assert_eq!(stage.ours(&answer), page);
                assert_eq!(stage.watch.sent().len(), before + 1);
            }
        }
        stage.watch.assert_clean();
    });
}

/// "There is no such page" is the app's own answer.
#[test]
fn an_answer_of_the_app_goes_on_as_it_is() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let bytes: Vec<u8> = (0..=255).collect();
        for page in [
            html(404, "no such page"),
            html(200, bytes),
            html(200, vec![b'a'; 5 << 20]),
        ] {
            stage.watch.plan("/page", Plan::Page(page.clone()));
            let answer = tab.get("/page").await;
            assert_eq!(answer.status(), page.status);
            assert_eq!(all(&answer, "content-type"), ["text/html"]);
            assert!(*answer.body() == page.body);
        }
        let ends = stage.fleet.given_back();
        let ends = ends.iter().map(|(_, how)| *how);
        assert!(ends.eq([GivenBack::Finished; 3]));
        stage.watch.assert_clean();
    });
}

/// It may have happened, so we say so, and never send it again. When nothing was sent, we know it.
#[test]
fn a_save_is_sent_once_whatever_happens() {
    let why = || "a planned failure".to_owned();
    let unknown = OurPage::SaveUnknown {
        typed: hello().unwrap(),
    };
    let failed = OurPage::Failed {
        offers_normal_app: true,
        typed: hello(),
    };
    let plans = [
        (Plan::Page(html(500, "")), unknown.clone()),
        (
            Plan::Fails(DialError::NoAnswer { why: why() }),
            unknown.clone(),
        ),
        (Plan::Fails(DialError::TooLarge), unknown.clone()),
        (Plan::Never, unknown),
        (Plan::Fails(DialError::NotReached { why: why() }), failed),
    ];
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        for (plan, page) in plans {
            let before = stage.watch.sent().len();
            stage.watch.plan("/save", plan);
            let answer = tab
                .post("/save", &format!("_form_id={form}&text=hello"))
                .await;
            assert_eq!(stage.ours(&answer), page);
            assert_eq!(stage.watch.sent().len(), before + 1);
        }
        stage.watch.assert_clean();
    });
}

/// The app believes that the save was refused, or that all is well. Access knows better, and tells the
/// router when the page ends. The person hears it from us, whatever the app says.
#[test]
fn a_save_that_is_uncertain_or_one_too_many_has_our_page_and_not_the_apps() {
    play(async {
        let stage = Stage::new().await;
        for (name, version) in [(ANA, Some("steps")), (BEN, None)] {
            if let Some(version) = version {
                stage.moves_to(name, version).await;
            }
            let tab = stage.opens(name, Show::Current).await;
            let body = format!("_form_id={}&text=hello", tab.form().await);
            let typed = hello().unwrap();
            let ours = [
                (
                    Saves::Uncertain,
                    OurPage::SaveUnknown {
                        typed: typed.clone(),
                    },
                ),
                (Saves::TooMany, OurPage::TooManySaves { typed }),
            ];
            let mut moves_on = html(303, "");
            let next = ("location".to_owned(), "/saved".to_owned());
            moves_on.headers.push(next);
            for page in [html(200, "Saved!"), moves_on, html(403, "Not allowed.")] {
                stage.watch.plan("/save", Plan::Page(page.clone()));
                for (saves, expected) in &ours {
                    let before = stage.watch.sent().len();
                    stage.watch.saves_are(*saves);
                    let answer = tab.post("/save", &body).await;
                    assert_eq!(stage.ours(&answer), *expected);
                    assert!(all(&answer, "location").is_empty());
                    assert_eq!(stage.watch.sent().len(), before + 1);
                }
                // A page that saves nothing is not in doubt.
                assert_eq!(tab.get("/save").await.status(), page.status);

                stage.watch.saves_are(Saves::Known);
                let answer = tab.post("/save", &body).await;
                assert_eq!(answer.status(), page.status);
                assert_eq!(*answer.body(), page.body);
            }
        }
        stage.watch.assert_clean();
    });
}

/// We don't guess who somebody is: no machine is asked, not even the main app's.
#[test]
fn a_failing_database_or_ledger_asks_no_machine() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        let failed = |typed| OurPage::Failed {
            offers_normal_app: true,
            typed,
        };
        for call in [LiveCall::Session, LiveCall::Access, LiveCall::Live] {
            for fault in [LiveFault::Fails, LiveFault::Lost] {
                stage.live.faults.next(call, fault);
                let answer = tab.get("/").await;
                assert_eq!(stage.ours(&answer), failed(None), "{call:?}");
                stage.live.faults.next(call, fault);
                let answer = tab.post("/", &body).await;
                assert_eq!(stage.ours(&answer), failed(hello()), "{call:?}");
                assert_eq!(stage.live.faults.left(), 0);
            }
        }
        for fault in [LedgerFault::Fails, LedgerFault::Damaged] {
            stage.ledger.faults.next(LedgerCall::Read, fault);
            let answer = tab.get("/").await;
            assert_eq!(stage.ours(&answer), failed(None), "{fault:?}");
        }
        assert_eq!(stage.watch.leases().len(), 1);

        let key = stage.signs_in(ANA, "another").await;
        let call = LiveCall::Access;
        stage.live.faults.next(call, LiveFault::Fails);
        let refused = stage.router.view(&key, Show::Current).await;
        let error = refused.unwrap_err();
        let is_failed = matches!(
            error,
            control::router::ViewError::Store(StoreError::Failed { .. })
        );
        assert!(is_failed, "{error}");
    });
}

/// At the machine's start, and while the app works. The lease and the pass go with the visitor.
#[test]
fn a_visitor_who_leaves_leaves_nothing_open() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.watch.plan("/never", Plan::Never);
        for slow in [5, 0] {
            stage.watch.machines_take(Duration::from_secs(slow));
            let save = tab.save("/never", &format!("_form_id={form}"));
            for request in [tab.page("/never"), save] {
                let asks = stage.router.answer(request);
                let left = tokio::time::timeout(Duration::from_secs(1), asks).await;
                assert!(left.is_err());
                stage.watch.assert_clean();
            }
        }
        assert_eq!(stage.watch.sent().len(), 3);
        // The router is not waiting for them.
        let closes = stage.router.close();
        let closed = tokio::time::timeout(Duration::from_secs(1), closes).await;
        assert!(closed.is_ok());
    });
}

/// The answer must be there while the pass still counts, and it is never longer than 5 MB.
#[test]
fn an_answer_has_limits() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        tab.shows("/").await;
        let limits = stage.last_sent().limits;
        assert_eq!(limits.bytes, 5 << 20);
        assert!(limits.time < Duration::from_secs(MAX_LIFE));
        assert!(limits.time >= Duration::from_secs(10));
    });
}

/// The app knows `GET` and `POST`, and everything else is not a browser with a page of ours.
#[test]
fn other_methods_reach_no_machine() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        for method in ["PUT", "DELETE", "PATCH", "OPTIONS", "HEAD", "TRACE", "post"] {
            let mut request = tab.save("/", &format!("_form_id={form}"));
            *request.method_mut() = method.parse().unwrap();
            let answer = stage.ask(request).await;
            assert_eq!(answer.status(), 403, "{method}");
        }
        assert_eq!(stage.watch.sent().len(), 1);
    });
}

/// A page view has no body. The watch complains if one reaches the app.
#[test]
fn a_page_view_with_a_body_does_not_bring_it_to_the_app() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let mut request = tab.page("/");
        *request.body_mut() = b"text=hello".to_vec();
        let answer = stage.ask(request).await;
        assert!([200, 403].contains(&answer.status().as_u16()));
        stage.watch.assert_clean();
    });
}

/// The address decides nothing but the view, and only the exact one counts.
#[test]
fn only_random_addresses_are_answered() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let address = &tab.view.address;
        let hosts = [
            "yours.test".to_owned(),
            "app.yours.test".to_owned(),
            "try.yours.test".to_owned(),
            "manage.yours.test".to_owned(),
            format!("{address}.evil.test"),
            format!("app.{address}"),
            format!("{address}:81"),
            address.replace("yours", "evil"),
            format!("{}.yours.test", "0".repeat(32)),
            String::new(),
        ];
        for host in &hosts {
            let mut request = tab.page("/");
            request.headers_mut().insert("host", host.parse().unwrap());
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::Refused, "{host}");
        }
        let mut request = tab.page("/");
        request.headers_mut().remove("host");
        let answer = stage.ask(request).await;
        assert_eq!(stage.ours(&answer), OurPage::Refused);
        assert!(stage.watch.leases().is_empty());
    });
}

/// The person's row says `main`, so the pass does too.
#[test]
fn the_main_app_has_a_pass_too() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        tab.shows("/").await;
        let sent = stage.last_sent();
        assert_eq!(sent.page.pass.app_version, AppVersion::Main);
        assert!(matches!(sent.serves, Serves::Everyone { .. }));
        stage.watch.assert_clean();
    });
}
