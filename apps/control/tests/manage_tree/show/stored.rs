//! The room of a run that is over, from what `golden-2-live.sh` keeps of it.
//!
//! - LEDGER is the ledger of `control`, as it is. It is only read.
//! - PEOPLE has a line `version|count` for each version that somebody uses, as `psql -At` writes it.
//! - RELEASE is the one that was live. It stands in the live database only, so somebody has to say it.
//!
//! Files of two different runs would give a picture that is wrong and looks right. So a version or a release
//! that the ledger doesn't know is an error, and so is a PEOPLE without a line.

use crate::room::{MapRoom, Says};
use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::Path;
use yours_adapter_sqlite::SqliteLedger;
use yours_core::ports::ledger::Ledger;
use yours_core::serves::AppVersion;

fn why<E: Display>(what: impl Display) -> impl FnOnce(E) -> String {
    move |error| format!("{what}: {error}")
}

pub async fn room(ledger: &Path, path: &Path, live: &str) -> Result<MapRoom, String> {
    // `open` makes a new one if there is none.
    if !ledger.is_file() {
        return Err(format!("{}: there is no such ledger", ledger.display()));
    }
    let stored = SqliteLedger::open(ledger);
    let stored = stored.await.map_err(why(ledger.display()))?;
    let versions = stored.versions().await.map_err(why("the ledger"))?;
    let machines = stored.machines().await.map_err(why("the ledger"))?;
    let updates = stored.updates().await.map_err(why("the ledger"))?;
    let bases = stored.bases().await.map_err(why("the ledger"))?;

    let mut releases: BTreeSet<_> = bases.iter().map(|base| &base.release).collect();
    releases.extend(updates.iter().flat_map(|one| [&one.from, &one.to]));
    if !releases.iter().any(|one| one.as_str() == live) {
        return Err(format!("{live}: the ledger knows only {releases:?}"));
    }
    let text = std::fs::read_to_string(path).map_err(why(path.display()))?;
    let people = text.lines().map(uses).collect::<Result<Vec<_>, _>>()?;
    // A school has people, so the query has failed.
    if people.is_empty() {
        return Err(format!("nobody uses anything: {} is empty", path.display()));
    }
    for (version, _) in &people {
        let is_known = match version {
            AppVersion::Main => true,
            AppVersion::Wish(id) => versions.iter().any(|one| one.id == *id),
        };
        if !is_known {
            return Err(format!(
                "{version}: somebody uses it, and it is not in the ledger"
            ));
        }
    }

    let room = MapRoom::new().await;
    for one in &versions {
        room.adds(one).await;
    }
    for one in &machines {
        room.adds_machine(one).await;
    }
    for one in &updates {
        let saved = room.ledger.save_update(one).await;
        saved.map_err(why("the ledger in memory"))?;
    }
    room.is_live(live.to_owned().leak());
    *room.script.people.lock().unwrap() = Says::This(people);
    // How the versions of an update that is not over stand is only in the program that runs it.
    *room.script.results.lock().unwrap() = Says::Fails;
    Ok(room)
}

fn uses(line: &str) -> Result<(AppVersion, usize), String> {
    let parts = line.split_once('|');
    let parts = parts.and_then(|(version, count)| {
        let version = AppVersion::try_from(version.to_owned()).ok()?;
        Some((version, count.parse().ok()?))
    });
    parts.ok_or_else(|| format!("{line:?} is not `version|count`"))
}
