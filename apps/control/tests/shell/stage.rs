//! What several test files use.

use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{Connection, Door, MOST_BYTES, NextConnection};
use control::shell::site::{Answered, Site};
use http::{Method, Request, Response};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::mpsc;
use tokio::time::sleep;
use yours_access::{Access, ActivePage};
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, RequestId};
use yours_core::machine::Purpose;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_testkit::build::{Visitor, built, epoch, family, release, school_time, version, wish};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

/// Synthetic, for tests only.
pub const DOORMAN: &str = "synthetic-doorman-key-for-tests-0001";
pub const JSON: &str = "application/json; charset=utf-8";
pub const FORM: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
/// A message that `pupil-1` may send.
pub const MESSAGE: &str = r#"{"to":"teacher-1","about_pupil":"pupil-1","text":"My question"}"#;
/// Long in the tests' own time, so that only a call that hangs reaches it.
pub const AN_HOUR: Duration = Duration::from_secs(3600);

/// Waits in the tests' time. What hangs fails here instead of stopping the whole run.
pub async fn soon<T>(what: impl Future<Output = T>) -> T {
    match tokio::time::timeout(AN_HOUR, what).await {
        Ok(value) => value,
        Err(_) => panic!("it never ended"),
    }
}

/// A site that says its name and remembers what it was asked.
pub struct Named {
    pub name: &'static str,
    pub seen: Mutex<Vec<Request<Vec<u8>>>>,
}

impl Named {
    pub fn new(name: &'static str) -> Arc<Self> {
        let seen = Mutex::default();
        Arc::new(Self { name, seen })
    }

    pub fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

impl Site for Named {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        self.seen.lock().unwrap().push(request);
        Box::pin(async { Response::new(self.name.into()) })
    }
}

/// A listener in memory.
pub struct MemoryDoor(mpsc::UnboundedReceiver<io::Result<DuplexStream>>);

/// The street in front of a `MemoryDoor`.
#[derive(Clone)]
pub struct Street(mpsc::UnboundedSender<io::Result<DuplexStream>>);

pub fn door() -> (Street, Box<dyn Door>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (Street(sender), Box::new(MemoryDoor(receiver)))
}

impl Door for MemoryDoor {
    fn next(&mut self) -> NextConnection<'_> {
        Box::pin(async {
            match self.0.recv().await {
                Some(connection) => Ok(Box::new(connection?) as Box<dyn Connection>),
                // The test is over. A real listener has no such moment.
                None => std::future::pending().await,
            }
        })
    }
}

impl Street {
    /// `None`: nobody listens any more.
    pub fn connect(&self) -> Option<DuplexStream> {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        self.0.send(Ok(theirs)).ok().map(|()| ours)
    }

    /// A connection that fails while it is accepted.
    pub fn fail(&self) {
        self.0
            .send(Err(io::ErrorKind::ConnectionAborted.into()))
            .unwrap();
    }

    /// Sends this on a new connection and reads until the server closes it.
    pub async fn ask(&self, bytes: &[u8]) -> String {
        let mut connection = self.connect().unwrap();
        // The server may answer and close before it has read everything.
        let _ = connection.write_all(bytes).await;
        read_all(&mut connection).await
    }

    /// Sends this head and chunks without an end. Also says how much of the body went out.
    pub async fn ask_without_end(&self, head: &[u8]) -> (String, usize) {
        let (mut answer, mut sender) = tokio::io::split(self.connect().unwrap());
        let endless = async {
            let mut sent = 0;
            if sender.write_all(head).await.is_ok() {
                let chunk = [b"1000\r\n".as_slice(), &[b'x'; 4096], b"\r\n"].concat();
                while sent < 8 * MOST_BYTES && sender.write_all(&chunk).await.is_ok() {
                    sent += 4096;
                }
            }
            sent
        };
        let mut text = Vec::new();
        let (sent, _) = soon(async { tokio::join!(endless, answer.read_to_end(&mut text)) }).await;
        (String::from_utf8(text).unwrap(), sent)
    }

