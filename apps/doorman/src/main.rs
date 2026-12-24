//! The virtax host service. Its only job is to say which VM is calling.

mod log;
mod settings;

use std::process::ExitCode;
use std::sync::Arc;

use doorman::{ServeError, WorkerIdentity, serve};
use settings::Settings;
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // Only the first can be set, and this is the first.
    let _ = tracing::subscriber::set_global_default(log::Lines(log::to_stderr));
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The texts are ours. None holds a value of a setting or of a request.
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let Settings {
        listen,
        worker,
        config,
    } = Settings::read(std::env::args(), &|name| std::env::var(name).ok())?;
    // The door's own limit ends first, so that the log can tell "too slow" from "failed".
    let identity = WorkerIdentity::new(worker, config.limits.identity_timeout * 2);
    let listener = TcpListener::bind(listen)
        .await
        .map_err(ServeError::Listener)?;
    tracing::info!(%listen, "ready");
    Ok(serve(listener, Arc::new(identity), config).await?)
}
