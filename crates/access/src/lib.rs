//! Passes, permissions and data operations: who may read or change what.
//!
//! Test-first interface only. Every operation refuses with `Error::NotBuilt`.

use serde_json::Value;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{Read, Write};
use yours_core::formats::pass::Pass;
use yours_core::ids::{MachineId, RequestId, SaveStep};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, Saved};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::World;

/// Internal diagnostics. Only `guest` may turn an error into a caller-facing reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("access is not built yet")]
    NotBuilt,
    #[error("{0}")]
    Refused(Refusal),
    #[error("the ledger is unavailable")]
    LedgerUnavailable,
    #[error("the store is unavailable")]
    StoreUnavailable,
    #[error("saving is paused")]
    GateClosed,
    #[error("a repeated save has other content")]
    OtherContent,
}

/// The complete refusal exposed to a guest, with no internal diagnostic fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRefusal {
    pub status: u16,
    pub content_type: String,
    pub cache_control: String,
    pub body: String,
}

impl Error {
    pub fn guest(&self) -> Result<GuestRefusal, Error> {
        Err(Error::NotBuilt)
    }
}

/// A trusted router record, never accepted from a guest. World comes from the lease.
#[derive(Clone)]
pub struct ActivePage {
    pub pass: Pass,
    pub world: World,
    pub may_write: bool,
}

/// Every terminal outcome closes the page's authorization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEnd {
    Finished,
    Failed,
    Cancelled,
}

/// Typed data operations; HTTP parsing belongs to the control application.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    Read(Read),
    Save { step: SaveStep, write: Write },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Read(Value),
    Saved(Saved),
}

/// Access boundary. The constructor's initial pages are trusted router records.
#[derive(Debug)]
pub struct Access;

impl Access {
    pub fn new(
        _key: Secret<[u8; 32]>,
        _clock: Arc<dyn Clock>,
        _ledger: Arc<dyn Ledger>,
        _live: Arc<dyn LiveStore>,
        _pages: Vec<ActivePage>,
    ) -> Self {
        Self
    }

    /// Registers and signs a newly forwarded page. Duplicate request IDs are refused.
    pub fn open(&self, _page: ActivePage) -> Result<Secret<String>, Error> {
        Err(Error::NotBuilt)
    }

    /// Called only by the router after its page finishes, fails or is cancelled.
    pub fn end(&self, _request: &RequestId, _how: PageEnd) -> Result<(), Error> {
        Err(Error::NotBuilt)
    }

    /// Machine identity is supplied by the authenticated doorman, never a guest header.
    pub fn execute<'a>(
        &'a self,
        _machine: &'a MachineId,
        _pass: Option<&'a Secret<String>>,
        _operation: &'a Operation,
    ) -> Answer<'a, Output, Error> {
        Box::pin(async { Err(Error::NotBuilt) })
    }
}

/// Signs the exact v1 wire representation using the process's in-memory key.
pub fn sign(_key: &Secret<[u8; 32]>, _pass: &Pass) -> Result<Secret<String>, Error> {
    Err(Error::NotBuilt)
}

/// Checks wire format, signature, claims and time; request liveness is checked by `Access`.
pub fn verify(
    _key: &Secret<[u8; 32]>,
    _wire: &Secret<String>,
    _clock: &dyn Clock,
) -> Result<Pass, Error> {
    Err(Error::NotBuilt)
}
