//! The real router on the fakes, for the browser tests in `evidence/browser`. It listens on this
//! computer only. Each line on stdin is one command in JSON, and gets one line back.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../browser.rs"]
mod browser;
#[path = "../../manage_updates/office.rs"]
mod office;
#[path = "../../router/stage.rs"]
mod stage;
#[path = "../../router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use control::frame::{self, Frame, TestPerson};
use control::manage::updates::shown::{self, ShownPages};
use control::manage::updates::{self, UpdatePages};
use control::router::{OurPage, OurPages, Outside, Router, Settings, Show};
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits as Times, Restarts};
use control::shell::site::Site;
use control::updates::OwnersUpdate;
use http::Request;
use serde_json::{Value, json};
use stage::{Plan, Stage};
use std::io::{BufRead, Write};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, PageRequest};
use yours_core::text::Text;
use yours_core::version::VersionRecord;
use yours_testkit::build::person;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::system::FakeIds;

/// Says only which page it is. The one of a machine that starts is the real one: `starting.js` looks at it.
struct Names;

impl OurPages for Names {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        if matches!(page, OurPage::Starting { .. }) {
            return frame::Pages.html(page);
        }
        let name = format!("{page:?}");
        let name = name.split([' ', '{']).next().unwrap();
        format!("<!doctype html><title>ours</title><p id=ours>{name}</p>").into_bytes()
    }
}

/// The app puts the form ID of the request into its page, where the page says `FORM_ID`.
struct Fills(Arc<watch::Watch>);

impl Dialer for Fills {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let mut page = self.0.send(machine, request, limits).await?;
            let mut headers = request.headers.iter();
            let form = headers.find(|(name, _)| name == "x-app-form-id");
            let form = form.map(|(_, id)| id.as_str()).unwrap_or_default();
            if let Ok(text) = std::str::from_utf8(&page.body) {
                page.body = text.replace("FORM_ID", form).into_bytes();
            }
            Ok(page)
        })
    }
}

async fn router(stage: &Stage, host: &str, app_has_scripts: bool) -> Arc<Router> {
    let watch = stage.watch.clone();
    let outside = Outside {
        live: watch.clone(),
        release: watch.clone(),
        ledger: stage.ledger.clone(),
        fleet: watch.clone(),
        dialer: Arc::new(Fills(watch.clone())),
        passes: watch,
        pages: Arc::new(Names),
        clock: stage.clock.clone(),
        ids: Arc::new(FakeIds::default()),
    };
    let settings = Settings {
        app_has_scripts,
        ..Settings::new("http", host)
    };
    Arc::new(Router::start(outside, settings).await)
}

fn page(command: &Value) -> Page {
    let kind = command["type"].as_str().unwrap_or("text/html");
    let mut headers = vec![("content-type".to_owned(), kind.to_owned())];
    if let Some(location) = command["location"].as_str() {
        headers.push(("location".to_owned(), location.to_owned()));
    }
    Page {
        status: u16::try_from(command["status"].as_u64().unwrap_or(200)).unwrap(),
        headers,
        body: command["body"].as_str().unwrap_or_default().into(),
    }
}

fn frame(stage: &Stage, router: Arc<Router>, host: &str) -> Frame {
    let outside = frame::Outside {
        live: stage.watch.clone(),
        ledger: stage.ledger.clone(),
        router,
        clock: stage.clock.clone(),
        ids: Arc::new(browser::Numbers::default()),
    };
    let mut people = browser::people();
    // The others who come in `evidence/golden-1/people.js`.
    for (id, role) in [
        ("pupil-3", Role::Pupil),
        ("parent-2", Role::Parent),
        ("teacher-1", Role::Teacher),
    ] {
        people.push(TestPerson {
            id: person(id),
            name: id.to_owned(),
            role,
            about: None,
        });
    }
    let mut settings = frame::Settings::new("http", host, people);
    settings.has_ai = true;
    Frame::new(outside, settings)
}

/// The real page `/updates` for Ana as the owner. No update is going on, and the run only notes what it is
/// asked.
fn updates(stage: &Stage, frame: &Arc<Frame>, router: Arc<Router>, host: &str) -> UpdatePages {
    let script = Arc::new(office::Script::default());
    let kept = Arc::new(FakeKeptPages::default());
    let outside = shown::Outside {
        kept: kept.clone(),
        clock: stage.clock.clone(),
        ids: Arc::new(browser::Numbers::default()),
        router,
    };
    let shown = ShownPages::new(outside, shown::Settings::new("http", host));
    let outside = updates::Outside {
        frame: frame.clone(),
        ledger: stage.ledger.clone(),
        work: Arc::new(OwnersUpdate::new(script.clone(), stage.clock.clone())),
        results: script,
        kept,
        shown: Arc::new(shown),
        clock: stage.clock.clone(),
    };
    UpdatePages::new(outside, vec![person(stage::ANA)])
}

