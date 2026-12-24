//! `load-school` fills an empty database with the tables of release 1 and the invented school of
//! `contracts/seed.json`. `CONTROL_DATABASE_URL` says which. It refuses a database that has anything in
//! it, and changes nothing there. For the live database in a machine there is `first-database`.

use control::shell::settings::{SettingsError, database_url};
use std::process::ExitCode;
use yours_adapter_postgres::v1::school;
use yours_core::ports::live::StoreError;

#[derive(Debug, thiserror::Error)]
enum LoadError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Database(#[from] StoreError),
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => {
            println!("the invented school is in the database");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), LoadError> {
    let url = database_url(&|name| std::env::var_os(name))?;
    Ok(school::fill(&url).await?)
}
