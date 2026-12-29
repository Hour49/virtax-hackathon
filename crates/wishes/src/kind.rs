//! What went wrong on our own side, in a few words of ours. The log gets them, and never the text of an error: that
//! can hold what the AI wrote, words of a page, a row or an address. Each `why` is left out here for that reason. Only the
//! text about a release gets there, see `Job::known`.

use yours_core::operation::{RunError, StepError};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::guest::DialError;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::{ChangeError, StoreError};
use yours_core::ports::model::ModelError;
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::{ReleaseError, YesNotWritten};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::text::Invalid;

/// Where it went wrong, and how.
pub type Kind = &'static str;

pub(crate) trait HasKind {
    fn kind(&self) -> Kind;
}

/// Written in our code, so it can't repeat anybody's words.
impl HasKind for &'static str {
    fn kind(&self) -> Kind {
        self
    }
}

impl HasKind for ModelError {
    fn kind(&self) -> Kind {
        match self {
            Self::CapReached => "AI: the spend cap is reached",
            Self::CutOff => "AI: the answer was cut off",
            Self::NoText => "AI: no text",
            Self::Busy => "AI: busy",
            Self::TimedOut => "AI: no answer in time",
            Self::Lost { .. } => "AI: the answer got lost",
            Self::Unavailable { .. } => "AI: can't be asked now",
            Self::Refused { .. } => "AI: refused the question",
        }
    }
}

impl HasKind for FleetError {
    fn kind(&self) -> Kind {
        match self {
            Self::Full => "fleet: no room",
            Self::StillStarting => "fleet: still starting",
            Self::CannotStart { .. } => "fleet: a version can't start",
            Self::NotBuilt => "fleet: no clean point",
            Self::OtherBase => "fleet: the release has another base",
            Self::Platform(error) => error.kind(),
            Self::Ledger(error) => error.kind(),
        }
    }
}

impl HasKind for PlatformError {
    fn kind(&self) -> Kind {
        match self {
            Self::Refused { .. } => "virtax: refused",
            Self::NotNow { .. } => "virtax: not now",
            Self::Full { .. } => "virtax: no room",
            Self::Gone => "virtax: it does not exist",
            Self::Unknown { .. } => "virtax: no answer",
        }
    }
}

impl HasKind for LedgerError {
    fn kind(&self) -> Kind {
        match self {
            Self::Missing => "ledger: no such row",
            Self::AlreadyThere => "ledger: the row is already there",
            Self::Changed => "ledger: the row has changed",
            Self::Damaged { .. } => "ledger: a row can't be read",
            Self::Failed { .. } => "ledger: failed",
        }
    }
}

impl HasKind for StoreError {
    fn kind(&self) -> Kind {
        match self {
            Self::Failed { .. } => "database: failed",
            Self::Unknown { .. } => "database: no answer",
            Self::Damaged { .. } => "database: a row can't be read",
            Self::Refused { .. } => "database: refused a change of the release",
        }
    }
}

impl HasKind for ChangeError {
    fn kind(&self) -> Kind {
        match self {
            Self::NoSuchPerson => "database: no such person",
            Self::GateClosed => "database: the gate is closed",
            Self::NotAllowed(_) => "database: this change of a person is not allowed",
            Self::TooManyRecords => "database: too many small records",
            Self::Store(error) => error.kind(),
        }
    }
}

impl HasKind for DialError {
    fn kind(&self) -> Kind {
        match self {
            Self::NotReached { .. } => "app: not reached",
            Self::NoAnswer { .. } => "app: no whole answer",
            Self::TooLarge => "app: the answer is too large",
        }
    }
}

impl HasKind for VisitError {
    fn kind(&self) -> Kind {
        match self {
            Self::NotATest => "test world: its machine is gone",
            Self::Dial(error) => error.kind(),
            Self::NotShown { .. } => "app: an answer that nobody would see",
            Self::Store(error) => error.kind(),
        }
    }
}

impl HasKind for CheckError {
    fn kind(&self) -> Kind {
        match self {
            Self::BadCheck { .. } => "check: can't be used",
            Self::NotTyped { .. } => "check: can't be used on this page",
            Self::NotBegun(error) => error.kind(),
            Self::Visit(error) => error.kind(),
        }
    }
}