/// A request to `app`, `try` or `manage`, handed on by the front. Headers are pairs.
async fn ask(frame: &Frame, manage: &UpdatePages, command: &Value) -> Value {
    let word = |name: &str| command[name].as_str().unwrap();
    let mut request = Request::builder().method(word("method")).uri(word("path"));
    for pair in command["headers"].as_array().unwrap() {
        request = request.header(pair[0].as_str().unwrap(), pair[1].as_str().unwrap());
    }
    let request = request.body(word("body").as_bytes().to_vec()).unwrap();
    let host = request.headers()["host"].to_str().unwrap();
    let answer = if host.starts_with("manage.") {
        manage.answer(request).await
    } else {
        frame.answer(request).await
    };
    let headers = answer.headers().iter();
    let headers = headers.map(|(name, value)| json!([name.as_str(), value.to_str().unwrap()]));
    json!({
        "status": answer.status().as_u16(),
        "headers": headers.collect::<Vec<_>>(),
        "html": String::from_utf8_lossy(answer.body()),
    })
}

async fn obey(
    stage: &Stage,
    router: &Router,
    (frame, manage): (&Frame, &UpdatePages),
    command: &Value,
) -> Value {
    let word = |name: &str| command[name].as_str().unwrap_or_default();
    match word("do") {
        "page" => {
            stage.watch.plan(word("path"), Plan::Page(page(command)));
            json!({})
        }
        "view" => {
            let show = match word("show") {
                "trial" => Show::Trial,
                _ => Show::Current,
            };
            let key = stage.signs_in(word("person"), word("person")).await;
            let view = router.view(&key, show).await.unwrap();
            json!({ "address": view.address, "enter": view.enter.expose() })
        }
        "move" => {
            stage.moves_to(word("person"), word("version")).await;
            json!({})
        }
        "try" => {
            stage.tries(word("person"), word("version")).await;
            json!({})
        }
        // So many requests come before the machine is there.
        "starts" => {
            for _ in 0..command["requests"].as_u64().unwrap() {
                let faults = &stage.fleet.faults;
                faults.next(FleetCall::Lease, FleetFault::StillStarting);
            }
            json!({})
        }
        "words" => {
            let words = Text::new(word("words")).unwrap();
            let change = |record: &mut VersionRecord| record.words = words;
            stage.change_version(word("version"), change).await;
            json!({})
        }
        // To `release-2`. See `Stage::updates` for who gets what.
        "update" => {
            stage.updates().await;
            json!({})
        }
        // From now on, Access gives up a read of every page, or of none.
        "slow" => {
            let does = command["does"].as_bool().unwrap();
            stage.watch.data_takes_too_long(does);
            json!({})
        }
        "ask" => ask(frame, manage, command).await,
        "sent" => {
            let sent = stage.watch.sent().into_iter().map(|sent| {
                let body = String::from_utf8_lossy(&sent.request.body).into_owned();
                let method = format!("{:?}", sent.request.method);
                json!({ "method": method, "path": sent.request.path, "body": body })
            });
            json!(sent.collect::<Vec<_>>())
        }
        other => panic!("there is no command {other:?}"),
    }
}

fn say(answer: &Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{answer}").unwrap();
    out.flush().unwrap();
}

/// The program's own listener. The front sends it only what is for a view.
async fn listens(router: Arc<Router>) -> (Shell, u16) {
    let request_time = router.settings().request_time;
    let mut doors = vec![];
    for _ in ["public", "data"] {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        doors.push(door);
    }
    let port = doors[0].local_addr().unwrap().port();
    let mut entrances = doors.into_iter().map(|door| Entrance {
        door: Box::new(door),
        site: router.clone(),
    });
    let limits = Times {
        request_time,
        stop_time: Duration::from_secs(20),
        restarts: Restarts {
            most: 0,
            within: Duration::from_secs(1),
        },
    };
    let (public, data) = (entrances.next().unwrap(), entrances.next().unwrap());
    (Shell::start(public, data, vec![], limits), port)
}

/// The first argument is what browsers see behind the label, with the port of the front. With `scripts` after it,
/// the app is one that has scripts: the hostile pages attack with them.
fn main() {
    let host = std::env::args().nth(1).unwrap();
    let app_has_scripts = match std::env::args().nth(2).as_deref() {
        None => false,
        Some("scripts") => true,
        Some(other) => panic!("there is no kind of app {other:?}"),
    };
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_all().build().unwrap().block_on(async {
        let stage = Stage::new().await;
        let router = router(&stage, &host, app_has_scripts).await;
        let frame = Arc::new(frame(&stage, router.clone(), &host));
        let manage = updates(&stage, &frame, router.clone(), &host);
        let (shell, port) = listens(router.clone()).await;
        say(&json!({ "port": port }));
        let (sender, mut commands) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                let command = serde_json::from_str::<Value>(&line.unwrap()).unwrap();
                if sender.send(command).is_err() {
                    return;
                }
            }
        });
        // The end of stdin ends the program, so nothing stays behind.
        while let Some(command) = commands.recv().await {
            say(&obey(&stage, &router, (&frame, &manage), &command).await);
        }
        drop(shell);
    });
}
