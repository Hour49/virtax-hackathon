//! The class app's data operations, contract version 1 (`contracts/class-app-v1`).

use crate::ids::{ClassId, ExtraKey, FamilyId, PersonId, RowId};
use crate::text::{Invalid, Text};
use crate::time::TextTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The largest small record, in bytes of JSON.
pub const MAX_EXTRA: usize = 4096;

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

/// Any JSON of at most `MAX_EXTRA` bytes.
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
