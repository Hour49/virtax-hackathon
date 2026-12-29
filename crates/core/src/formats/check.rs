//! The check document (`contracts/check`), and the failure that goes back to the AI
//! (`contracts/failure`).

mod saved;

use super::class_app_v1::ExtraValue;
use super::record::{KeyPattern, Parameters, RecordName};
use super::{DataId, FormatOne, Label, Route};
use crate::ids::PersonId;
use crate::text::{Few, Invalid, Text, checked_number, checked_text};
use serde::{Deserialize, Serialize};

pub use saved::{NotForRelease, SavedCheck};

/// What the code change must call things. The AI that writes the code gets these, and never the
/// scenes with their expectations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    pub links: Few<Label, 0, 32>,
    pub headings: Few<Label, 0, 32>,
    pub labels: Few<Label, 0, 32>,
    /// A rebuild gets the same ones, so that it still finds what people saved.
    pub records: Few<RecordKind, 0, 32>,
}

/// One kind of small record that the wish keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordKind {
    pub name: RecordName,
    pub key_pattern: KeyPattern,
    pub meaning: Text<1000>,
    /// It shows the shape, and is not the expected answer.
    pub example: ExtraValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub version: FormatOne,
    pub names: Names,
    pub scenes: Few<Scene<Step>, 1, 10>,
}

impl Check {
    /// In all scenes. A run has one result for each.
    pub fn count_steps(&self) -> usize {
        let scenes = self.scenes.as_slice().iter();
        scenes.map(|scene| scene.steps.as_slice().len()).sum()
    }

    /// Other people's data can make such a check of the owner fail, although the app is right: it types, counts,
    /// says an order, expects that something is not there, or finds a link, a heading or a row by its text. So an
    /// update runs it on the invented school only (spec 05, "Which data a test has").
    pub fn is_only_for_the_school(&self) -> bool {
        let mut scenes = self.scenes.as_slice().iter();
        scenes.any(|scene| scene.steps.as_slice().iter().any(Step::can_be_disturbed))
    }

    /// Every place where a step looks for a label. A release can give one another text, and this is the only
    /// function that says where it counts.
    pub(super) fn labels_looked_for(&mut self) -> impl Iterator<Item = &mut Label> {
        let scenes = self.scenes.as_mut_slice().iter_mut();
        let steps = scenes.flat_map(|scene| scene.steps.as_mut_slice());
        steps.flat_map(Step::labels_looked_for)
    }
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

impl Step {
    /// By what others have saved since. What was there before stays: nobody can change or delete it in the app. The title
    /// of a task is a link and a heading, so a second one can fit, and a label belongs to the app. Every kind of step and
    /// of target is named here, so a new one doesn't compile until somebody has decided about it.
    fn can_be_disturbed(&self) -> bool {
        let is_by_text = |within: &Option<Within>| match within {
            Some(Within::Item(_)) => true,
            Some(Within::DataId(_)) | None => false,
        };
        match self {
            Self::Do(Action::Submit(_) | Action::Follow(LinkTarget::Link { .. }))
            | Self::Expect(
                Expectation::ExpectCount(_)
                | Expectation::ExpectOrder { .. }
                | Expectation::ExpectAbsent { .. },
            ) => true,
            Self::Expect(Expectation::ExpectText { target, .. }) => match target {
                Target::Link { .. } | Target::Heading { .. } => true,
                Target::Label { within, .. } => is_by_text(within),
                Target::DataId { .. } | Target::Page { .. } => false,
            },
            Self::Expect(Expectation::ExpectField(field)) => is_by_text(&field.within),
            Self::Do(Action::Open(_) | Action::Follow(LinkTarget::DataId { .. }))
            | Self::Expect(Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }) => {
                false
            }
        }
    }

    /// What it types or expects, a `within`, a link and a heading are no labels, also with the same text. Every kind
    /// of step and of target is named here, so a new one doesn't compile until somebody has decided about it.
    fn labels_looked_for(&mut self) -> Vec<&mut Label> {
        let one = match self {
            Self::Do(Action::Submit(Submit {
                form,
                fields,
                button,
            })) => {
                let form = match form {
                    FormTarget::Label { label, .. } => Some(label),
                    FormTarget::Heading { .. } | FormTarget::DataId { .. } => None,
                };
                let fields = fields.as_mut_slice().iter_mut();
                let fields = fields.map(|field| &mut field.label);
                return form.into_iter().chain(fields).chain(button).collect();
            }
            Self::Expect(Expectation::ExpectField(field)) => Some(&mut field.label),
            Self::Expect(
                Expectation::ExpectText { target, .. } | Expectation::ExpectAbsent { target, .. },
            ) => match target {
                Target::Label { label, .. } => Some(label),
                Target::Link { .. }
                | Target::Heading { .. }
                | Target::DataId { .. }
                | Target::Page { .. } => None,
            },
            Self::Expect(
                Expectation::ExpectCount(ExpectCount { place, .. })
                | Expectation::ExpectOrder { place, .. },
            ) => match place {
                Place::Heading(_) | Place::DataId(_) | Place::Page(_) => None,
            },
            Self::Do(
                Action::Open(_)
                | Action::Follow(LinkTarget::Link { .. } | LinkTarget::DataId { .. }),
            )
            | Self::Expect(Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }) => None,
        };
        one.into_iter().collect()
    }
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
#[serde(untagged, deny_unknown_fields)]
pub enum LinkTarget {
    Link {
        link: Label,
        #[serde(
            default,
            deserialize_with = "not_null",
            skip_serializing_if = "Option::is_none"
        )]
        within: Option<Within>,
    },
    DataId {
        data_id: DataId,
    },
}

