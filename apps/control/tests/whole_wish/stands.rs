//! In the place of virtax and of `golden-1-live serve`, for a script that is another program: it asks one line at a time and
//! gets one line back. Its first line is the address of the app.

use crate::line;
use crate::stage::{Open, Server, setting};
use serde_json::json;
use std::fs::File;
use std::io::{BufRead, Write, stdin};
use std::sync::Arc;
use tokio::sync::mpsc;
use yours_core::ids::{Hash, MachineId};
use yours_core::ports::guest::Workspace;
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Which};

/// Until the input ends. The answers go into a file of their own, because the test says things on its output too.
pub async fn answers(server: Arc<Server>, open: Arc<Open>) {
    let mut answers = File::create(setting("VX_WISH_ANSWERS")).unwrap();
    let mut says = |line: String| writeln!(answers, "{line}").unwrap();
    says(format!("http://app.localhost:{}/", open.address.port()));
    let (input, mut lines) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in stdin().lock().lines() {
            if input.send(line.unwrap()).is_err() {
                return;
            }
        }
    });
    while let Some(asked) = lines.recv().await {
        let words: Vec<_> = asked.split(' ').collect();
        says(match words[..] {
            ["ledger"] => line::of(&*open.ledger, open.update.as_deref())
                .await
                .unwrap(),
            ["things"] => things(&server).await,
            // The containers with a database.
            ["databases"] => {
                let all = server.virtax.databases.lock().unwrap().clone();
                let names = all.into_values().map(|one| one.name);
                names.collect::<Vec<_>>().join(" ")
            }
            ["files", machine] => files(&server, &MachineId::new(machine).unwrap()).await,
            _ => panic!("not {asked:?}"),
        });
    }
}

/// How many machines, disks, networks and points, in the order of the script.
async fn things(server: &Server) -> String {
    let (fake, all) = (&*server.virtax.fake, Which::AllOurs);
    let machines = Machines::list(fake, &all).await.unwrap().len();
    let disks = Disks::list(fake, &all).await.unwrap().len();
    let networks = Networks::list(fake, &all).await.unwrap().len();
    let points = Points::list(fake, &all).await.unwrap().len();
    format!("{machines} {disks} {networks} {points}")
}

/// Each file of the app in this machine, as `sha256sum` says it, in a list of JSON.
async fn files(server: &Server, machine: &MachineId) -> String {
    let files = Workspace::read_all(&*server.virtax, machine).await.unwrap();
    let lines = files.iter().map(|file| {
        let hash = Hash::of(&file.content);
        format!("{hash}  ./{}", file.path.as_str())
    });
    let mut lines: Vec<_> = lines.collect();
    lines.sort();
    json!(lines).to_string()
}
