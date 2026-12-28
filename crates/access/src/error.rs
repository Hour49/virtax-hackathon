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
    /// Somebody else has changed what the person saw. Nothing was saved. The one answer that isn't a refusal.
    #[error("somebody else has changed it")]
    Changed,
    /// Its page has as many running as it may have. Nothing was read or saved.
    #[error("the page has too many data requests running")]
    TooManyRequests,
    /// Its page was not sent with this form (`contracts/pass`). Nothing was saved.
    #[error("the save names another form than its page")]
    OtherForm,
    /// A read had no answer when its time was over, and was given up. It changed nothing.
    #[error("the data took too long")]
    TookTooLong,
    /// This person has saved as often through this version as they may in a day. Nothing was saved.
    #[error("too many saves in one day")]
    TooManySaves,
    #[error("the pass could not be signed")]
    NotSigned,
    /// Its page is watched, and the list of its operations would miss this one. Nothing was read or
    /// saved.
    #[error("the operation could not be written down")]
    NotWrittenDown,
}

impl Error {
    /// Is it certainly not the version's fault? For a watched page, whose person, version, release and
    /// machine fitted together before it was opened. `SaveUncertain` is counted by the page itself.
    pub(crate) fn is_ours(self) -> bool {
        match self {
            Self::LedgerUnavailable
            | Self::StoreUnavailable
            | Self::GateClosed
            | Self::NotSigned
            | Self::NotWrittenDown
            | Self::TookTooLong => true,
            Self::Refused(refusal) => match refusal {
                Refusal::MachineUnknown
                | Refusal::MachineServesNobody
                | Refusal::MachineNotRunning
                | Refusal::PassInvalid
                | Refusal::PassExpired
                | Refusal::PageEnded
                | Refusal::OtherMachine
                | Refusal::OtherVersion
                | Refusal::OtherRelease
                | Refusal::OtherPerson
                | Refusal::OldFork
                | Refusal::OldRelease
                | Refusal::NotCurrent => true,
                Refusal::OperationNotAllowed
                | Refusal::OtherWish
                | Refusal::TrialMayNotSave
                | Refusal::AppRule => false,
            },
            Self::SaveUncertain
            | Self::OtherContent
            | Self::Changed
            | Self::TooManyRequests
            | Self::TooManySaves
            | Self::OtherForm => false,
        }
    }

    pub(crate) fn from_read(error: DataError) -> Self {
        match error {
            DataError::Refused(refusal) => Self::Refused(refusal),
            DataError::GateClosed => Self::GateClosed,
            DataError::OtherContent => Self::OtherContent,
            DataError::Changed => Self::Changed,
            // A read changes nothing, so nothing about it is uncertain.
            DataError::Store(_) => Self::StoreUnavailable,
        }
    }

    pub(crate) fn from_save(error: DataError) -> Self {
        match error {
            DataError::Store(StoreError::Unknown { .. }) => Self::SaveUncertain,
            DataError::Store(
                StoreError::Failed { .. } | StoreError::Refused { .. } | StoreError::Damaged { .. },
            )
            | DataError::Refused(_)
            | DataError::GateClosed
            | DataError::OtherContent
            | DataError::Changed => Self::from_read(error),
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
    /// The same for every error, so that a hostile version learns nothing from it. `Changed` is another one: it comes
    /// only to somebody who has the right to change this row (spec 10).
    pub fn guest(&self) -> GuestRefusal {
        let (status, body) = match self {
            Self::Changed => (409, r#"{"error":"changed"}"#),
            Self::Refused(_)
            | Self::LedgerUnavailable
            | Self::StoreUnavailable
            | Self::SaveUncertain
            | Self::GateClosed
            | Self::OtherContent
            | Self::TooManyRequests
            | Self::OtherForm
            | Self::TookTooLong
            | Self::TooManySaves
            | Self::NotSigned
            | Self::NotWrittenDown => (403, r#"{"error":"refused"}"#),
        };
        GuestRefusal {
            status,
            content_type: "application/json".to_owned(),
            cache_control: "no-store".to_owned(),
            body: body.to_owned(),
        }
    }
}
