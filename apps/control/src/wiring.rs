//! Connects the features to the ports they use.

use crate::shell::settings::Settings;
use crate::shell::site::Sites;
use crate::shell::work::Work;
use std::sync::Arc;
use yours_access::Access;
use yours_core::secret::Secret;

/// What the shell starts.
pub struct Parts {
    pub access: Arc<Access>,
    pub sites: Sites,
    pub work: Vec<Arc<dyn Work>>,
    /// From the settings. With the fakes, a random one that nobody knows.
    pub doorman_key: Secret<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WiringError {
    /// A real part does not answer, or does not exist yet. There is no fake in its place.
    #[error("no connection to {part}")]
    NotConnected { part: &'static str },
    #[error("the wiring is not built yet")]
    NotBuilt,
}

/// `Outside::Fakes` gets the fakes of the testkit, and `Outside::Real` the adapters.
pub async fn connect(_settings: &Settings) -> Result<Parts, WiringError> {
    Err(WiringError::NotBuilt)
}
