//! In the place of virtax for `serve`: containers and a fake (`whole_wish/stage.rs`). `control` itself, its two addresses
//! and the way from an app's question to them are those of the live run. What `vx` says there, a script asks here.

use crate::stage::Server;
use serde_json::json;
use yours_core::ids::{Hash, MachineId};
use yours_core::ports::guest::Workspace;
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Which};

/// Until the input ends. The script reads our answers from the output, so nothing else may be said there.
pub async fn serve() {
    let server = Server::new().await;
    // In the live run, the program `first-database` does it.
    server.makes_the_database().await.unwrap();
    let cut_off = crate::serve(&server.settings, Some(&server)).await;
    assert!(cut_off.work.is_empty(), "{:?}", cut_off.work);
    server.virtax.docker.stood_still();
}

/// The answer to one line that isn't `ledger`.
pub async fn says(server: &Server, port: u16, asked: &str) -> String {
    let words: Vec<_> = asked.split(' ').collect();
    match words[..] {
        // The settings leave the choice to the system, because two rehearsals can run at once.
        ["public"] => format!("http://app.{}:{port}/", server.settings.host),
        ["things"] => things(server).await,
        // The containers with a database.
        ["databases"] => {
            let all = server.virtax.databases.lock().unwrap().clone();
            let names = all.into_values().map(|one| one.name);
            names.collect::<Vec<_>>().join(" ")
        }
        ["files", machine] => files(server, &MachineId::new(machine).unwrap()).await,
        ["file", machine, path] => file(server, &MachineId::new(machine).unwrap(), path).await,
        _ => panic!("not {asked:?}"),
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

/// What stands in this file of the app, as a string of JSON.
async fn file(server: &Server, machine: &MachineId, path: &str) -> String {
    let files = Workspace::read_all(&*server.virtax, machine).await.unwrap();
    let file = files.iter().find(|file| file.path.as_str() == path);
    json!(std::str::from_utf8(&file.unwrap().content).unwrap()).to_string()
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
