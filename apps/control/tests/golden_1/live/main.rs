//! What golden path 1 on virtax needs besides a browser and `vx` (`evidence/golden-1`):
//!
//! - `serve PROFILE`: `control` with its own wiring, and nothing in the place of any part of it.
//! - `rehearse ADDRESS`: the whole program with the fakes and the small app of the offline test, for real browsers.
//!   So the people of the live run can be tried without virtax and without an AI.
//!
//! Both say one line when they are ready. Then each line `ledger` on the input gets one line of JSON: every wish, every
//! machine and every open operation that is written down. It comes through the connection of the program itself, because
//! whoever opens the file a second time holds up its commits. A TERM or the end of the input stops them.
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

use control::frame::StartSteps;
use control::shell::data::DataEndpoint;
use control::shell::log::log;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Outside, Settings};
use control::shell::site::Public;
use control::wiring::alone::Alone;
use control::wiring::connect;
use serde_json::json;
use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;
use town::Town;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;
use yours_core::ports::ledger::Ledger;

/// Long enough for the page "We are working on your wish" to be seen.
const AN_ANSWER_TAKES: Duration = Duration::from_secs(4);

#[tokio::main]
async fn main() {
    // The builder says there what the test of a wish said.
    or_end(log(LevelFilter::INFO, std::io::stderr).try_init());
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["serve", profile] => serve(profile).await,
        ["rehearse", address] => {
            let door = TcpListener::bind(address).await.unwrap();
            let host = format!("localhost:{}", door.local_addr().unwrap().port());
            let (nobody, _) = shell::door();
            let town = Town::behind(Box::new(door), nobody, &host, AN_ANSWER_TAKES).await;
            println!("http://app.{host}/");
            answers(&*town.ledger).await;
        }
        _ => panic!("serve PROFILE, or rehearse ADDRESS"),
    }
}

/// As in `main.rs` of `control`, but for the page that people see while it starts.
async fn serve(profile: &str) {
    // What a panic says may contain a request or a key.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map(ToString::to_string);
        tracing::error!(place, "task panicked");
    }));
    let text = or_end(std::fs::read_to_string(profile));
    let settings = or_end(Settings::read(&text, &|name| std::env::var_os(name)));
    // An example always has the fakes in it, so `connect` would take them without a word.
    let Outside::Real(real) = &settings.outside else {
        eprintln!("only the live profile");
        std::process::exit(1)
    };
    // Until the program ends: nobody else may have this ledger.
    std::mem::forget(or_end(Alone::with(&real.ledger_file)));
    let public = or_end(TcpListener::bind(settings.public_address).await);
    let data = or_end(TcpListener::bind(settings.data_address).await);
    let port = settings.public_address.port();
    let parts = or_end(connect(&settings, port, &StartSteps::default()).await);
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, parts.sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(DataEndpoint::new(parts.doorman_key, parts.access)),
        },
        parts.work,
        settings.limits,
    );
    println!("ready");
    answers(&*parts.ledger).await;
    let cut_off = shell.stop().await;
    if cut_off.requests != 0 || !cut_off.work.is_empty() {
        tracing::error!(requests = cut_off.requests, work = ?cut_off.work, "stop deadline reached");
    }
}

/// One line after the other, so there is only one read at a time.
async fn answers(ledger: &dyn Ledger) {
    let mut terminate = signal(SignalKind::terminate()).unwrap();
    // In a thread of its own: with the input of tokio, the program would wait for one more line before it ends.
    let (input, mut lines) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            if input.send(or_end(line)).is_err() {
                return;
            }
        }
    });
    loop {
        let line = tokio::select! {
            line = lines.recv() => line,
            _ = terminate.recv() => None,
        };
        match line.as_deref() {
            Some("ledger") => {
                let versions = or_end(ledger.versions().await);
                let machines = or_end(ledger.machines_there().await);
                let operations = or_end(ledger.open_operations().await);
                println!(
                    "{}",
                    json!({ "versions": versions, "machines": machines, "operations": operations })
                );
            }
            Some(_) => panic!("only `ledger`"),
            None => return,
        }
    }
}

/// Says why, which the panic of `serve` doesn't.
fn or_end<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(1)
    })
}
