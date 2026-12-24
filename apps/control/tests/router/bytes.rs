//! Real HTTP over a local socket, where the bytes matter. Our own code sends them, because an HTTP
//! library would refuse to.

use crate::stage::{ANA, HOST, Plan, Stage, Tab, html, play};
use control::router::{OurPage, Settings, Show};
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, Public, Site, Sites};
use http::{Request, Response};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;
use yours_core::ports::router::PageGate;

/// The other addresses of ours. No test here may get this answer.
struct Elsewhere;

impl Site for Elsewhere {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { Response::new(b"elsewhere".to_vec()) })
    }
}

async fn entrance(site: Arc<dyn Site>) -> (Entrance, SocketAddr) {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = door.local_addr().unwrap();
    let door = Box::new(door);
    (Entrance { door, site }, address)
}

/// A router behind the public listener of the program, and a view that is open.
async fn listens() -> (Tab, SocketAddr, Shell) {
    let stage = Stage::new().await;
    let tab = stage.opens(ANA, Show::Current).await;
    let elsewhere = Arc::new(Elsewhere);
    let sites = Sites {
        app: elsewhere.clone(),
        trial: elsewhere.clone(),
        manage: elsewhere.clone(),
        views: stage.router.clone(),
    };
    let (public, address) = entrance(Arc::new(Public::new(HOST, sites))).await;
    let (data, _) = entrance(elsewhere).await;
    let limits = Limits {
        request_time: stage.router.settings().request_time,
        stop_time: Duration::from_secs(20),
        restarts: Restarts {
            most: 0,
            within: Duration::from_secs(1),
        },
    };
    let shell = Shell::start(public, data, vec![], limits);
    (tab, address, shell)
}

/// Sends the bytes and reads until the router closes the connection. If it does not, we stop after
/// two minutes, which is no time at all here.
async fn talk(address: SocketAddr, bytes: &[u8]) -> String {
    let stream = TcpStream::connect(address).await.unwrap();
    let (mut from, mut to) = stream.into_split();
    let bytes = bytes.to_vec();
    // The router may answer and close before it has read everything. The connection stays open.
    let writes = tokio::spawn(async move {
        let _ = to.write_all(&bytes).await;
        std::future::pending::<()>().await;
    });
    let mut answer = vec![];
    let reads = async { while matches!(from.read_buf(&mut answer).await, Ok(1..)) {} };
    let _ = tokio::time::timeout(Duration::from_secs(120), reads).await;
    writes.abort();
    String::from_utf8_lossy(&answer).into_owned()
}

fn status(answer: &str) -> &str {
    answer.get(9..12).unwrap_or("none")
}

fn head(tab: &Tab, line: &str) -> String {
    let (address, cookie) = (&tab.view.address, &tab.cookie);
    format!("{line} HTTP/1.1\r\nhost: {address}\r\ncookie: {cookie}\r\nsec-fetch-dest: iframe\r\n")
}

/// Everything of a save but the length and the body.
fn save_head(tab: &Tab) -> String {
    let origin = &tab.view.address;
    let kind = "application/x-www-form-urlencoded";
    let head = head(tab, "POST /steps");
    format!("{head}origin: https://{origin}\r\ncontent-type: {kind}\r\n")
}

#[test]
fn a_page_and_a_save_go_through_a_socket() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let get = head(&tab, "GET /steps?a=%2F");
        let answer = talk(
            address,
            format!("{get}connection: close\r\n\r\n").as_bytes(),
        )
        .await;
        assert_eq!(status(&answer), "200", "{answer}");
        let (headers, body) = answer.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, "the main app of release-1");
        assert!(headers.to_lowercase().contains("connection-allowlist:"));
        assert!(!headers.to_lowercase().contains("\r\nserver:"));
        assert_eq!(tab.stage.last_sent().request.path, "/steps?a=%2F");

        let form = tab.form().await;
        let body = format!("_form_id={form}&text=hello");
        let post = save_head(&tab);
        let length = body.len();
        let post = format!("{post}content-length: {length}\r\nconnection: close\r\n\r\n{body}");
        assert_eq!(status(&talk(address, post.as_bytes()).await), "200");
        assert_eq!(tab.stage.last_sent().request.body, body.as_bytes());
        tab.stage.watch.assert_clean();
    });
}

