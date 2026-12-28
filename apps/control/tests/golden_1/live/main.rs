//! What golden path 1 on virtax needs besides a browser and `vx` (`evidence/golden-1`):
//!
//! - `serve PROFILE`: `control` with its own wiring, and nothing in the place of any part of it.
//! - `stands`: the same `serve`, with containers and a fake in the place of virtax (`stands.rs`). `whole-wish.sh` starts it.
//! - `rehearse ADDRESS`: the whole program with the fakes and the small app of the offline test, for real browsers.
//!   So the people of the live run can be tried without virtax and without an AI. With `tasks` behind it, the app has names that
//!   we know, so that somebody can point at them (`evidence/browser/widget.js`).
//!
//! Each says one line when they are ready. Then each line `ledger` on the input gets one line of JSON: every wish, every
//! machine, every update and every open operation that is written down (`line.rs`). It comes through the connection of the program itself, because
//! whoever opens the file a second time holds up its commits. A TERM or the end of the input stops them.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../app.rs"]
mod app;
#[path = "../../whole_update/apps.rs"]
mod apps;
#[path = "../author.rs"]
mod author;
#[allow(dead_code)]
#[path = "../../whole_update/docker.rs"]
mod docker;
mod line;
#[allow(dead_code)]
#[path = "../../whole_wish/stage.rs"]
mod stage;
mod stands;
#[path = "../../whole_update/virtax.rs"]
mod virtax;
#[allow(dead_code)]
#[path = "../../release_checks/wire.rs"]
mod wire;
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
use control::shell::log::log;
use control::shell::serve::{CutOff, Entrance, Shell};
use control::shell::settings::{Outside, Settings};
use control::shell::site::Public;
use control::updates::OwnersUpdate;
use control::wiring::alone::Alone;
use control::wiring::connect;
use stage::Server;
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
        ["serve", profile] => {
            let text = or_end(std::fs::read_to_string(profile));
            let settings = Settings::read(&text, &|name| std::env::var_os(name));
            serve(&or_end(settings), None).await;
        }
        ["stands"] => stands::serve().await,
        ["rehearse", address, ref more @ ..] => {
            let home = match more {
                [] => app::HOME,
                ["tasks"] => app::TASKS,
                _ => panic!("rehearse ADDRESS, or rehearse ADDRESS tasks"),
            };
            let door = TcpListener::bind(address).await.unwrap();
            let host = format!("localhost:{}", door.local_addr().unwrap().port());
            let (nobody, _) = shell::door();
            let town = Town::showing(home, Box::new(door), nobody, &host, AN_ANSWER_TAKES).await;
            println!("http://app.{host}/");
            answers(&*town.ledger, None, None).await;
        }
        _ => panic!("serve PROFILE, stands, or rehearse ADDRESS"),
    }
}

/// As in `main.rs` of `control`, but for the page that people see while it starts. `stage`: what stands in the place of
/// virtax. It changes only who connects, and whom the apps ask for data: there is no doorman then.
async fn serve(settings: &Settings, stage: Option<&Server>) -> CutOff {
    // What a panic says may contain a request or a key.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map(ToString::to_string);
        tracing::error!(place, "task panicked");
    }));
    // An example always has the fakes in it, so `connect` would take them without a word.
    let Outside::Real(real) = &settings.outside else {
        eprintln!("only the live profile");
        std::process::exit(1)
    };
    // Until the program ends: nobody else may have this ledger.
    std::mem::forget(or_end(Alone::with(&real.ledger_file)));
    let public = or_end(TcpListener::bind(settings.public_address).await);
    let data = or_end(TcpListener::bind(settings.data_address).await);
    let port = or_end(public.local_addr()).port();
    let steps = StartSteps::of(!settings.package.is_empty());
    let parts = or_end(match stage {
        None => connect(settings, port, &steps).await,
        Some(stage) => {
            stage.line.asks_at(or_end(data.local_addr()));
            stage.connects(port, &steps).await
        }
    });
    let endpoint = parts.data_endpoint();
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, parts.sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(endpoint),
        },
        parts.work,
        settings.limits,
    );
    println!("ready");
    let stage = stage.map(|stage| (stage, port));
    answers(&*parts.ledger, parts.owners_update.as_deref(), stage).await;
    let cut_off = shell.stop().await;
    if cut_off.requests != 0 || !cut_off.work.is_empty() {
        tracing::error!(requests = cut_off.requests, work = ?cut_off.work, "stop deadline reached");
    }
    cut_off
}

/// One line after the other, so there is only one read at a time.
async fn answers(
    ledger: &dyn Ledger,
    update: Option<&OwnersUpdate>,
    stage: Option<(&Server, u16)>,
) {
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
            Some("ledger") => println!("{}", or_end(line::of(ledger, update).await)),
            Some(asked) => match stage {
                Some((server, port)) => println!("{}", stands::says(server, port, asked).await),
                None => panic!("only `ledger`"),
            },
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