    /// Sends this head and then one byte each second.
    pub async fn ask_slowly(&self, head: &[u8]) -> String {
        let (mut answer, mut sender) = tokio::io::split(self.connect().unwrap());
        sender.write_all(head).await.unwrap();
        let drip = tokio::spawn(async move {
            while sender.write_all(b"x").await.is_ok() {
                sleep(Duration::from_secs(1)).await;
            }
        });
        let mut text = Vec::new();
        soon(answer.read_to_end(&mut text)).await.unwrap();
        drip.abort();
        String::from_utf8(text).unwrap()
    }
}

pub async fn read_all(connection: &mut DuplexStream) -> String {
    let mut answer = Vec::new();
    soon(connection.read_to_end(&mut answer)).await.unwrap();
    String::from_utf8(answer).unwrap()
}

pub fn get(host: &str) -> Vec<u8> {
    format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").into_bytes()
}

/// The status of an answer as text.
pub fn status(answer: &str) -> &str {
    answer.split(' ').nth(1).unwrap_or("no answer")
}

/// One person with a page open on a version with the wish `family-steps`, and the data endpoint.
pub struct Classroom {
    pub live: Arc<FakeLive>,
    pub access: Arc<Access>,
    pub endpoint: Arc<DataEndpoint>,
    pub visitor: Visitor,
    pub pass: String,
}

/// The machine is shared, so that every person can use the same one.
pub fn classroom(person: &str) -> Classroom {
    classroom_on(person, |live| live)
}

/// The same, with this between the data service and the store.
pub fn classroom_on(
    person: &str,
    between: impl FnOnce(Arc<FakeLive>) -> Arc<dyn LiveStore>,
) -> Classroom {
    run(classroom_with(
        person,
        Arc::new(FakeLedger::default()),
        between,
    ))
}

/// The same with this ledger, which can be a real one.
pub async fn classroom_with(
    person: &str,
    ledger: Arc<dyn Ledger>,
    between: impl FnOnce(Arc<FakeLive>) -> Arc<dyn LiveStore>,
) -> Classroom {
    let visitor = Visitor::new(person).on("version-steps", "family-steps", epoch(2));
    let mut machine = visitor.machine();
    machine.purpose = Purpose::App(Serves::Shared {
        version: version("version-steps"),
    });
    ledger.save_machine(&machine).await.unwrap();
    let mut record = built("version-steps");
    record.family = family("family-steps");
    ledger.save_version(&record).await.unwrap();
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let change = AccessChange::MoveTo(wish("version-steps"));
    run(live.change_access(&World::Live, &visitor.person, &change, school_time())).unwrap();
    let access = Arc::new(Access::new(
        Secret::new([3; 32]),
        Arc::new(FakeClock::new(school_time())),
        ledger,
        between(live.clone()),
        vec![],
    ));
    let pass = open(&access, visitor.pass());
    let endpoint = Arc::new(DataEndpoint::new(
        Secret::new(DOORMAN.into()),
        access.clone(),
        None,
    ));
    Classroom {
        live,
        access,
        endpoint,
        visitor,
        pass,
    }
}

fn open(access: &Access, mut pass: Pass) -> String {
    pass.request = RequestId::new("request-1").unwrap();
    let page = ActivePage {
        pass,
        world: World::Live,
        may_write: true,
        form: Some(FormId::new(FORM).unwrap()),
        fixed_time: None,
    };
    access.open(page).unwrap().expose().clone()
}

impl Classroom {
    /// What the doorman sends for a read.
    pub fn read(&self, target: &str) -> Request<Vec<u8>> {
        Request::builder()
            .uri(target)
            .header("host", "127.0.0.1:8081")
            .header(KEY_HEADER, DOORMAN)
            .header(MACHINE_HEADER, "machine-1")
            .header("x-app-pass", &self.pass)
            .body(Vec::new())
            .unwrap()
    }

    /// What the doorman sends for save number 1.
    pub fn save(&self, method: Method, target: &str, body: &str) -> Request<Vec<u8>> {
        let mut request = self.read(target);
        *request.method_mut() = method;
        let headers = request.headers_mut();
        headers.insert("x-app-form-id", FORM.parse().unwrap());
        headers.insert("x-app-step", "1".parse().unwrap());
        if !body.is_empty() {
            headers.insert("content-type", JSON.parse().unwrap());
        }
        *request.body_mut() = body.into();
        request
    }

    pub fn send(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        run(self.endpoint.answer(request))
    }
}