/// PHP makes the same name of `-` and `_`. The watch lets one pass through, and it must be ours.
#[test]
fn forged_identity_headers_in_every_spelling_change_nothing() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let spellings = [
            "X-App-Pass: forged",
            "x-app-pass: forged\r\nx-app-pass: forged",
            "X_App_Pass: forged",
            "x-app_pass: forged",
            "X-APP-PASS: forged",
            "x-app-pass : forged",
            " x-app-pass: forged",
            "x-app-pass:forged",
            "x-app-form-id: ffffffffffffffffffffffffffffffff",
            "X_App_Form_Id: ffffffffffffffffffffffffffffffff",
            "x-app-person: pupil-2",
            "HTTP_X_APP_PASS: forged",
            "connection: x-app-pass",
            "accept: a\r\n\tx-app-pass: forged",
            "accept: a\nx-app-pass: forged",
            "accept: a\rx-app-pass: forged",
            "proxy: http://evil.test/",
        ];
        for spelling in spellings {
            let before = tab.stage.watch.sent().len();
            let get = head(&tab, "GET /");
            let request = format!("{get}{spelling}\r\nconnection: close\r\n\r\n");
            let answer = talk(address, request.as_bytes()).await;
            let sent = tab.stage.watch.sent();
            match status(&answer) {
                "200" => {
                    assert_eq!(sent.len(), before + 1);
                    let pass = &sent[before].page.pass;
                    assert_eq!(pass.person.as_str(), ANA, "{spelling}");
                    let headers = sent[before].request.headers.iter();
                    let mut ours = headers.filter(|(name, _)| name.starts_with("x-app-"));
                    let is_forged = |value: &str| value == "forged" || value == "f".repeat(32);
                    assert!(!ours.any(|(_, value)| is_forged(value)), "{spelling}");
                }
                "400" => assert_eq!(sent.len(), before, "{spelling}"),
                other => panic!("{spelling}: {other} {answer}"),
            }
        }
        tab.stage.watch.assert_clean();
    });
}

/// Two hosts, or a whole address with another host than the header, could mean two views.
#[test]
fn a_request_with_two_hosts_is_refused() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let (own, cookie) = (tab.view.address.clone(), tab.cookie.clone());
        let end = format!("cookie: {cookie}\r\nconnection: close\r\n\r\n");
        let heads = [
            format!("GET / HTTP/1.1\r\nhost: {own}\r\nhost: app.{HOST}\r\n"),
            format!("GET / HTTP/1.1\r\nhost: app.{HOST}\r\nhost: {own}\r\n"),
            format!("GET / HTTP/1.1\r\nhost: {own}\r\nhost: {own}\r\n"),
            format!("GET / HTTP/1.1\r\nhost: {own}, app.{HOST}\r\n"),
            format!("GET http://app.{HOST}/ HTTP/1.1\r\nhost: {own}\r\n"),
            format!("GET http://{own}/ HTTP/1.1\r\nhost: app.{HOST}\r\n"),
            "GET / HTTP/1.1\r\n".to_owned(),
        ];
        for head in heads {
            let answer = talk(address, format!("{head}{end}").as_bytes()).await;
            assert!(["400", "404"].contains(&status(&answer)), "{head}{answer}");
        }
        assert!(tab.stage.watch.leases().is_empty());
    });
}

