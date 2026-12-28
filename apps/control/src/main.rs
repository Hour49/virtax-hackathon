//! `control <profile.json>` starts both listeners, prints their bound addresses, and drains on a signal.

use control::frame::{StartSteps, Starting};
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::log::log;
use control::shell::serve::{Entrance, Shell, Waiting};
use control::shell::settings::{Outside, Settings, SettingsError};
use control::shell::site::{Public, Sites};
use control::wiring::alone::Alone;
use control::wiring::offline_command::offline_command;
use control::wiring::system::SystemIds;
use control::wiring::{self, WiringError};
use std::io::{ErrorKind, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;

#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error("usage: control <profile.json>")]
    Arguments,
    #[error("cannot read profile file (at most 64 KiB of UTF-8)")]
    ProfileFile,
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Wiring(#[from] WiringError),
    #[error(
        "{}. This does it:\n{}",
        WiringError::NoFakes,
        offline_command(profile)
    )]
    NoFakes { profile: PathBuf },
    #[error("cannot bind {part}_address")]
    Listen { part: &'static str },
    /// With the `offline` profile, most often it is the same program, started twice. With `live`, the ledger is
    /// in use then, and that comes first.
    #[error(
        "{address} is taken. Stop the program that uses it, or change {part}_address in {}.",
        profile.display()
    )]
    Taken {
        address: SocketAddr,
        part: &'static str,
        profile: PathBuf,
    },
    #[error("{part}_address in {} can't be used: {address}: {why}", profile.display())]
    NoSuchAddress {
        address: SocketAddr,
        part: &'static str,
        profile: PathBuf,
        why: std::io::Error,
    },
    #[error("cannot register stop signals")]
    Signals,
    #[error("cannot initialize logging")]
    Logging,
    #[error("cannot report readiness")]
    Output,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), StartError> {
    log(LevelFilter::INFO, std::io::stderr)
        .try_init()
        .map_err(|_| StartError::Logging)?;
    // Rust's default hook prints arbitrary panic payloads, which may contain a request or a key.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map(ToString::to_string);
        tracing::error!(place, "task panicked");
    }));
    let (settings, profile) = settings()?;
    // Before the listeners: whoever has something else at these addresses needs the command too.
    if matches!(settings.outside, Outside::Fakes) && !cfg!(feature = "offline") {
        return Err(StartError::NoFakes { profile });
    }
    let mut terminate = stop_signal(SignalKind::terminate())?;
    let mut interrupt = stop_signal(SignalKind::interrupt())?;
    // Before the addresses: whoever starts the same program twice should not go and change its address.
    if let Outside::Real(real) = &settings.outside {
        // Only the end of the program gives it back: what a stop cuts off can write until then.
        std::mem::forget(Alone::with(&real.ledger_file)?);
    }
    let public = bind(settings.public_address, "public", &profile).await?;
    let data = bind(settings.data_address, "data", &profile).await?;
    let public_address = public
        .local_addr()
        .map_err(|_| StartError::Listen { part: "public" })?;
    let data_address = data
        .local_addr()
        .map_err(|_| StartError::Listen { part: "data" })?;
    // Both take from the same queue, so nobody is turned away when the second one takes over.
    let (public, meanwhile) = twice(public).map_err(|_| StartError::Listen { part: "public" })?;
    let steps = Arc::new(StartSteps::of(!settings.package.is_empty()));
    let meanwhile = Entrance {
        door: Box::new(meanwhile),
        site: Arc::new(Public::new(&settings.host, starting(&steps))),
    };
    let waiting = Waiting::start(meanwhile, settings.limits);
    let parts = tokio::select! {
        parts = wiring::connect(&settings, public_address.port(), &steps) => parts?,
        // What is half made then, the next start takes away, as after a crash.
        _ = terminate.recv() => return Ok(()),
        _ = interrupt.recv() => return Ok(()),
    };
    waiting.stop().await;
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, parts.sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(
                DataEndpoint::new(parts.doorman_key, parts.access).with_app(parts.contracts),
            ),
        },
        parts.work,
        settings.limits,
    );
    ready(public_address, data_address, &settings)?;
    tokio::select! { _ = terminate.recv() => {}, _ = interrupt.recv() => {} }
    let cut_off = shell.stop().await;
    if cut_off.requests != 0 || !cut_off.work.is_empty() {
        tracing::error!(requests = cut_off.requests, work = ?cut_off.work, "stop deadline reached");
    }
    Ok(())
}

/// And the file that they come from.
fn settings() -> Result<(Settings, PathBuf), StartError> {
    let mut arguments = std::env::args_os().skip(1);
    let profile = PathBuf::from(arguments.next().ok_or(StartError::Arguments)?);
    if arguments.next().is_some() {
        return Err(StartError::Arguments);
    }
    let mut text = String::new();
    std::fs::File::open(&profile)
        .and_then(|file| file.take(65_537).read_to_string(&mut text))
        .map_err(|_| StartError::ProfileFile)?;
    if text.len() > 65_536 {
        return Err(StartError::ProfileFile);
    }
    let settings = Settings::read(&text, &|name| std::env::var_os(name))?;
    Ok((settings, profile))
}

async fn bind(
    address: SocketAddr,
    part: &'static str,
    profile: &Path,
) -> Result<TcpListener, StartError> {
    let profile = profile.to_owned();
    TcpListener::bind(address).await.map_err(|why| {
        if why.kind() == ErrorKind::AddrInUse {
            StartError::Taken {
                address,
                part,
                profile,
            }
        } else {
            StartError::NoSuchAddress {
                address,
                part,
                profile,
                why,
            }
        }
    })
}

/// What stands at all our addresses until the parts are connected.
fn starting(steps: &Arc<StartSteps>) -> Sites {
    let page = Arc::new(Starting {
        ids: Arc::new(SystemIds),
        steps: steps.clone(),
    });
    Sites {
        app: page.clone(),
        trial: page.clone(),
        manage: page.clone(),
        views: page,
    }
}

fn twice(listener: TcpListener) -> std::io::Result<(TcpListener, TcpListener)> {
    let one = listener.into_std()?;
    let other = TcpListener::from_std(one.try_clone()?)?;
    Ok((TcpListener::from_std(one)?, other))
}

fn stop_signal(kind: SignalKind) -> Result<Signal, StartError> {
    signal(kind).map_err(|_| StartError::Signals)
}

/// The first line is for scripts, the second one for people: `127.0.0.1` would show them nothing.
fn ready(public: SocketAddr, data: SocketAddr, settings: &Settings) -> Result<(), StartError> {
    let router::Settings { scheme, host, .. } = wiring::visitors(settings, public.port());
    let mut output = std::io::stdout().lock();
    writeln!(output, "ready public={public} data={data}")
        .and_then(|()| writeln!(output, "Open {scheme}://app.{host}/ in a browser."))
        .and_then(|()| output.flush())
        .map_err(|_| StartError::Output)
}
