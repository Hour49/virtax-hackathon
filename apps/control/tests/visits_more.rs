//! What whoever built the visits found on the way. The tests that came first are in `visits/`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Shared with those tests, and not all of it is needed here.
#[allow(dead_code)]
#[path = "visits/stage.rs"]
mod stage;

use control::router;
use control::shell::data::DataEndpoint;
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use control::shell::site::Site;
use control::wiring::{Ports, mount};
use http::Request;
use stage::{ANA, BEN, Call, Stage, get, now, play, post};
use std::sync::{Arc, Mutex};
use yours_access::verify;
use yours_core::Answer;
use yours_core::machine::{MachineState, Purpose};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, PageRequest};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, StoreError};
use yours_core::ports::versions::VisitError;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_testkit::build::{built, person, school_time, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::system::{FakeClock, FakeIds};

fn is_store(seen: &Result<yours_core::ports::versions::Observation, VisitError>) -> bool {
    matches!(seen, Err(VisitError::Store(StoreError::Failed { .. })))
}

/// The machine of the stage, with another row in the ledger.
async fn change_row(stage: &Stage, change: impl FnOnce(&mut yours_core::machine::MachineRecord)) {
    let mut row = stage.ledger.machine(&stage.app).await.unwrap().unwrap();
    change(&mut row);
    stage.ledger.save_machine(&row).await.unwrap();
}

/// The right was there when the page was opened, so a good version would fail for our mistake.
#[test]
fn a_right_that_ends_during_the_visit_is_our_failure() {
    play(async {
        let stage = Stage::new().await;
        let (live, world) = (stage.live.clone(), World::Test(stage.world.clone()));
        stage.on("/", move |call: Call| {
            let (live, world) = (live.clone(), world.clone());
            async move {
                let back = AccessChange::MoveTo(AppVersion::Main);
                let change = live.change_access(&world, &person(ANA), &back, now()).await;
                change.unwrap();
                assert_eq!(call.get("/v1/me").await.0, 403);
                call.page("something is wrong")
            }
        });
        let seen = stage.visit(ANA, get("/")).await;
        assert!(is_store(&seen), "{seen:?}");
    });
}

/// A fork belongs to one person and one epoch. Every request of anybody else would be refused.
#[test]
fn a_fork_is_visited_as_its_own_person_only() {
    play(async {
        let stage = Stage::new().await;
        let world = World::Test(stage.world.clone());
        let right = stage.live.access(&world, &person(ANA)).await;
        let right = right.unwrap().unwrap().epoch();
        for (epoch, works) in [(right, true), (right.next().unwrap(), false)] {
            let fork = Serves::Private {
                version: version("steps"),
                person: person(ANA),
                epoch,
            };
            change_row(&stage, |row| row.purpose = Purpose::App(fork)).await;
            let (ana, ben) = (stage.visit(ANA, get("/")), stage.visit(BEN, get("/")));
            let (ana, ben) = (ana.await, ben.await);
            assert_eq!(ana.is_ok(), works, "{ana:?}");
            assert!(is_store(&ben), "{ben:?}");
        }
        assert_eq!(stage.came().len(), 1);
    });
}

/// A wish is tried before it is accepted, with an epoch of its own. The store of a test world has the
/// time of the school, so a trial that ends before it is over, whatever our clock says.
#[test]
fn a_trial_is_visited_with_its_epoch_until_it_ends_in_the_time_of_the_school() {
    for (until, works) in [(school_time().plus(1), true), (school_time(), false)] {
        play(async {
            let stage = Stage::new().await;
            stage.ledger.save_version(&built("tried")).await.unwrap();
            let (world, ana) = (World::Test(stage.world.clone()), person(ANA));
            let version = version("tried");
            let trial = AccessChange::StartTrial {
                version: version.clone(),
                until,
                copies: None,
            };
            let changed = stage.live.change_access(&world, &ana, &trial, now());
            let row = changed.await.unwrap();
            assert_ne!(row.last_epoch(), row.epoch());
            let serves = Serves::Shared { version };
            change_row(&stage, |row| row.purpose = Purpose::App(serves)).await;
            stage.on("/", async |call: Call| {
                assert_eq!(call.get("/v1/me").await.0, 200);
                call.page("home")
            });
            let seen = stage.visit(ANA, get("/")).await;
            if !works {
                assert!(is_store(&seen), "{seen:?}");
                assert_eq!(stage.came().len(), 0);
                return;
            }
            assert!(seen.unwrap().operations[0].allowed);
            let (key, pass) = (Secret::new(stage::PASS_KEY), stage.came()[0].pass());
            let pass = verify(&key, &Secret::new(pass), &FakeClock::new(now())).unwrap();
            assert_eq!(pass.epoch, row.last_epoch());
        });
    }
}

/// The app would get no data, although it runs.
#[test]
fn a_machine_that_does_not_run_by_our_books_was_not_reached() {
    play(async {
        let stage = Stage::new().await;
        for state in [MachineState::Sleeping, MachineState::Retiring] {
            change_row(&stage, |row| row.state = state).await;
            let seen = stage.visit(ANA, get("/")).await;
            let nothing = matches!(seen, Err(VisitError::Dial(DialError::NotReached { .. })));
            assert!(nothing, "{seen:?}");
        }
        assert_eq!(stage.came().len(), 0);
    });
}

/// Each of these would stop at the router.
#[test]
fn what_no_browser_sends_is_not_sent() {
    let with = |name: &str, value: String| PageRequest {
        headers: vec![(name.to_owned(), value)],
        ..get("/")
    };
    let mut twice = with("accept", "a".to_owned());
    twice.headers.push(("Accept".to_owned(), "b".to_owned()));
    for (request, status) in [
        (get("http://example.test/"), 403),
        (get("//example.test/"), 403),
        (get("steps"), 403),
        (get("/a b"), 403),
        (twice, 403),
        (with("accept", "a\nb".to_owned()), 403),
        (with("x-long", "a".repeat(33 * 1024)), 413),
    ] {
        play(async {
            let stage = Stage::new().await;
            let seen = stage.visit(ANA, request.clone()).await.unwrap();
            assert_eq!(seen.page.status, status, "{}", request.path);
            assert_eq!(stage.came().len(), 0);
        });
    }
}

/// An app could put the ID of a picture's request into a form.
#[test]
fn the_form_id_of_a_part_of_a_page_cannot_be_sent() {
    play(async {
        let stage = Stage::new().await;
        let mut picture = get("/picture");
        let part = ("sec-fetch-dest".to_owned(), "image".to_owned());
        picture.headers.push(part);
        stage.visit(ANA, picture).await.unwrap();
        let form = stage.came()[0].form();
        let sent = stage.visit(ANA, post("/", &format!("_form_id={form}")));
        assert_eq!(sent.await.unwrap().page.status, 409);
        assert_eq!(stage.came().len(), 1);
    });
}

/// Asks the data endpoint of the whole program, as the app behind the doorman does.
struct AsksForData(Mutex<Option<Arc<DataEndpoint>>>);

const DOORMAN: &str = "synthetic-doorman-key-for-tests-0002";

impl Dialer for AsksForData {
    fn send<'a>(
        &'a self,
        machine: &'a yours_core::ids::MachineId,
        request: &'a PageRequest,
        _: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let mut headers = request.headers.iter();
            let pass = headers.find(|(name, _)| name == "x-app-pass").unwrap();
            let ask = Request::get("/v1/me")
                .header(KEY_HEADER, DOORMAN)
                .header(MACHINE_HEADER, machine.as_str())
                .header("x-app-pass", &pass.1);
            let data = self.0.lock().unwrap().clone().unwrap();
            let answer = data.answer(ask.body(vec![]).unwrap()).await;
            Ok(Page {
                status: answer.status().as_u16(),
                headers: vec![],
                body: answer.into_body(),
            })
        })
    }
}

