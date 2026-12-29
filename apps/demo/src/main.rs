//! `demo [--check] [--port <number>]`: the demo without virtax. `demo/start` starts it.

use demo::MOST_NEW;
use demo::docker::Cli;
use demo::owner_checks::owner_checks;
use demo::recorded::recorded;
use demo::run::Run;
use demo::start::{Failed, Settings, run};
use std::env::consts::OS;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::Arc;
use tokio::signal::unix::{SignalKind, signal};

/// Of this checkout, wherever the program is started.
const APP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../guests/class-app");

#[derive(Debug, PartialEq, Eq)]
struct Words {
    check: bool,
    port: u16,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum NotStarted {
    #[error("usage: demo/start [--check] [--port <number>]")]
    Usage,
    #[error("--virtax is not built yet.\nWithout it, demo/start shows the product without virtax.")]
    Virtax,
}

impl Words {
    fn read(words: impl IntoIterator<Item = OsString>) -> Result<Self, NotStarted> {
        let (mut check, mut port) = (false, None);
        let mut words = words.into_iter();
        while let Some(word) = words.next() {
            match word.to_str() {
                Some("--virtax") => return Err(NotStarted::Virtax),
                Some("--check") if !check => check = true,
                Some("--port") if port.is_none() => {
                    let number = words.next();
                    let number = number
                        .as_ref()
                        .and_then(|number| number.to_str()?.parse().ok());
                    // With 0, the system would choose one.
                    port = Some(number.filter(|port| *port != 0).ok_or(NotStarted::Usage)?);
                }
                Some(_) | None => return Err(NotStarted::Usage),
            }
        }
        let port = port.unwrap_or(8080);
        Ok(Self { check, port })
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let words = match Words::read(std::env::args_os().skip(1)) {
        Ok(words) => words,
        Err(why) => {
            complain(&why);
            return ExitCode::from(2);
        }
    };
    match start(words).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            if let Failed::Left {
                after: Some(first), ..
            } = &why
            {
                complain(first);
            }
            complain(&why);
            ExitCode::FAILURE
        }
    }
}

/// The terminal may be closed, and that must not become another failure.
fn complain(why: &dyn std::error::Error) {
    let _ = writeln!(io::stderr(), "{why}");
}

async fn start(words: Words) -> Result<(), Failed> {
    // Before anything is made, so that no signal ends the program without its cleanup.
    let deaf = |why| Failed::Broken(format!("it can't listen to signals: {why}"));
    let mut interrupt = signal(SignalKind::interrupt()).map_err(deaf)?;
    let mut terminate = signal(SignalKind::terminate()).map_err(deaf)?;
    let mut hangup = signal(SignalKind::hangup()).map_err(deaf)?;
    let stop = async {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
            _ = hangup.recv() => {}
        }
    };
    let this = Run::this().ok_or(match OS {
        "linux" => Failed::NotKnown("when it was started"),
        other => Failed::NotLinux(other),
    })?;
    let owner_checks = owner_checks();
    let owner_checks = owner_checks
        .map_err(|why| Failed::Broken(format!("the owner's checks can't be read: {why}")))?;
    let settings = Settings {
        run: this,
        port: words.port,
        check: words.check,
        app: APP.into(),
        system: OS,
        free_memory: std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| free_memory(&text)),
        recorded: recorded(),
        owner_checks,
        most_new: MOST_NEW,
    };
    run(settings, Arc::new(Cli), &mut io::stdout(), stop).await
}

/// In bytes. What programs can still get, without what the system gives back only in need.
fn free_memory(meminfo: &str) -> Option<u64> {
    let mut lines = meminfo.lines();
    let free = lines.find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = free.trim().strip_suffix(" kB")?.parse().ok()?;
    kilobytes.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_read_in_any_order() {
        let read = |words: &str| Words::read(words.split_whitespace().map(OsString::from));
        let words = |check, port| Ok(Words { check, port });
        assert_eq!(read(""), words(false, 8080));
        assert_eq!(read("--check --port 8090"), words(true, 8090));
        assert_eq!(read("--port 8090 --check"), words(true, 8090));
        assert_eq!(read("--port 1 --port 2"), Err(NotStarted::Usage));
        assert_eq!(read("--check --virtax"), Err(NotStarted::Virtax));
    }

    #[test]
    fn free_is_what_programs_can_still_get() {
        let text = "MemTotal:       16000000 kB\nMemFree:          100000 kB\nMemAvailable:    3000000 kB\n";
        assert_eq!(free_memory(text), Some(3_000_000 << 10));
        assert_eq!(free_memory("MemTotal:       16000000 kB\n"), None);
    }
}
