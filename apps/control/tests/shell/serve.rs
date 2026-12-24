//! Both listeners and the clean stop, over connections in memory.

use crate::stage::{
    Classroom, DOORMAN, Named, Street, classroom, door, get, read_all, soon, status,
};
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{CutOff, Entrance, MOST_BYTES, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, Public, Site, Sites};
use control::shell::work::{Stop, Work, WorkError, WorkState};
use http::{Request, Response};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep};
use yours_core::Answer;

pub const LIMITS: Limits = Limits {
    request_time: Duration::from_secs(10),
    stop_time: Duration::from_secs(20),
    restarts: Restarts {
        most: 3,
        within: Duration::from_secs(60),
    },
};
pub const APP: &str = "app.v.localhost";
pub const MANAGE: &str = "manage.v.localhost";

/// The whole program with simple sites, and the real data endpoint.
pub struct Program {
    pub shell: Shell,
    pub public: Street,
    pub data: Street,
    pub room: Classroom,
    pub manage: Arc<Named>,
}

pub fn program(app: Arc<dyn Site>, work: Vec<Arc<dyn Work>>) -> Program {
    let manage = Named::new("manage");
    let sites = Sites {
        app,
        trial: Named::new("trial"),
        manage: manage.clone(),
        views: Named::new("views"),
    };
    let room = classroom("pupil-1");
    let (public, public_door) = door();
    let (data, data_door) = door();
    let shell = Shell::start(
        Entrance {
            door: public_door,
            site: Arc::new(Public::new("v.localhost", sites)),
        },
        Entrance {
            door: data_door,
            site: room.endpoint.clone(),
        },
        work,
        LIMITS,
    );
    Program {
        shell,
        public,
        data,
        room,
        manage,
    }
}

/// What the doorman sends for `GET /v1/me`, to this host.
fn me(room: &Classroom, host: &str) -> Vec<u8> {
    format!(
        "GET /v1/me HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{KEY_HEADER}: {DOORMAN}\r\n\
         {MACHINE_HEADER}: machine-1\r\nx-app-pass: {}\r\n\r\n",
        room.pass
    )
    .into_bytes()
}

fn post(host: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut bytes =
        format!("POST / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{headers}\r\n")
            .into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

#[tokio::test(start_paused = true)]
async fn pages_and_data_have_their_own_listeners() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    let page = program.public.ask(&get(APP)).await;
    assert!(page.ends_with("\r\n\r\napp"), "{page}");
    let page = program.public.ask(&get(MANAGE)).await;
    assert!(page.ends_with("\r\n\r\nmanage"), "{page}");
    let data = program.data.ask(&me(&program.room, "127.0.0.1:8081")).await;
    assert_eq!(status(&data), "200");
    assert!(data.contains(r#""id":"pupil-1""#));

    // With the right key and pass, the public listener still has no data.
    for host in ["127.0.0.1:8081", "localhost", APP] {
        let answer = program.public.ask(&me(&program.room, host)).await;
        assert!(!answer.contains("pupil-1"), "{answer}");
    }
    assert_eq!(app.count(), 2);
    // And the data listener has no pages.
    let answer = program.data.ask(&get(MANAGE)).await;
    assert_eq!(status(&answer), "403");
    assert_eq!(program.manage.count(), 1);
}

#[tokio::test(start_paused = true)]
async fn one_connection_can_carry_several_requests() {
    let program = program(Named::new("app"), vec![]);
    let mut connection = program.public.connect().unwrap();
    let first = format!("GET / HTTP/1.1\r\nHost: {MANAGE}\r\n\r\n");
    connection.write_all(first.as_bytes()).await.unwrap();
    // The host is looked at for every request, not once for the connection.
    connection.write_all(&get(APP)).await.unwrap();
    let answers = read_all(&mut connection).await;
    let at = |text| answers.find(text).unwrap_or_else(|| panic!("{answers}"));
    assert!(at("\r\n\r\nmanage") < at("\r\n\r\napp"));
}

#[tokio::test(start_paused = true)]
async fn a_failed_accept_does_not_close_the_door() {
    let program = program(Named::new("app"), vec![]);
    program.public.fail();
    program.data.fail();
    assert_eq!(status(&program.public.ask(&get(APP)).await), "200");
    assert_eq!(status(&program.data.ask(&get(APP)).await), "403");
}

#[tokio::test(start_paused = true)]
async fn a_body_may_have_one_mebibyte_and_no_more() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    let largest = vec![b'x'; MOST_BYTES];
    let length = format!("Content-Length: {MOST_BYTES}\r\n");
    let answer = program.public.ask(&post(APP, &length, &largest)).await;
    assert_eq!(status(&answer), "200");
    assert_eq!(app.seen.lock().unwrap()[0].body().len(), MOST_BYTES);

    // The length alone is enough to refuse it: the body never comes.
    let length = format!("Content-Length: {}\r\n", MOST_BYTES + 1);
    let asked = Instant::now();
    let answer = program.public.ask(&post(APP, &length, b"")).await;
    assert_eq!(status(&answer), "413");
    assert_eq!(asked.elapsed(), Duration::ZERO);
    assert_eq!(app.count(), 1);
}

/// Chunks without an end. The server has to stop reading soon after the limit.
#[tokio::test(start_paused = true)]
async fn a_body_that_never_ends_is_cut_at_the_limit() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    let head = post(APP, "Transfer-Encoding: chunked\r\n", b"");
    let (answer, sent) = program.public.ask_without_end(&head).await;
    assert_eq!(status(&answer), "413");
    assert!(sent < 2 * MOST_BYTES, "{sent}");
    assert_eq!(app.count(), 0);
}