/// With another `Access` than the one of the data endpoint, every page would be refused.
#[test]
fn the_wiring_gives_the_visits_the_same_passes_as_the_data_endpoint() {
    play(async {
        let stage = Stage::new().await;
        let (platform, ledger) = (stage.platform.clone(), stage.ledger.clone());
        let fleet = FakeFleet::new(platform, ledger, stage.clock.clone());
        let dialer = Arc::new(AsksForData(Mutex::default()));
        let ports = Ports {
            live: stage.live.clone(),
            release: stage.live.clone(),
            ledger: stage.ledger.clone(),
            fleet: Arc::new(fleet) as Arc<dyn Fleet>,
            connections: Arc::new(FakeConnections::new(
                stage.platform.clone(),
                stage.live.clone(),
            )),
            workspace: stage.platform.clone(),
            dialer: dialer.clone(),
            kept: Arc::new(yours_testkit::kept_pages::FakeKeptPages::default()),
            releases: Arc::new(yours_testkit::updates::FakeReleases::default()),
            clock: stage.clock.clone(),
            ids: Arc::new(FakeIds::default()),
            runner: Arc::new(Runner::new(stage.ledger.clone(), Arc::new(NoHook))),
            ai: None,
        };
        let settings = router::Settings::new("http", "localhost");
        let mounted = mount(ports, settings, vec![], [7; 32]).await.unwrap();
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), mounted.access, None);
        *dialer.0.lock().unwrap() = Some(Arc::new(endpoint));
        let (ana, request) = (person(ANA), get("/"));
        let seen = mounted.observations.visit(&stage.app, &ana, &request).await;
        let seen = seen.unwrap();
        assert_eq!(seen.operations.len(), 1);
        assert!(seen.operations[0].allowed);
        let me: serde_json::Value = serde_json::from_slice(&seen.page.body).unwrap();
        assert_eq!(me["now"], "2026-12-23T12:00:00Z");
    });
}
