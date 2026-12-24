//! The class app's data operations, contract version 1 (`contracts/class-app-v1`).

use crate::ids::{ClassId, ExtraKey, FamilyId, PersonId, RowId};
use crate::text::{Invalid, Text};
use crate::time::TextTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The largest small record, in bytes of JSON.
pub const MAX_EXTRA: usize = 4096;
/// How many lists and objects a small record may hold inside each other.
pub const MAX_EXTRA_DEPTH: usize = 16;

// Lists and senders, in both contracts (spec 02, "Long lists"). Text is what a person typed, in bytes of UTF-8:
// the text of a message, or the title and the instructions of an assignment.

/// The most items in one list.
pub const MOST_ITEMS: usize = 1000;
/// The most text in one list of messages or assignments.
pub const MOST_LIST_TEXT: usize = 400 * 1024;
/// The most messages of one person in `SENDER_SECONDS`, and the most assignments.
pub const MOST_SENT: usize = 50;
/// The most text in them. The longest assignment has 66 KiB, and has to fit.
pub const MOST_SENT_TEXT: usize = 72 * 1024;
/// What is exactly this old does not count any more.
pub const SENDER_SECONDS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    Me,
    Assignments {
        class: Option<ClassId>,
    },
    Submissions {
        assignment: Option<RowId>,
        pupil: Option<PersonId>,
    },
    Messages {
        about_pupil: Option<PersonId>,
    },
    Extra(ExtraRef),
}

/// Which small record. The person is always the one in the pass, so it is not named here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraRef {
    pub family: FamilyId,
    pub key: ExtraKey,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    CreateAssignment(NewAssignment),
    CreateSubmission(NewSubmission),
    CreateMessage(NewMessage),
    PutExtra(ExtraRef, ExtraValue),
    DeleteExtra(ExtraRef),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAssignment {
    pub class: ClassId,
    pub title: Text<512>,
    pub instructions: Text<16384>,
    pub deadline: TextTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSubmission {
    pub assignment: RowId,
    pub work: Text<16384>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewMessage {
    pub to: PersonId,
    pub about_pupil: PersonId,
    pub text: Text<8192>,
}

/// JSON of at most `MAX_EXTRA` bytes. Its numbers are whole and small enough that every program
/// reads them the same, because repeated saves are compared by their content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub struct ExtraValue(Value);

impl ExtraValue {
    pub fn as_json(&self) -> &Value {
        &self.0
    }
}

impl TryFrom<Value> for ExtraValue {
    type Error = Invalid;
    fn try_from(value: Value) -> Result<Self, Invalid> {
        if !is_plain(&value, MAX_EXTRA_DEPTH) {
            return Err(Invalid {
                what: "record value",
            });
        }
        if value.to_string().len() > MAX_EXTRA {
            return Err(Invalid {
                what: "record size",
            });
        }
        Ok(Self(value))
    }
}

impl From<ExtraValue> for Value {
    fn from(value: ExtraValue) -> Self {
        value.0
    }
}

/// Safe numbers only, and at most `levels` lists or objects inside each other.
fn is_plain(value: &Value, levels: usize) -> bool {
    const MOST: u64 = (1 << 53) - 1;
    let inside = |value| levels > 0 && is_plain(value, levels - 1);
    match value {
        Value::Number(number) => {
            number.as_u64().is_some_and(|n| n <= MOST)
                || number.as_i64().is_some_and(|n| n.unsigned_abs() <= MOST)
        }
        Value::Array(items) => levels > 0 && items.iter().all(inside),
        Value::Object(fields) => levels > 0 && fields.values().all(inside),
        Value::Null | Value::Bool(_) | Value::String(_) => true,
    }
}
