//! How long the map takes when the ledger has many rows of machines. Rows of machines that are gone stay.

use crate::room::{MapRoom, OWNER, fork};
use std::path::Path;
use std::time::Instant;
use yours_adapter_sqlite::SqliteLedger;
use yours_core::machine::MachineState;
use yours_core::ports::ledger::Ledger;
use yours_testkit::build::built;

const WISHES: usize = 200;
const TIMES: usize = 20;

/// Of the machines, one for each wish is there and all others are gone. `file` must not exist yet.
pub async fn measure(rows: usize, file: &Path) {
    let ledger = SqliteLedger::open(file).await.unwrap();
    let room = MapRoom::new().await;
    for one in 1..=WISHES {
        room.adds(&built(&format!("w-{one}"))).await;
    }
    for one in 0..rows {
        let state = match one < WISHES {
            true => MachineState::Sleeping,
            false => MachineState::Gone,
        };
        let wish = format!("w-{}", one % WISHES + 1);
        let machine = fork(&format!("m-{one}"), &wish, state);
        room.adds_machine(&machine).await;
        ledger.save_machine(&machine).await.unwrap();
    }
    let mut owner = room.person(OWNER).await;
    let (mut read, mut there, mut page) = (vec![], vec![], vec![]);
    for _ in 0..TIMES {
        let begin = Instant::now();
        assert_eq!(ledger.machines().await.unwrap().len(), rows);
        read.push(begin.elapsed());
        let begin = Instant::now();
        assert_eq!(ledger.machines_there().await.unwrap().len(), WISHES);
        there.push(begin.elapsed());
        let begin = Instant::now();
        assert_eq!(owner.open(crate::browser::MANAGE, "/map").await.status, 200);
        page.push(begin.elapsed());
    }
    for (what, mut times) in [
        ("reading them all from SQLite", read),
        ("reading those that are there", there),
        ("the page, rows in memory", page),
    ] {
        times.sort();
        println!(
            "{rows} rows, {what}: middle {:?}, from {:?} to {:?} ({TIMES} times)",
            times[TIMES / 2],
            times[0],
            times[TIMES - 1]
        );
    }
}