impl HasKind for ReleaseError {
    fn kind(&self) -> Kind {
        match self {
            Self::Missing => "release: there is none",
            Self::Damaged { .. } => "release: can't be used",
            Self::Failed { .. } => "release: can't be read now",
        }
    }
}

impl HasKind for RunError {
    fn kind(&self) -> Kind {
        match self {
            Self::Stopped => "steps: stopped by a hook",
            Self::AlreadyRunning => "steps: running already",
            Self::NotFound => "steps: no such operation",
            Self::SameName => "steps: two have the same name",
            Self::OtherPlan => "steps: not the ones in the ledger",
            Self::Ledger(error) => error.kind(),
        }
    }
}

impl HasKind for StepError {
    fn kind(&self) -> Kind {
        match self {
            Self::Platform(error) => error.kind(),
            Self::Failed { .. } => "steps: one failed",
            Self::Unknown { .. } => "steps: one came to no end",
        }
    }
}

/// What a step or an operation says is stored as JSON.
impl HasKind for serde_json::Error {
    fn kind(&self) -> Kind {
        "ledger: what a step says has another form"
    }
}

impl HasKind for YesNotWritten {
    fn kind(&self) -> Kind {
        match self {
            Self::NotRead(error) => error.kind(),
            Self::NotStored { .. } => "an open yes can't be written down",
        }
    }
}

impl HasKind for Invalid {
    fn kind(&self) -> Kind {
        "an ID that can't be one"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever stands in a `why` stays out, however deep the error lies.
    #[test]
    fn a_kind_says_where_it_went_wrong_and_nothing_of_the_text() {
        let why = || "planted: 10.0.0.7 and <b>a page</b>".to_owned();
        let virtax = |error| FleetError::Platform(error);
        let cases: Vec<(Box<dyn HasKind>, Kind)> = vec![
            (
                Box::new(ModelError::Unavailable { why: why() }),
                "AI: can't be asked now",
            ),
            (
                Box::new(ModelError::Refused { why: why() }),
                "AI: refused the question",
            ),
            (
                Box::new(ModelError::Lost { why: why() }),
                "AI: the answer got lost",
            ),
            (Box::new(FleetError::Full), "fleet: no room"),
            (
                Box::new(FleetError::CannotStart { why: why() }),
                "fleet: a version can't start",
            ),
            (
                Box::new(virtax(PlatformError::Unknown { why: why() })),
                "virtax: no answer",
            ),
            (
                Box::new(virtax(PlatformError::Refused { why: why() })),
                "virtax: refused",
            ),
            (
                Box::new(FleetError::Ledger(LedgerError::Failed { why: why() })),
                "ledger: failed",
            ),
            (
                Box::new(RunError::Ledger(LedgerError::Damaged { why: why() })),
                "ledger: a row can't be read",
            ),
            (
                Box::new(ChangeError::Store(StoreError::Unknown { why: why() })),
                "database: no answer",
            ),
            (
                Box::new(VisitError::Dial(DialError::NotReached { why: why() })),
                "app: not reached",
            ),
            (
                Box::new(VisitError::NotShown { why: why() }),
                "app: an answer that nobody would see",
            ),
        ];
        for (error, kind) in cases {
            assert_eq!(error.kind(), kind);
            assert!(!error.kind().contains("planted"));
        }
    }

    /// The same for what the owner's checks bring.
    #[test]
    fn a_kind_says_nothing_of_a_check_or_a_release() {
        let why = || "planted: \"22 Jan\" on a page".to_owned();
        let cases: Vec<(Box<dyn HasKind>, Kind)> = vec![
            (
                Box::new(CheckError::BadCheck { why: why() }),
                "check: can't be used",
            ),
            (
                Box::new(CheckError::NotTyped { why: why() }),
                "check: can't be used on this page",
            ),
            (
                Box::new(CheckError::NotBegun(StoreError::Failed { why: why() })),
                "database: failed",
            ),
            (
                Box::new(ReleaseError::Damaged { why: why() }),
                "release: can't be used",
            ),
            (
                Box::new(ReleaseError::Failed { why: why() }),
                "release: can't be read now",
            ),
        ];
        for (error, kind) in cases {
            assert_eq!(error.kind(), kind);
        }
    }
}
