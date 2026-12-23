//! Every ID is its own type, so a `PersonId` cannot be used as a `MachineId`:
//!
//! ```compile_fail,E0308
//! # use yours_core::ids::{MachineId, PersonId};
//! let machine: MachineId = PersonId::new("ana").unwrap();
//! ```

use crate::ports::system::Ids;
use crate::text::{Invalid, checked_text};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The largest whole number that every JSON reader keeps exactly.
const MAX_NUMBER: u64 = (1 << 53) - 1;

fn lower_or_digit(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn is_id(text: &str) -> bool {
    text.len() <= 64
        && text.starts_with(lower_or_digit)
        && text
            .chars()
            .all(|c| lower_or_digit(c) || c == '-' || c == '_')
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

checked_text! {
    /// A person who uses the app.
    PersonId, "person ID", is_id;
    /// One version made from a wish. The main app is not one: see `AppVersion`.
    VersionId, "version ID", |text| is_id(text) && text != crate::serves::MAIN;
    /// A class in the class app.
    ClassId, "class ID", is_id;
    /// A release of the main app.
    ReleaseId, "release ID", is_id;
    /// One update from a release to the next.
    UpdateId, "update ID", is_id;
    /// One wish with all its rebuilds. Small records belong to a family, not to a version.
    FamilyId, "wish family ID", is_id;
    /// A test world: machines that never see the live database.
    TestWorldId, "test world ID", is_id;
    /// One planned piece of work. It is a label on everything that the work creates.
    OperationId, "operation ID", is_id;
    /// One page request, from the router to the end of its answer.
    RequestId, "request ID", is_id;
    /// One piece of waiting background work.
    JobId, "job ID", is_id;
    /// A virtual machine, as virtax names it.
    MachineId, "machine ID", is_id;
    /// A saved state of a machine, as virtax names it.
    PointId, "point ID", is_id;
    /// A disk, as virtax names it.
    DiskId, "disk ID", is_id;
    /// A network, as virtax names it.
    NetworkId, "network ID", is_id;
    /// The key of one small record of a wish.
    ExtraKey, "record key", |text| {
        text.len() <= 128
            && text.starts_with(|c: char| c.is_ascii_alphanumeric())
            && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    /// A SHA-256 hash in hex.
    Hash, "hash", |text| is_hex(text, 64);
    /// The random ID that the router puts into a form. Sending the form again keeps it.
    FormId, "form ID", |text| is_hex(text, 32);
}

impl Hash {
    /// The SHA-256 of these bytes. Every crate hashes files with this, so that hashes compare.
    pub fn of(bytes: &[u8]) -> Self {
        Self(hex(&Sha256::digest(bytes)))
    }
}

macro_rules! random_id {
    ($($name:ident)*) => {$(
        impl $name {
            /// A new random ID.
            pub fn random(ids: &dyn Ids) -> Self {
                Self(hex(&ids.random()))
            }
        }
    )*};
}
random_id! { VersionId UpdateId FamilyId TestWorldId OperationId RequestId JobId FormId }

/// Which user action a save belongs to: a hash over the form ID, the address and the content.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActionId(pub Hash);

/// One exact build: its parent, files, check, and how the VM runs it. An approval counts for one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BuildHash(pub Hash);

/// A number that says how recent a person's right to a version is. It only goes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct Epoch(u64);

impl Epoch {
    pub const FIRST: Self = Self(1);

    pub fn new(number: u64) -> Result<Self, Invalid> {
        if (1..=MAX_NUMBER).contains(&number) {
            Ok(Self(number))
        } else {
            Err(Invalid { what: "epoch" })
        }
    }

    pub fn next(self) -> Result<Self, Invalid> {
        Self::new(self.0.saturating_add(1))
    }
}

impl TryFrom<u64> for Epoch {
    type Error = Invalid;
    fn try_from(number: u64) -> Result<Self, Invalid> {
        Self::new(number)
    }
}

impl From<Epoch> for u64 {
    fn from(epoch: Epoch) -> Self {
        epoch.0
    }
}

/// The number of a row in the app's data, such as an assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct RowId(u64);

impl TryFrom<u64> for RowId {
    type Error = Invalid;
    fn try_from(number: u64) -> Result<Self, Invalid> {
        if (1..=MAX_NUMBER).contains(&number) {
            Ok(Self(number))
        } else {
            Err(Invalid { what: "row number" })
        }
    }
}

impl From<RowId> for u64 {
    fn from(id: RowId) -> Self {
        id.0
    }
}

/// Which save of one page request this is: 1, 2, 3, up to 1,000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct SaveStep(u16);

impl TryFrom<u16> for SaveStep {
    type Error = Invalid;
    fn try_from(number: u16) -> Result<Self, Invalid> {
        if (1..=1000).contains(&number) {
            Ok(Self(number))
        } else {
            Err(Invalid { what: "save step" })
        }
    }
}

impl From<SaveStep> for u16 {
    fn from(step: SaveStep) -> Self {
        step.0
    }
}
