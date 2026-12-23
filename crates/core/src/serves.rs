//! Which version of the app something is about, and whom a machine serves.

use crate::ids::{Epoch, PersonId, ReleaseId, TestWorldId, VersionId};
use crate::text::Invalid;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The name of the main app where a version ID is expected. No version can have this ID.
pub const MAIN: &str = "main";

/// The main app or a version made from a wish.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum AppVersion {
    Main,
    Wish(VersionId),
}

impl fmt::Display for AppVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Main => f.write_str(MAIN),
            Self::Wish(id) => id.fmt(f),
        }
    }
}

impl TryFrom<String> for AppVersion {
    type Error = Invalid;
    fn try_from(text: String) -> Result<Self, Invalid> {
        if text == MAIN {
            Ok(Self::Main)
        } else {
            VersionId::new(text).map(Self::Wish)
        }
    }
}

impl From<AppVersion> for String {
    fn from(version: AppVersion) -> Self {
        version.to_string()
    }
}

/// Whom a machine with the app serves. It never changes: another person, version, epoch or release
/// of the main app means another machine.
///
/// A private machine without a person does not compile:
/// ```compile_fail,E0063
/// # use yours_core::{ids::{Epoch, VersionId}, serves::Serves};
/// # let version = VersionId::new("steps").unwrap();
/// let nobodys = Serves::Private { version, epoch: Epoch::FIRST };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Serves {
    /// The main app of this release. `ReleaseState::live` says which release is live.
    Everyone { release: ReleaseId },
    /// An approved version, for everyone who joined it.
    Shared { version: VersionId },
    /// One person's own fork. The epoch says for which right to the version it was made.
    Private {
        version: VersionId,
        person: PersonId,
        epoch: Epoch,
    },
}

impl Serves {
    pub fn app_version(&self) -> AppVersion {
        match self {
            Self::Everyone { .. } => AppVersion::Main,
            Self::Shared { version } | Self::Private { version, .. } => {
                AppVersion::Wish(version.clone())
            }
        }
    }
}

/// Which data a machine can reach. A test world has its own database copy.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum World {
    Live,
    Test(TestWorldId),
}