/// If two programs disagree about where a request ends, a second one hides in its body.
#[test]
fn a_hidden_second_request_never_arrives() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let form = tab.form().await;
        let hidden = format!("{}\r\n", head(&tab, "GET /hidden"));
        let body = format!("_form_id={form}");
        let chunk = format!("{:x}\r\n{body}\r\n0\r\n\r\n", body.len());
        let length = body.len();
        let chunked = "transfer-encoding: chunked\r\n";
        let tails = [
            format!("{chunked}content-length: 4\r\n\r\n{chunk}"),
            format!("content-length: 4\r\n{chunked}\r\n{chunk}"),
            format!("content-length: {length}\r\n{chunked}\r\n{body}"),
            format!("content-length: {length}\r\ncontent-length: 4\r\n\r\n{body}"),
            format!("transfer-encoding: chunked, identity\r\n\r\n{chunk}"),
            format!("transfer-encoding: xchunked\r\ncontent-length: {length}\r\n\r\n{body}"),
            format!("content-length: +{length}\r\n\r\n{body}"),
        ];
        for tail in tails {
            let request = format!("{}{tail}{hidden}", save_head(&tab));
            talk(address, request.as_bytes()).await;
            let sent = tab.stage.watch.sent();
            let paths = sent.iter().map(|one| one.request.path.as_str());
            assert!(!paths.into_iter().any(|path| path == "/hidden"), "{tail}");
        }
        tab.stage.watch.assert_clean();
    });
}

/// The router says so as soon as it knows, and does not read on.
#[test]
fn a_body_over_the_limit_is_refused_early() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let begin = Instant::now();
        let long = format!("{}content-length: 1048577\r\n\r\n", save_head(&tab));
        assert_eq!(status(&talk(address, long.as_bytes()).await), "413");

        let mut endless = format!("{}transfer-encoding: chunked\r\n\r\n", save_head(&tab));
        for _ in 0..17 {
            endless.push_str(&format!("10000\r\n{}\r\n", "a".repeat(0x10000)));
        }
        assert_eq!(status(&talk(address, endless.as_bytes()).await), "413");
        assert!(begin.elapsed() < Settings::new("https", HOST).request_time);
        assert!(tab.stage.watch.leases().is_empty());
    });
}

/// A slow or stuck browser is given up, and never holds a machine.
#[test]
fn a_request_that_never_ends_is_given_up() {
    play(async {
        let (tab, address, _shell) = listens().await;
        let time = Settings::new("https", HOST).request_time;
        let body = format!("{}content-length: 100\r\n\r\n_form_id=", save_head(&tab));
        for request in [head(&tab, "GET /"), body, String::new()] {
            let begin = Instant::now();
            let answer = talk(address, request.as_bytes()).await;
            if request.contains("_form_id") {
                // The text is lost here, and the page says so.
                assert_eq!(status(&answer), "408");
                assert_eq!(tab.stage.watch.last_said(), OurPage::TooSlow);
            }
            let took = begin.elapsed();
            assert!(took <= time + Duration::from_secs(1), "{took:?}");
        }
        assert!(tab.stage.watch.leases().is_empty());
    });
}

/// The browser closes the connection while the app works.
#[test]
fn a_browser_that_goes_away_frees_the_machine() {
    play(async {
        let (tab, address, _shell) = listens().await;
        tab.stage.watch.plan("/never", Plan::Never);
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request = format!("{}\r\n", head(&tab, "GET /never"));
        stream.write_all(request.as_bytes()).await.unwrap();
        crate::stage::settle().await;
        assert_eq!(tab.stage.watch.sent().len(), 1);
        drop(stream);
        let begin = Instant::now();
        tab.stage.router.close().await;
        assert!(begin.elapsed() < Duration::from_secs(1));
        tab.stage.watch.assert_clean();
    });
}

/// Bytes of the app cannot begin a header or an answer of their own.
#[test]
fn the_app_cannot_write_into_the_head_of_the_answer() {
    play(async {
        let (tab, address, _shell) = listens().await;
        for value in ["text/html\r\nset-cookie: a=1", "text/html\nset-cookie: a=1"] {
            let mut page = html(200, "hello");
            page.headers = vec![("content-type".to_owned(), value.to_owned())];
            tab.stage.watch.plan("/bad", Plan::Page(page));
            let get = head(&tab, "GET /bad");
            let request = format!("{get}connection: close\r\n\r\n");
            let answer = talk(address, request.as_bytes()).await;
            assert_ne!(status(&answer), "none");
            assert!(!answer.to_lowercase().contains("set-cookie"), "{answer}");
        }
        tab.stage.watch.assert_clean();
    });
}
