//! `first-database <profile.json>` makes the machine of the live database: once, before the first start
//! of `control`. It reads the same profile and the same secrets. If the ledger has a live database
//! already, it refuses. If it was cut off, call it again.

use control::shell::settings::{Outside, Settings, SettingsError};
use control::wiring::{WiringError, live};
use std::ffi::OsString;
use std::fs::File;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use yours_core::ids::MachineId;

#[derive(Debug, thiserror::Error)]
enum FirstError {
    #[error("usage: first-database <profile.json>")]
    Arguments,
    #[error("cannot read profile file")]
    ProfileFile,
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("only the live profile has a live database")]
    NotLive,
    #[error("another first-database is running, or its file next to the ledger cannot be made")]
    Busy,
    #[error(transparent)]
    Wiring(#[from] WiringError),
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(machine) => {
            println!("the live database is in the machine {machine}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<MachineId, FirstError> {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(profile), None) = (arguments.next(), arguments.next()) else {
        return Err(FirstError::Arguments);
    };
    let text = std::fs::read_to_string(profile).map_err(|_| FirstError::ProfileFile)?;
    let settings = Settings::read(&text, &|name| std::env::var_os(name))?;
    let Outside::Real(real) = settings.outside else {
        return Err(FirstError::NotLive);
    };
    // A second one at the same moment would clear up what this one is making.
    let _alone = alone(&real.ledger_file)?;
    let virtax = Arc::new(live::virtax(&live::marked(&real).await?).await?);
    Ok(live::first_database(&real, settings.school, virtax.clone(), virtax).await?)
}

/// Locked until the program ends, however it ends. The ledger itself can't be locked: SQLite would
/// lose its own locks when we close the file.
fn alone(ledger: &Path) -> Result<File, FirstError> {
    let mut name = OsString::from(ledger);
    name.push(".first-database");
    let file = File::create(name).map_err(|_| FirstError::Busy)?;
    file.try_lock().map_err(|_| FirstError::Busy)?;
    Ok(file)
}
