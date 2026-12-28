//! The real data endpoint and the real access check, over a made-up school in memory, for
//! `apps/doorman/live.sh`. The `control` program itself has no way yet to sign somebody in and give
//! them a pass.
//!
//!     data_endpoint KEY_FILE LOG_FILE DATA_PORT DESK_PORT
//!
//! The doorman talks to the data port. Every request there is one line in the log: path, machine and
//! answer. The desk is for the script alone:
//! - `GET /pass/MACHINE/PERSON` opens a page for this person on this machine and answers with its pass.
//! - `GET /saved/TEXT` says how many messages have this text.

use control::shell::data::{DataEndpoint, MACHINE_HEADER};
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{Request, Response, StatusCode};
use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::net::TcpListener;
use yours_access::{Access, ActivePage};
use yours_core::ids::{FormId, MachineId, RequestId};
use yours_core::machine::Purpose;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_testkit::build::{Visitor, built, epoch, family, release, school_time, version, wish};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

type Failure = Box<dyn Error + Send + Sync>;

/// Writes down everything that reaches the endpoint, also what it refuses at once.
struct Heard {
    endpoint: DataEndpoint,
    log: Mutex<File>,
}

impl Heard {
    fn note(&self, path: &str, machine: Option<&str>, status: StatusCode) {
        let machine = machine.unwrap_or("-");
        let mut log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = writeln!(log, "{path} {machine} {}", status.as_u16()) {
            eprintln!("the log cannot be written: {error}");
            std::process::exit(1);
        }
    }

    fn note_head(&self, head: &Parts, status: StatusCode) {
        let machine = head.headers.get(MACHINE_HEADER);
        self.note(
            head.uri.path(),
            machine.and_then(|name| name.to_str().ok()),
            status,
        );
    }
}

impl Site for Heard {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let (head, body) = request.into_parts();
            let answer = Request::from_parts(head.clone(), body);
            let answer = self.endpoint.answer(answer).await;
            self.note_head(&head, answer.status());
            answer
        })
    }

    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        let answer = self.endpoint.before_the_body(head)?;
        self.note_head(head, answer.status());
        Some(answer)
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        let answer = self.endpoint.in_place_of_an_answer(head, why);
        self.note_head(head, answer.status());
        answer
    }
}

struct Desk {
    access: Arc<Access>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    pages: AtomicU32,
}

impl Desk {
    /// The machine and the pass are for one shared version, so that nothing but the pass's machine
    /// can tell two callers apart.
    async fn pass(&self, machine: &str, person: &str) -> Result<String, Failure> {
        let visitor = Visitor::new(person).on("version-steps", "family-steps", epoch(2));
        let mut record = visitor.machine();
        record.id = MachineId::new(machine)?;
        record.purpose = Purpose::App(Serves::Shared {
            version: version("version-steps"),
        });
        self.ledger.save_machine(&record).await?;
        let mut pass = visitor.pass();
        pass.machine = record.id;
        let page = self.pages.fetch_add(1, Ordering::Relaxed);
        pass.request = RequestId::new(format!("request-{page}"))?;
        let page = ActivePage {
            pass,
            world: World::Live,
            may_write: true,
            form: Some(FormId::new(format!("{page:032x}"))?),
            fixed_time: None,
        };
        let form = page.form.as_ref().map(ToString::to_string);
        let pass = self.access.open(page)?;
        Ok(format!("{} {}", pass.expose(), form.unwrap_or_default()))
    }

    async fn answer(&self, path: &str) -> Result<String, Failure> {
        match path.split('/').collect::<Vec<_>>().as_slice() {
            ["", "pass", machine, person] => self.pass(machine, person).await,
            ["", "saved", text] => {
                let mut count = 0;
                self.live.change_school(&World::Live, |school| {
                    let all = school.messages.iter();
                    count = all.filter(|one| one.text.as_str() == *text).count();
                })?;
                Ok(count.to_string())
            }
            _ => Err("no such question".into()),
        }
    }
}

impl Site for Desk {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let answer = self.answer(request.uri().path()).await;
            let (status, text) = match answer {
                Ok(text) => (StatusCode::OK, text),
                Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
            };
            let mut answer = Response::new(text.into_bytes());
            *answer.status_mut() = status;
            answer
        })
    }
}

async fn door(port: &str) -> Result<Box<TcpListener>, Failure> {
    let port: u16 = port.parse()?;
    Ok(Box::new(TcpListener::bind(("127.0.0.1", port)).await?))
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let [key, log, data, desk] = words.as_slice() else {
        return Err("usage: data_endpoint KEY_FILE LOG_FILE DATA_PORT DESK_PORT".into());
    };
    let key = std::fs::read_to_string(key)?.trim().to_owned();
    let ledger = Arc::new(FakeLedger::default());
    let mut record = built("version-steps");
    record.family = family("family-steps");
    ledger.save_version(&record).await?;
    let school = School::invented();
    let live = Arc::new(FakeLive::new(school.clone(), release("release-1")));
    for person in &school.people {
        let change = AccessChange::MoveTo(wish("version-steps"));
        let moved = live.change_access(&World::Live, &person.id, &change, school_time());
        moved.await?;
    }
    let access = Arc::new(Access::new(
        Secret::new(rand_key()?),
        // It stands still, so a pass is refused for its machine and never for its age.
        Arc::new(FakeClock::new(school_time())),
        ledger.clone(),
        live.clone(),
        vec![],
    ));
    let heard = Heard {
        endpoint: DataEndpoint::new(Secret::new(key), access.clone(), None),
        log: Mutex::new(File::create(log)?),
    };
    let limits = Limits {
        request_time: Duration::from_secs(10),
        stop_time: Duration::from_secs(5),
        restarts: Restarts {
            most: 0,
            within: Duration::from_secs(1),
        },
    };
    let _shell = Shell::start(
        Entrance {
            door: door(desk).await?,
            site: Arc::new(Desk {
                access,
                ledger,
                live,
                pages: AtomicU32::new(1),
            }),
        },
        Entrance {
            door: door(data).await?,
            site: Arc::new(heard),
        },
        vec![],
        limits,
    );
    std::future::pending().await
}

fn rand_key() -> std::io::Result<[u8; 32]> {
    use std::io::Read;
    let mut key = [0; 32];
    File::open("/dev/urandom")?.read_exact(&mut key)?;
    Ok(key)
}