/// Two requests on one connection, unless the first one leaves room for two opinions about its end.
#[tokio::test(start_paused = true)]
async fn nothing_is_read_after_a_chunked_request() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    for (headers, body, count) in [
        ("Content-Length: 2\r\n", "{}", 2),
        ("Transfer-Encoding: chunked\r\n", "2\r\n{}\r\n0\r\n\r\n", 1),
    ] {
        let before = app.count();
        let first = format!("POST / HTTP/1.1\r\nHost: {APP}\r\n{headers}\r\n{body}");
        let both = [first.into_bytes(), get(APP)].concat();
        assert_eq!(status(&program.public.ask(&both).await), "200");
        assert_eq!(app.count() - before, count, "{headers}");
    }
}

/// Nobody reads a body for an address that isn't ours.
#[tokio::test(start_paused = true)]
async fn an_unknown_host_is_answered_before_the_body() {
    let program = program(Named::new("app"), vec![]);
    let head = post("example.test", "Transfer-Encoding: chunked\r\n", b"");
    let (answer, sent) = program.public.ask_without_end(&head).await;
    assert_eq!(status(&answer), "404");
    assert!(sent < MOST_BYTES / 4, "{sent}");
}

/// One byte each second is not "nothing is coming", but it is too slow all the same.
#[tokio::test(start_paused = true)]
async fn a_body_that_comes_too_slowly_is_given_up() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    let started = Instant::now();
    let head = post(APP, "Content-Length: 1000\r\n", b"");
    let answer = program.public.ask_slowly(&head).await;
    assert_eq!(status(&answer), "408");
    assert_eq!(started.elapsed(), LIMITS.request_time);
    assert_eq!(app.count(), 0);
}

/// A site that waits until the test lets it go, and knows whether it was dropped.
#[derive(Default)]
pub struct Held {
    arrived: Notify,
    count: AtomicUsize,
    go: Notify,
    dropped: Arc<AtomicBool>,
    /// Asks the data endpoint before it answers, as a page does.
    data: Mutex<Option<(Street, Vec<u8>)>>,
}

impl Held {
    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// One waiting request gets its answer.
    pub fn let_go(&self) {
        self.go.notify_one();
    }
}

struct Tell(Arc<AtomicBool>);

impl Drop for Tell {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Site for Held {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async {
            let _tell = Tell(self.dropped.clone());
            self.arrived.notify_one();
            self.count.fetch_add(1, Ordering::SeqCst);
            self.go.notified().await;
            let data = self.data.lock().unwrap().take();
            let answer = match data {
                Some((street, bytes)) => street.ask(&bytes).await,
                None => "a page".into(),
            };
            Response::new(answer.into_bytes())
        })
    }
}

/// `Router::answer` relies on it: a visitor who leaves gives the machine back.
#[tokio::test(start_paused = true)]
async fn a_visitor_who_leaves_ends_the_request() {
    let held = Arc::new(Held::default());
    let program = program(held.clone(), vec![]);
    let mut connection = program.public.connect().unwrap();
    connection.write_all(&get(APP)).await.unwrap();
    soon(held.arrived.notified()).await;
    assert!(!held.dropped.load(Ordering::SeqCst));
    drop(connection);
    sleep(Duration::from_millis(1)).await;
    assert!(held.dropped.load(Ordering::SeqCst));
}