/// The one place on the page to search, for a link or a label that repeats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Within {
    /// The innermost table row or list item that contains this text.
    Item(ItemText),
    DataId(DataId),
}

checked_text! {
    /// Text from the test data. It is no name, so the AI that writes the code never sees it.
    ItemText, "item text", |text| {
        text.chars().count() <= 4096
            && !text.is_empty()
            && text.trim() == text
            && !text.contains(['\r', '\n'])
    };
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    pub form: FormTarget,
    pub fields: Few<Field, 0, 32>,
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub button: Option<Label>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum FormTarget {
    Heading {
        heading: Label,
    },
    Label {
        label: Label,
        #[serde(
            default,
            deserialize_with = "not_null",
            skip_serializing_if = "Option::is_none"
        )]
        within: Option<Within>,
    },
    DataId {
        data_id: DataId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub label: Label,
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub within: Option<Within>,
    /// Text fields: the text, which can be empty. Checkboxes: `on` or empty. Choice lists and radio
    /// buttons: the visible text of the option.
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

/// For a field that may be missing. `null` is not the same: a step that is meant for one row would
/// silently count for the whole page.
pub(super) fn not_null<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    from: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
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
        place: Place,
        /// One for each item. The item contains its text, and may hold more.
        texts: Few<Text<4096>, 1, 1000>,
    },
    ExpectAbsent {
        target: Target,
        text: Text<4096>,
    },
    /// What the field holds.
    ExpectField(Field),
    /// A small record of this wish. Our data service answers it, never the page.
    ExpectRecord {
        record: RecordName,
        parameters: Parameters,
        equals: ExtraValue,
    },
}

checked_number! {
    /// An HTTP status.
    Status, u16, 100..=599;
    /// The place of a scene in its check.
    SceneNumber, u8, 1..=10;
    /// The place of a step in its scene.
    StepNumber, u8, 1..=50;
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
#[serde(untagged, deny_unknown_fields)]
pub enum Target {
    Link {
        link: Label,
        #[serde(
            default,
            deserialize_with = "not_null",
            skip_serializing_if = "Option::is_none"
        )]
        within: Option<Within>,
    },
    Heading {
        heading: Label,
    },
    Label {
        label: Label,
        #[serde(
            default,
            deserialize_with = "not_null",
            skip_serializing_if = "Option::is_none"
        )]
        within: Option<Within>,
    },
    DataId {
        data_id: DataId,
    },
    Page {
        page: WholePage,
    },
}

/// A part of the page that can hold a list or a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Heading(Label),
    DataId(DataId),
    Page(WholePage),
}

/// How many items the place has: table rows and list items, both counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CountFields", into = "CountFields")]
pub struct ExpectCount {
    pub place: Place,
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
    place: Place,
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    exactly: Option<u16>,
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    at_least: Option<u16>,
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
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
            place: fields.place,
            count,
        })
    }
}

impl From<ExpectCount> for CountFields {
    fn from(expect: ExpectCount) -> Self {
        let mut fields = Self {
            place: expect.place,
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

/// What the AI learns about a failed step: which one, and what the page showed. It has no place for
/// what was expected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub version: FormatOne,
    pub scene: SceneNumber,
    pub step: StepNumber,
    pub operation: StepKind,
    pub reason: FailureReason,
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
    ExpectField,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureReason {
    ExpectationFailed,
    /// Nothing on the page fits the target.
    NotFound,
    /// Several things fit, or two labels of one `submit` mean the same control. Without the wish, the
    /// check is bad. If it happens only with the wish, the change put something on the page twice or gave
    /// one control two names.
    AmbiguousTarget,
    RequestFailed,
    /// An answer came, and it is over a limit of the page reader or of the visit. Nobody knows what stands on it.
    PageTooLarge,
    RecordNotFound,
    InvalidFieldValue,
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
