//! Others use a change that one person has kept, each in a machine of their own: the pages (spec 13).
//!
//! What the widget puts into its places `others` and `share` is made in `slots`.

pub mod code;
mod pages;
pub mod slots;

pub use pages::SharedPages;
pub(crate) use pages::{OWN_IS_OPEN, refusal};
use std::fmt;
use yours_core::ids::{BuildHash, Epoch, FamilyId, VersionId};

/// What is open to this person, and how their own change stands. All on `manage`.
pub const OTHERS: &str = "/others";
/// `POST` with the field `VERSION`: begins a trial.
pub const TRY: &str = "/others/try";
/// `GET` with `VERSION` in the query: "They will see your name and this sentence." `POST`: the author's yes.
pub const SHARE: &str = "/others/share";
/// `POST`: the author stops it.
pub const STOP: &str = "/others/stop";
/// The owner's page. For anybody else it is not there.
pub const SHARING: &str = "/sharing";
/// `POST` with `BUILD` and `FAMILY`: the owner's yes.
pub const OPEN: &str = "/sharing/open";
/// `POST` with `FAMILY`: the owner's no.
pub const TAKE_BACK: &str = "/sharing/take-back";

/// The field with the ID of the version, as on the pages for wishes.
pub const VERSION: &str = crate::manage::wishes::words::VERSION;
/// The field with the epoch of the trial that `/trial/yes` and `/trial/no` answer. Only for somebody else's change.
pub const EPOCH: &str = "epoch";
pub const BUILD: &str = "build";
pub const FAMILY: &str = "family";

/// What a button does, and to what: the text for `Frame::deed_field` and `Frame::is_deed`. A button on an old page can't act
/// on something newer.
#[derive(Debug, Clone, Copy)]
pub enum Deed<'a> {
    Try(&'a VersionId),
    Yes(&'a VersionId, Epoch),
    No(&'a VersionId, Epoch),
    Share(&'a VersionId),
    Stop(&'a VersionId),
    Open(&'a FamilyId, &'a BuildHash),
    TakeBack(&'a FamilyId),
}

impl fmt::Display for Deed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Try(version) => write!(f, "try {version}"),
            Self::Yes(version, epoch) => write!(f, "yes {version} in {}", u64::from(*epoch)),
            Self::No(version, epoch) => write!(f, "no {version} in {}", u64::from(*epoch)),
            Self::Share(version) => write!(f, "share {version}"),
            Self::Stop(version) => write!(f, "stop {version}"),
            Self::Open(family, build) => write!(f, "open {family} {}", build.0),
            Self::TakeBack(family) => write!(f, "take back {family}"),
        }
    }
}