/// The page still needs its data while the program stops. If the data endpoint closed first, the
/// page would wait for its save and the stop for the page.
#[tokio::test(start_paused = true)]
async fn a_stop_lets_running_pages_end_with_their_data() {
    let held = Arc::new(Held::default());
    let program = program(held.clone(), vec![]);
    let ask = me(&program.room, "127.0.0.1:8081");
    *held.data.lock().unwrap() = Some((program.data.clone(), ask));
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    soon(held.arrived.notified()).await;

    let stop = tokio::spawn(program.shell.stop());
    sleep(Duration::from_secs(5)).await;
    assert!(!stop.is_finished());
    held.go.notify_one();
    let page = read_all(&mut page).await;
    assert_eq!(status(&page), "200");
    assert!(page.contains(r#""id":"pupil-1""#), "{page}");
    assert_eq!(soon(stop).await.unwrap(), CutOff::default());
    assert!(program.data.connect().is_none());
}

#[tokio::test(start_paused = true)]
async fn a_stop_takes_no_new_requests() {
    let held = Arc::new(Held::default());
    let program = program(held.clone(), vec![]);
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    soon(held.arrived.notified()).await;
    // This one stays open after its first answer.
    let mut idle = program.public.connect().unwrap();
    let request = format!("GET / HTTP/1.1\r\nHost: {MANAGE}\r\n\r\n");
    idle.write_all(request.as_bytes()).await.unwrap();
    sleep(Duration::from_millis(1)).await;
    assert_eq!(program.manage.count(), 1);

    let stop = tokio::spawn(program.shell.stop());
    sleep(Duration::from_millis(1)).await;
    assert!(program.public.connect().is_none());
    let _ = idle.write_all(&get(MANAGE)).await;
    read_all(&mut idle).await;
    assert_eq!(program.manage.count(), 1);
    held.go.notify_one();
    assert_eq!(soon(stop).await.unwrap(), CutOff::default());
}

/// An idle connection is no request, so nobody waits for it.
#[tokio::test(start_paused = true)]
async fn a_stop_without_requests_is_done_at_once() {
    let program = program(Named::new("app"), vec![]);
    let _idle = program.public.connect().unwrap();
    let _other = program.data.connect().unwrap();
    sleep(Duration::from_millis(1)).await;
    let asked = Instant::now();
    assert_eq!(soon(program.shell.stop()).await, CutOff::default());
    assert_eq!(asked.elapsed(), Duration::ZERO);
}

/// Runs until it is dropped, or until it is told to stop.
struct Endless {
    listens: bool,
}

impl Work for Endless {
    fn name(&self) -> &'static str {
        if self.listens { "good" } else { "deaf" }
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            if !self.listens {
                std::future::pending::<()>().await;
            }
            stop.asked().await;
            Ok(())
        })
    }
}

/// A page and a piece of work that never end: both are cut off, within one limit and not two.
#[tokio::test(start_paused = true)]
async fn a_stop_has_one_time_limit_for_everything() {
    let held = Arc::new(Held::default());
    let work: Vec<Arc<dyn Work>> = vec![
        Arc::new(Endless { listens: false }),
        Arc::new(Endless { listens: true }),
    ];
    let program = program(held.clone(), work);
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    soon(held.arrived.notified()).await;
    let running = [("deaf", WorkState::Running), ("good", WorkState::Running)];
    assert_eq!(program.shell.work(), running);

    let asked = Instant::now();
    let cut_off = soon(program.shell.stop()).await;
    assert_eq!(asked.elapsed(), LIMITS.stop_time);
    let expected = CutOff {
        requests: 1,
        work: vec!["deaf"],
    };
    assert_eq!(cut_off, expected);
    assert!(held.dropped.load(Ordering::SeqCst));
    assert!(program.data.connect().is_none());
}

struct Panics;

impl Site for Panics {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { panic!("planned") })
    }
}

#[tokio::test(start_paused = true)]
async fn a_request_that_panics_harms_no_other() {
    let program = program(Arc::new(Panics), vec![]);
    // An answer, and not a connection that breaks off.
    assert_eq!(status(&program.public.ask(&get(APP)).await), "500");
    assert_eq!(status(&program.public.ask(&get(MANAGE)).await), "200");
    assert_eq!(soon(program.shell.stop()).await, CutOff::default());
}
