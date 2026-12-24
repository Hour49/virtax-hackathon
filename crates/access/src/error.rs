//! Why a request got no data, and the little of it that a machine learns.

use yours_core::access::Refusal;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::{DataError, StoreError};

/// For us only: a machine gets `guest`. It carries no text from a store, which could hold data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Refused(Refusal),
    /// It failed, or it does not know a version that it should know.
    #[error("the ledger is unavailable")]
    LedgerUnavailable,
    /// Nothing was saved.
    #[error("the store is unavailable")]
    StoreUnavailable,
    /// The store gave no answer to a save. Never say that it failed, and never repeat it unasked.
    #[error("we don't know whether it was saved")]
    SaveUncertain,
    #[error("saving is paused")]
    GateClosed,
    #[error("a repeated save has other content")]
    OtherContent,
    /// Its page has as many running as it may have. Nothing was read or saved.
    #[error("the page has too many data requests running")]
    TooManyRequests,
    /// Its page was not sent with this form (`contracts/pass`). Nothing was saved.
    #[error("the save names another form than its page")]
    OtherForm,
    #[error("the pass could not be signed")]
    NotSigned,
}

impl Error {
    pub(crate) fn from_read(error: DataError) -> Self {
        match error {
            DataError::Refused(refusal) => Self::Refused(refusal),
            DataError::GateClosed => Self::GateClosed,
            DataError::OtherContent => Self::OtherContent,
            // A read changes nothing, so nothing about it is uncertain.
            DataError::Store(_) => Self::StoreUnavailable,
        }
    }

    pub(crate) fn from_save(error: DataError) -> Self {
        match error {
            DataError::Store(StoreError::Unknown { .. }) => Self::SaveUncertain,
            DataError::Store(StoreError::Failed { .. } | StoreError::Damaged { .. })
            | DataError::Refused(_)
            | DataError::GateClosed
            | DataError::OtherContent => Self::from_read(error),
        }
    }
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<LedgerError> for Error {
    fn from(_: LedgerError) -> Self {
        Self::LedgerUnavailable
    }
}

/// The complete answer that a machine gets instead of data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRefusal {
    pub status: u16,
    pub content_type: String,
    pub cache_control: String,
    pub body: String,
}

impl Error {
    /// The same for every error, so that a hostile version learns nothing from it.
    pub fn guest(&self) -> GuestRefusal {
        GuestRefusal {
            status: 403,
            content_type: "application/json".to_owned(),
            cache_control: "no-store".to_owned(),
            body: r#"{"error":"refused"}"#.to_owned(),
        }
    }
}
