//! The settings, read once at start. A profile is a JSON file. Secrets come only from the
//! environment.

use super::NOT_BUILT;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;
use yours_core::secret::Secret;

/// The two secrets of the `live` profile.
pub const DOORMAN_KEY: &str = "CONTROL_DOORMAN_KEY";
/// With the password in it.
pub const DATABASE_URL: &str = "CONTROL_DATABASE_URL";
/// The shortest key that the doorman may have, in characters.
pub const SHORTEST_KEY: usize = 32;

#[derive(Debug, Clone)]
pub struct Settings {
    /// What comes after `app.`, `try.`, `manage.` and the random labels. Without a port.
    pub host: String,
    pub public_address: SocketAddr,
    /// Where the doorman asks. Always an address of this server only.
    pub data_address: SocketAddr,
    pub limits: Limits,
    pub outside: Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How long a request may take to arrive.
    pub request_time: Duration,
    /// How long a clean stop may take, all of it together.
    pub stop_time: Duration,
    pub restarts: Restarts,
}

/// How often one piece of background work is started again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restarts {
    pub most: u32,
    pub within: Duration,
}

/// The real side of the ports or the fakes, never a mix. Nothing here has a default, so `live`
/// without a secret is an error and not a start with fakes.
#[derive(Debug, Clone)]
pub enum Outside {
    /// The `offline` profile. It names no address to connect to.
    Fakes,
    /// The `live` profile.
    Real(Real),
}

#[derive(Debug, Clone)]
pub struct Real {
    pub ledger_file: PathBuf,
    pub doorman_key: Secret<String>,
    pub database_url: Secret<String>,
}

/// It names the field and never shows its value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("the settings are not a JSON object")]
    NotAnObject,
    /// For a secret, `field` is the name of the environment variable.
    #[error("setting {field}: {problem}")]
    Field { field: String, problem: Problem },
    #[error("{NOT_BUILT}")]
    NotBuilt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("missing")]
    Missing,
    #[error("not a value that fits")]
    Wrong,
    #[error("this profile has no such setting")]
    Unknown,
}

impl Settings {
    /// `environment` is asked for the two names above, and only by the `live` profile.
    pub fn read(
        _file: &str,
        _environment: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, SettingsError> {
        Err(SettingsError::NotBuilt)
    }
}
