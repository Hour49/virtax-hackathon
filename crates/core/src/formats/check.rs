//! The check document (`contracts/check`), and the failure that goes back to the AI
//! (`contracts/failure`).

use super::{DataId, FormatOne, Label, Route};
use crate::ids::{ExtraKey, FamilyId, PersonId, RowId};
use crate::text::{Few, Invalid, Text};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What the code change must call things. The AI that writes the code gets these, and never the
/// scenes with their expectations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    pub links: Few<Label, 0, 32>,
    pub headings: Few<Label, 0, 32>,
    pub labels: Few<Label, 0, 32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub version: FormatOne,
    pub names: Names,
    pub scenes: Few<Scene<Step>, 1, 10>,
}

/// What one test person does, in order. A check has `Step`s, a journey only `Action`s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(bound(
    serialize = "S: Clone + Serialize",
    deserialize = "S: Deserialize<'de>"
))]
pub struct Scene<S> {
    #[serde(rename = "as")]
    pub person: PersonId,
    pub steps: Few<S, 1, 50>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Do(Action),
    Expect(Expectation),
}

/// Something a person does on a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Open(Route),
    Follow(LinkTarget),
    Submit(Submit),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LinkTarget {
    Link(Label),
    DataId(DataId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    pub form: FormTarget,
    pub fields: Few<Field, 0, 32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<Label>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum FormTarget {
    Heading(Label),
    Label(Label),
    DataId(DataId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub label: Label,
    /// Can be empty: that is how a person clears a field.
    #[serde(deserialize_with = "field_value")]
    pub value: String,
}

fn field_value<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let value = String::deserialize(from)?;
    if value.chars().count() > 4096 {
        return Err(serde::de::Error::custom("not a valid field value"));
    }
    Ok(value)
}

/// Something that must be true. The AI that writes the code never sees one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Expectation {
    ExpectStatus(Status),
    ExpectText {
        target: Target,
        contains: Text<4096>,
    },
    ExpectCount(ExpectCount),
    ExpectOrder {
        #[serde(rename = "in")]
        within: Place,
        items: Items,
        texts: Few<Text<4096>, 1, 1000>,
    },
    ExpectAbsent {
        target: Target,
        text: Text<4096>,
    },
    ExpectRecord {
        record: RecordRef,
        equals: Value,
    },
}

/// An HTTP status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Status(u16);

impl TryFrom<u16> for Status {
    type Error = Invalid;
    fn try_from(status: u16) -> Result<Self, Invalid> {
        if (100..=599).contains(&status) {
            Ok(Self(status))
        } else {
            Err(Invalid { what: "status" })
        }
    }
}

impl From<Status> for u16 {
    fn from(status: Status) -> Self {
        status.0
    }
}

/// `{"page": true}`: the whole page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "bool", into = "bool")]
pub struct WholePage;

impl TryFrom<bool> for WholePage {
    type Error = Invalid;
    fn try_from(yes: bool) -> Result<Self, Invalid> {
        if yes {
            Ok(Self)
        } else {
            Err(Invalid {
                what: "page target",
            })
        }
    }
}

impl From<WholePage> for bool {
    fn from(_: WholePage) -> Self {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Link(Label),
    Heading(Label),
    Label(Label),
    DataId(DataId),
    Page(WholePage),
}

/// A part of the page that can hold a list or a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Heading(Label),
    DataId(DataId),
    Page(WholePage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Items {
    Rows,
    ListItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CountFields", into = "CountFields")]
pub struct ExpectCount {
    pub within: Place,
    pub items: Items,
    pub count: Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Exactly(u16),
    AtLeast(u16),
    AtMost(u16),
}

/// `ExpectCount` as the document writes it: exactly one of the three numbers.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CountFields {
    #[serde(rename = "in")]
    within: Place,
    items: Items,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exactly: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_least: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_most: Option<u16>,
}

impl TryFrom<CountFields> for ExpectCount {
    type Error = Invalid;
    fn try_from(fields: CountFields) -> Result<Self, Invalid> {
        let (count, number) = match (fields.exactly, fields.at_least, fields.at_most) {
            (Some(n), None, None) => (Count::Exactly(n), n),
            (None, Some(n), None) => (Count::AtLeast(n), n),
            (None, None, Some(n)) => (Count::AtMost(n), n),
            _ => return Err(Invalid { what: "count" }),
        };
        if number > 1000 {
            return Err(Invalid { what: "count" });
        }
        Ok(Self {
            within: fields.within,
            items: fields.items,
            count,
        })
    }
}

impl From<ExpectCount> for CountFields {
    fn from(expect: ExpectCount) -> Self {
        let mut fields = Self {
            within: expect.within,
            items: expect.items,
            exactly: None,
            at_least: None,
            at_most: None,
        };
        match expect.count {
            Count::Exactly(n) => fields.exactly = Some(n),
            Count::AtLeast(n) => fields.at_least = Some(n),
            Count::AtMost(n) => fields.at_most = Some(n),
        }
        fields
    }
}

/// A saved record. Our data service answers this, never the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecordRef {
    Extra { family: FamilyId, key: ExtraKey },
    Submission { assignment: RowId, pupil: PersonId },
    Message { id: RowId },
}

/// What the AI learns about a failed step: which one, and what the page showed. It has no place for
/// what was expected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub version: FormatOne,
    /// Counted from 1.
    pub scene: u8,
    /// Counted from 1.
    pub step: u8,
    pub operation: StepKind,
    pub observed: Observed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Open,
    Follow,
    Submit,
    ExpectStatus,
    ExpectText,
    ExpectCount,
    ExpectOrder,
    ExpectAbsent,
    ExpectRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observed {
    pub path: Route,
    /// `None` if there was no answer.
    pub status: Option<Status>,
    #[serde(deserialize_with = "field_value")]
    pub text: String,
    pub truncated: bool,
}
