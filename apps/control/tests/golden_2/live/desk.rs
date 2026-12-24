//! `control` with its own wiring, and nothing in the place of any part of it. The script says what the owner
//! does, one line at a time, and gets one line as the answer. It goes when `control` has the owner's page
//! about updates: then the script presses the buttons there.

use crate::savers::now;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::Settings;
use control::shell::site::Public;
use control::updates::{OwnersUpdate, Standing};
use control::wiring::{Parts, connect};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader, stdin};
use tokio::net::TcpListener;
use tokio::time::sleep;
use yours_adapter_sqlite::SqliteLedger;
use yours_core::Answer;
use yours_core::ids::ReleaseId;
use yours_core::machine::MachineState;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_testkit::build::person;
use yours_updates::run::OwnerSays;

struct Desk {
    update: Arc<OwnersUpdate>,
    /// The file of `control`, opened once more, to read what it writes there.
    ledger: SqliteLedger,
}

pub async fn serve(settings: &Settings, ledger: &Path, steps: PathBuf) {
    let public = TcpListener::bind(settings.public_address).await.unwrap();
    let data = TcpListener::bind(settings.data_address).await.unwrap();
    let port = settings.public_address.port();
    let Parts {
        access,
        sites,
        work,
        owners_update,
        doorman_key,
        ..
    } = connect(settings, port).await.unwrap();
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(DataEndpoint::new(doorman_key, access)),
        },
        work,
        settings.limits,
    );
    let desk = Desk {
        update: owners_update.unwrap(),
        ledger: SqliteLedger::open(ledger).await.unwrap(),
    };
    tokio::spawn(write_down(SqliteLedger::open(ledger).await.unwrap(), steps));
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
async fn write_down(ledger: SqliteLedger, steps: PathBuf) {
    let file = OpenOptions::new().create(true).append(true).open(steps);
    let (mut file, start) = (file.unwrap(), Instant::now());
    let mut rows = BTreeMap::new();
    loop {
        // Now and then `control` holds the file for longer. The next look sees the same row.
        let updates = ledger.updates().await.unwrap_or_default();
        for (version, row) in updates.iter().flat_map(|one| &one.versions) {
            let row = serde_json::to_string(row).unwrap();
            if rows.get(version) != Some(&row) {
                let at = start.elapsed().as_millis();
                writeln!(file, "{at} {version} {row}").unwrap();
                rows.insert(version.clone(), row);
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
}

/// `control` writes into this file all the time, and SQLite lets nobody read during a write. `control` itself never
/// has this trouble, because it opens the file once. So whoever looks on waits, and says how long.
async fn patiently<'a, T>(read: impl Fn() -> Answer<'a, T, LedgerError>) -> T {
    let start = Instant::now();
    loop {
        match read().await {
            Ok(found) => {
                if start.elapsed() > Duration::from_secs(1) {
                    // With the time, to put it beside a page that somebody waited for.
                    eprintln!(
                        "{} a look into the ledger waited {:?}",
                        now(),
                        start.elapsed()
                    );
                }
                return found;
            }
            Err(error) if start.elapsed() > Duration::from_secs(60) => panic!("{error:?}"),
            Err(_) => sleep(Duration::from_millis(100)).await,
        }
    }
}

impl Desk {
    async fn does(&self, words: &[&str]) -> String {
        match *words {
            ["begin", release] => {
                let release = ReleaseId::new(release).unwrap();
                format!("{:?}", self.update.begin(&release).await)
            }
            ["stands"] => self.stands().await,
            // The same answer to every question that is open.
            ["says", answer] => {
                let Standing::WaitsForOwner { questions } = self.update.standing() else {
                    return "nobody asks".to_owned();
                };
                for question in questions {
                    let says = OwnerSays {
                        version: question.version,
                        build: question.build,
                        by: person("teacher-1"),
                        is_fine: answer == "yes",
                    };
                    if let Err(error) = self.update.owner_says(&says).await {
                        return format!("{error:?}");
                    }
                }
                "said".to_owned()
            }
            // Everything that the ledger knows about the last update, as JSON.
            ["found"] => {
                let updates = patiently(|| self.ledger.updates()).await;
                serde_json::to_string(&updates.last()).unwrap()
            }
            // Every machine that is not gone, as JSON.
            ["machines"] => {
                let mut machines = patiently(|| self.ledger.machines()).await;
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
        let updates = patiently(|| self.ledger.updates()).await;
        let state = updates.last().map(|one| format!("{:?}", one.state));
        let state = state.unwrap_or_default();
        // One line for the script.
        format!("{state} {standing}").replace('\n', " ")
    }
}
