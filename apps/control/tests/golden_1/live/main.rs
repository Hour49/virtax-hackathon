//! What golden path 1 on virtax needs besides `control` itself, a browser and `vx` (`evidence/golden-1`):
//!
//! - `ledger FILE`: every wish and every machine that a running `control` has written down, as one line of JSON.
//! - `rehearse ADDRESS`: the whole program with the fakes and the small app of the offline test, for real browsers,
//!   until its input ends. So the people of the live run can be tried without virtax and without an AI.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../app.rs"]
mod app;
#[path = "../author.rs"]
mod author;
// Its people press nothing here: real browsers do.
#[allow(dead_code)]
#[path = "../browser.rs"]
mod browser;
#[allow(dead_code)]
#[path = "../../shell/stage.rs"]
mod shell;
#[allow(dead_code)]
#[path = "../town.rs"]
mod town;

use serde_json::json;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt, stdin};
use tokio::net::TcpListener;
use town::Town;
use yours_adapter_sqlite::SqliteLedger;
use yours_core::ports::ledger::Ledger;

/// Long enough for the page "We are working on your wish" to be seen.
const AN_ANSWER_TAKES: Duration = Duration::from_secs(4);

#[tokio::main]
async fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["ledger", file] => {
            let ledger = SqliteLedger::open(Path::new(file)).await.unwrap();
            let versions = ledger.versions().await.unwrap();
            let machines = ledger.machines_there().await.unwrap();
            println!("{}", json!({ "versions": versions, "machines": machines }));
        }
        ["rehearse", address] => {
            let door = TcpListener::bind(address).await.unwrap();
            let host = format!("localhost:{}", door.local_addr().unwrap().port());
            let (nobody, _) = shell::door();
            let _town = Town::behind(Box::new(door), nobody, &host, AN_ANSWER_TAKES).await;
            println!("http://app.{host}/");
            stdin().read_to_end(&mut Vec::new()).await.unwrap();
        }
        _ => panic!("ledger FILE, or rehearse ADDRESS"),
    }
}
