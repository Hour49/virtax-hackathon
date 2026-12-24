//! Shows the map with invented wishes and an invented update that goes through all its steps, in 70 seconds.
//! The page is the real one. The ledger, virtax and the live database are fakes, and nobody has to sign in.
//!
//! `cargo run -p control --example map-show -- [WISHES] [SECOND]`, and then http://127.0.0.1:8086/map?words
//! With `SECOND`, the time stands still there. It begins again when the program is started again, or at another
//! second with `FROM=50`: the switch is at 57.
//!
//! `ROWS=10000 LEDGER=<a new file>` measures instead how long the map takes with so many rows of machines.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../../frame/browser.rs"]
mod browser;
#[path = "../room.rs"]
mod room;
mod rows;
#[path = "../../router/stage.rs"]
mod stage;
mod story;
#[path = "../../router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use browser::{Browser, MANAGE};
use control::shell::site::Site;
use room::{MapRoom, OWNER};
use std::net::Ipv4Addr;
use std::time::Instant;
use story::Story;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// So many bytes of a request are enough: it is a `GET` from a browser on this computer.
const MOST: u64 = 16_384;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Ok(rows) = std::env::var("ROWS") {
        let file = std::env::var_os("LEDGER").unwrap();
        return rows::measure(rows.parse().unwrap(), file.as_ref()).await;
    }
    let numbers: Vec<u64> = std::env::args()
        .skip(1)
        .map(|word| word.parse().unwrap())
        .collect();
    let wishes = numbers.first().copied().unwrap_or(12);
    let stands_at = numbers.get(1).copied();
    let from: u64 = std::env::var("FROM").map_or(0, |from| from.parse().unwrap());
    let port = std::env::var("PORT").map_or(8086, |port| port.parse().unwrap());

    let room = MapRoom::new().await;
    let mut owner = room.person(OWNER).await;
    // From here on the browser has its session for `manage`.
    // The address doesn't exist, so the map has not looked at anything yet.
    owner.open(MANAGE, "/map/nothing").await;
    let mut story = Story::new(wishes);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    println!("http://127.0.0.1:{port}/map?words");
    let begin = Instant::now();
    loop {
        let (socket, _) = listener.accept().await.unwrap();
        let second = stands_at.unwrap_or_else(|| from + begin.elapsed().as_secs());
        story.goes_to(&room, second).await;
        // An error here means that the browser went away.
        let _ = answer(socket, &room, &owner).await;
    }
}

async fn answer(mut socket: TcpStream, room: &MapRoom, owner: &Browser) -> std::io::Result<()> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") && (head.len() as u64) < MOST {
        match socket.read_u8().await {
            Ok(byte) => head.push(byte),
            Err(_) => return Ok(()),
        }
    }
    let head = String::from_utf8_lossy(&head);
    let path = head.split(' ').nth(1).unwrap_or("/map");
    let page = room.pages.answer(owner.get(MANAGE, path)).await;
    let mut text = format!("HTTP/1.1 {}\r\nconnection: close\r\n", page.status());
    for (name, value) in page.headers() {
        text += &format!("{name}: {}\r\n", value.to_str().unwrap());
    }
    text += &format!("content-length: {}\r\n\r\n", page.body().len());
    socket.write_all(text.as_bytes()).await?;
    socket.write_all(page.body()).await?;
    socket.shutdown().await
}
