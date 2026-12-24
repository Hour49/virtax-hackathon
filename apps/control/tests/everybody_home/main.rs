//! One visit of `evidence/everybody-home/live.sh`, at a small server in the place of `control`. It gives the answers of
//! the test one after the other, and our own pages are the real ones.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../copy_switch/live/savers.rs"]
mod savers;
mod visits;

use control::frame::{FORM_ID, Pages, SIGN_IN};
use control::router::{OurPage, OurPages};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use visits::{Save, visit};

/// Long enough for every test here. The one about the limit has none at all.
const LIMIT: Duration = Duration::from_secs(60);
const SAVE: Save<'_> = Save::There("save-pupil-3-7");

fn whole(content: &str) -> String {
    format!("HTTP/1.1 200 OK\r\n\r\n<html><nav></nav>{content}</html>")
}

fn starting() -> String {
    let page = Pages.html(&OurPage::Starting { typed: None });
    format!(
        "HTTP/1.1 503 Service Unavailable\r\n\r\n{}",
        String::from_utf8(page).unwrap()
    )
}

/// Everybody can sign in and gets the frame with the app. The pages of the app are these, in this order, whatever the
/// path is. Gives the address, and every path of the app that somebody asked for.
async fn server(pages: Vec<String>) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (mut pages, seen) = (VecDeque::from(pages), asked.clone());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read(&mut stream).await;
            let answer = if request.contains("Host: app.localhost") {
                ours(&request, address.port())
            } else if request.starts_with("GET /enter ") {
                "HTTP/1.1 303 See Other\r\nset-cookie: page=1; Path=/\r\n\r\n".to_owned()
            } else {
                let path = request.split(' ').nth(1).unwrap().to_owned();
                seen.lock().unwrap().push(path);
                // More than the test has: this ends the server, and the test sees no answer.
                pages.pop_front().unwrap()
            };
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    (address, asked)
}

fn ours(request: &str, port: u16) -> String {
    if request.starts_with(&format!("POST {SIGN_IN} ")) {
        "HTTP/1.1 303 See Other\r\nset-cookie: session=1; Path=/\r\n\r\n".to_owned()
    } else if request.contains("Cookie: session=1\r\n") {
        whole(&format!(
            "<iframe src=\"http://v.localhost:{port}/enter\"></iframe>"
        ))
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nset-cookie: browser=1; Path=/\r\n\r\n<input name=\"{FORM_ID}\" value=\"1\">"
        )
    }
}

/// The head of the request, and as much after it as the head says.
async fn read(stream: &mut tokio::net::TcpStream) -> String {
    let (mut request, mut part) = (String::new(), [0; 4096]);
    loop {
        if let Some((head, body)) = request.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "));
            if body.len() >= length.unwrap().parse().unwrap() {
                return request;
            }
        }
        let count = stream.read(&mut part).await.unwrap();
        assert!(count > 0, "half a request: {request}");
        request.push_str(std::str::from_utf8(&part[..count]).unwrap());
    }
}

async fn pupil(pages: Vec<String>, limit: Duration) -> (String, Vec<String>) {
    let (address, asked) = server(pages).await;
    let found = visit(address, "pupil-3", SAVE, limit).await;
    let asked = asked.lock().unwrap().clone();
    (found, asked)
}

fn wish() -> String {
    whole("<p>Tasks handed in: 3</p>")
}

#[tokio::test]
async fn whoever_is_asked_to_wait_loads_it_again_until_wish_and_save_are_there() {
    let save = whole("<p>save-pupil-3-6</p><p>save-pupil-3-7</p>");
    let pages = vec![starting(), starting(), wish(), save];
    let (found, asked) = pupil(pages, LIMIT).await;
    assert_eq!(found, "wish and save");
    assert_eq!(asked, ["/", "/", "/", "/messages"]);
}

#[tokio::test]
async fn nobody_waits_for_ever() {
    let (found, asked) = pupil(vec![starting()], Duration::ZERO).await;
    assert_eq!(found, "still asked-to-wait 503");
    assert_eq!(asked, ["/"]);
}

#[tokio::test]
async fn a_missing_wish_or_save_is_said_at_once() {
    let other = whole("<p>save-pupil-3-6</p><p>save-pupil-3-70</p>");
    for (pages, wanted) in [
        (vec![whole("<p>Home</p>")], "the wish is not there"),
        (vec![wish(), other], "the save is not there"),
    ] {
        assert_eq!(pupil(pages, LIMIT).await.0, wanted);
    }
}

#[tokio::test]
async fn a_broken_page_is_not_loaded_again() {
    let cut_off = "HTTP/1.1 200 OK\r\n\r\n<html><nav></nav>Tasks handed in".to_owned();
    let error = "HTTP/1.1 502 Bad Gateway\r\n\r\n<title>Oh</title>".to_owned();
    for (page, wanted) in [
        (cut_off, "broken cut-off"),
        (error, "broken 502 Oh"),
        (String::new(), "broken no-answer"),
    ] {
        let (found, asked) = pupil(vec![page], LIMIT).await;
        assert_eq!((found.as_str(), asked.len()), (wanted, 1));
    }
}

#[tokio::test]
async fn a_message_that_was_put_away_has_to_be_away_while_others_are_there() {
    for (messages, wanted) in [
        ("<p>save-pupil-1-3</p>", "wish and save"),
        (
            "<p>save-pupil-1-3</p><p>save-pupil-1-4</p>",
            "the message is there again",
        ),
        ("", "no message is there"),
    ] {
        let page = whole(&format!("<h2>Messages to deal with</h2>{messages}"));
        let (address, _) = server(vec![page.clone(), page]).await;
        let save = Save::Away("save-pupil-1-4");
        assert_eq!(visit(address, "parent-1", save, LIMIT).await, wanted);
    }
}
