//! `control` with its own wiring, and nothing in the place of any part of it. The script asks how the update
//! stands, one line at a time, and gets one line as the answer. It only looks: the owner's buttons are pressed on
//! their real pages (`owner.rs`).

use crate::planted;
use crate::savers::now;
use control::frame::StartSteps;
use control::shell::log::log;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Real, Settings};
use control::shell::site::Public;
use control::updates::{OwnersUpdate, Standing};
use control::wiring::alone::Alone;
use control::wiring::{Parts, connect};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader, stdin};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::time::sleep;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;
use yours_core::ids::UpdateId;
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::ports::ledger::Ledger;
use yours_core::version::{Try, UpdateRecord};

struct Desk {
    update: Arc<OwnersUpdate>,
    reads: Arc<Mutex<Reads>>,
}

/// Every look into the ledger, through the connection of `control` itself: whoever opens the file a second time holds
/// up its commits. The looks wait in the same queue as the data requests. So there is only one at a time, and it writes
/// down when it had its answer and after how many ms, in the words of `control_waits.py`.
struct Reads {
    ledger: Arc<dyn Ledger>,
    update: Option<UpdateId>,
    log: File,
}

impl Reads {
    /// The last update. As soon as it is known, only its row is read. A run has only one.
    async fn update(&mut self) -> Option<UpdateRecord> {
        let since = Instant::now();
        let row = match &self.update {
            Some(id) => self.ledger.update(id).await.unwrap(),
            None => self.ledger.updates().await.unwrap().pop(),
        };
        self.took(since);
        self.update = row.as_ref().map(|one| one.id.clone());
        row
    }

    /// Has the last build of this wish the mistake that is in this kept answer? `None`: there is no such build.
    async fn has_mistake(&mut self, wish: &str, answer: &str) -> Option<bool> {
        let update = self.update().await?;
        let mut rows = update.versions.into_iter();
        let (_, row) = rows.find(|(version, _)| version.as_str() == wish)?;
        let Try::Built(new) = row.tries?.last else {
            return None;
        };
        let since = Instant::now();
        let version = self.ledger.version(&new.version).await.unwrap();
        self.took(since);
        let build = version?.build.filter(|build| build.hash == new.build)?;
        Some(planted::has(&build.change, &planted::mistake_in(answer)))
    }

    async fn machines(&mut self) -> Vec<MachineRecord> {
        let since = Instant::now();
        let machines = self.ledger.machines().await.unwrap();
        self.took(since);
        machines
    }

    fn took(&mut self, since: Instant) {
        let ms = since.elapsed().as_secs_f64() * 1000.0;
        writeln!(self.log, "{} read {ms:.2}", now()).unwrap();
    }
}

fn appends(file: &Path) -> File {
    let file = OpenOptions::new().create(true).append(true).open(file);
    file.unwrap()
}

/// Says why, which the panic of `serve` doesn't.
fn or_end<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(1)
    })
}

/// `real`: of these settings.
pub async fn serve(settings: &Settings, real: &Real, steps: PathBuf) {
    // As in the real program. The script keeps it as `desk.said`.
    or_end(log(LevelFilter::INFO, std::io::stderr).try_init());
    // What a panic says may contain a request or a key.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map(ToString::to_string);
        tracing::error!(place, "task panicked");
    }));
    // Until the program ends: nobody else may have this ledger.
    std::mem::forget(or_end(Alone::with(&real.ledger_file)));
    let public = or_end(TcpListener::bind(settings.public_address).await);
    let data = or_end(TcpListener::bind(settings.data_address).await);
    let port = settings.public_address.port();
    let begins = StartSteps::of(!settings.package.is_empty());
    let parts = or_end(connect(settings, port, &begins).await);
    let endpoint = parts.data_endpoint();
    let Parts {
        sites,
        work,
        owners_update,
        ledger,
        ..
    } = parts;
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(endpoint),
        },
        work,
        settings.limits,
    );
    let reads = Arc::new(Mutex::new(Reads {
        ledger,
        update: None,
        log: appends(&steps.with_file_name("reads")),
    }));
    let desk = Desk {
        update: owners_update.unwrap(),
        reads: reads.clone(),
    };
    tokio::spawn(write_down(reads, steps));
    println!("ready");
    let mut lines = BufReader::new(stdin()).lines();
    while let Some(line) = lines.next_line().await.unwrap() {
        let words: Vec<_> = line.split(' ').collect();
        println!("{}", desk.does(&words).await);
    }
    shell.stop().await;
}

/// The ledger keeps only the last failure of a version. So this reads it again and again, and writes down each
/// change of a version's row: when, which one, and the row.
async fn write_down(reads: Arc<Mutex<Reads>>, steps: PathBuf) {
    let (mut file, start) = (appends(&steps), Instant::now());
    let mut rows = BTreeMap::new();
    loop {
        let update = reads.lock().await.update().await;
        for (version, row) in update.iter().flat_map(|one| &one.versions) {
            let row = serde_json::to_string(row).unwrap();
            if rows.get(version) != Some(&row) {
                let at = start.elapsed().as_millis();
                writeln!(file, "{at} {version} {row}").unwrap();
                rows.insert(version.clone(), row);
            }
        }
        // Often enough for a row that is there for half a second.
        sleep(Duration::from_millis(200)).await;
    }
}

impl Desk {
    async fn does(&self, words: &[&str]) -> String {
        match *words {
            ["stands"] => self.stands().await,
            // Everything that the ledger knows about the last update, as JSON.
            ["found"] => {
                let update = self.reads.lock().await.update().await;
                serde_json::to_string(&update).unwrap()
            }
            // Whether the build of this wish that the owner is asked about has the mistake of this file.
            ["has-mistake", wish, file] => {
                let answer = std::fs::read_to_string(file).unwrap();
                match self.reads.lock().await.has_mistake(wish, &answer).await {
                    Some(true) => "yes".to_owned(),
                    Some(false) => "no".to_owned(),
                    None => "no build".to_owned(),
                }
            }
            // Every machine that is not gone, as JSON.
            ["machines"] => {
                let mut machines = self.reads.lock().await.machines().await;
                machines.retain(|one| one.state != MachineState::Gone);
                serde_json::to_string(&machines).unwrap()
            }
            _ => panic!("not {words:?}"),
        }
    }

    async fn stands(&self) -> String {
        let standing = match self.update.standing() {
            Standing::Nothing => "nothing".to_owned(),
            Standing::Works => "works".to_owned(),
            Standing::WaitsForOwner { questions } => {
                let about: Vec<_> = questions.iter().map(|one| one.version.as_str()).collect();
                format!("asks-the-owner {}", about.join(" "))
            }
            Standing::TriesAgain { why, .. } => format!("tries-again {why}"),
            Standing::Over { how, .. } => format!("over {how:?}"),
        };
        let update = self.reads.lock().await.update().await;
        let state = update.map(|one| format!("{:?}", one.state));
        let state = state.unwrap_or_default();
        // One line for the script.
        format!("{state} {standing}").replace('\n', " ")
    }
}
