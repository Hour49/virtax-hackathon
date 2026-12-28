//! The types of the fields, and which values they take.

use crate::ids::{PersonId, RowId};
use crate::text::Invalid;
use crate::time::TextTime;
use serde::Deserialize;
use serde_json::Value;

use super::contract::Word;

/// The most bytes in one text.
pub const MOST_TEXT: usize = 16_384;
/// The largest whole number that every JSON reader keeps exactly.
const SAFE: i64 = (1 << 53) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdKind {
    /// We count, and an app can't choose.
    Number,
    /// Such rows come only from the data of the package.
    Word,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// In bytes of UTF-8.
    Text {
        min: usize,
        max: usize,
    },
    Whole {
        min: i64,
        max: i64,
    },
    YesNo,
    Day,
    Time,
    OneOf(Vec<String>),
    Ref(Word),
}

impl Kind {
    /// The table behind a `ref`.
    pub fn leads_to(&self) -> Option<&Word> {
        if let Self::Ref(to) = self {
            Some(to)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Form")]
pub struct Field {
    pub kind: Kind,
    pub optional: bool,
    /// Its name in the contract before this one.
    pub was: Option<Word>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    #[serde(rename = "type")]
    kind: String,
    min: Option<i64>,
    max: Option<i64>,
    values: Option<Vec<String>>,
    to: Option<Word>,
    #[serde(default)]
    optional: bool,
    was: Option<Word>,
}

impl TryFrom<Form> for Field {
    type Error = Invalid;

    fn try_from(form: Form) -> Result<Self, Invalid> {
        let invalid = || Invalid { what: "field type" };
        let kind = match (form.kind.as_str(), form.min, form.max, form.values, form.to) {
            ("text", Some(min), Some(max), None, None) => {
                let size = |number: i64| usize::try_from(number).map_err(|_| invalid());
                let (min, max) = (size(min)?, size(max)?);
                if min > max || max == 0 || max > MOST_TEXT {
                    return Err(invalid());
                }
                Kind::Text { min, max }
            }
            ("whole", Some(min), Some(max), None, None) => {
                if min > max || min < -SAFE || max > SAFE {
                    return Err(invalid());
                }
                Kind::Whole { min, max }
            }
            ("yes_no", None, None, None, None) => Kind::YesNo,
            ("day", None, None, None, None) => Kind::Day,
            ("time", None, None, None, None) => Kind::Time,
            ("one_of", None, None, Some(values), None) => {
                let differ = (1..).zip(&values).all(|(next, value)| {
                    is_word(value) && values.iter().skip(next).all(|other| other != value)
                });
                if values.is_empty() || !differ {
                    return Err(invalid());
                }
                Kind::OneOf(values)
            }
            ("ref", None, None, None, Some(to)) => Kind::Ref(to),
            _ => return Err(invalid()),
        };
        Ok(Self {
            kind,
            optional: form.optional,
            was: form.was,
        })
    }
}

/// An `id` that is a word, and a value of `one_of`. It fits into an address as it is.
pub fn is_word(text: &str) -> bool {
    PersonId::new(text).is_ok()
}

fn is_time(text: &str) -> bool {
    TextTime::try_from(text.to_owned()).is_ok()
}

impl IdKind {
    pub fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Number => value.as_u64().is_some_and(|id| RowId::try_from(id).is_ok()),
            Self::Word => value.as_str().is_some_and(is_word),
        }
    }

    /// From an address.
    pub fn read(self, text: &str) -> Option<Value> {
        let value = match self {
            Self::Number => whole(text)?,
            Self::Word => text.into(),
        };
        self.accepts(&value).then_some(value)
    }
}

/// Written in one way only: without a plus, a needless zero or a space.
fn whole(text: &str) -> Option<Value> {
    let number: i64 = text.parse().ok()?;
    (number.to_string() == text).then(|| number.into())
}

impl Field {
    /// `ids` is how the table counts to which a `ref` leads. The character U+0000 is refused, because Postgres
    /// can't keep it.
    pub fn accepts(&self, value: &Value, ids: IdKind) -> bool {
        if value.is_null() {
            return self.optional;
        }
        let text = value.as_str();
        match &self.kind {
            Kind::Text { min, max } => {
                text.is_some_and(|text| (*min..=*max).contains(&text.len()) && !text.contains('\0'))
            }
            Kind::Whole { min, max } => value.as_i64().is_some_and(|n| (*min..=*max).contains(&n)),
            Kind::YesNo => value.is_boolean(),
            Kind::Day => {
                text.is_some_and(|day| day.len() == 10 && is_time(&format!("{day}T00:00:00Z")))
            }
            Kind::Time => text.is_some_and(is_time),
            Kind::OneOf(values) => text.is_some_and(|text| values.iter().any(|one| one == text)),
            Kind::Ref(_) => ids.accepts(value),
        }
    }

    /// From an address. Texts and times can't be asked for: they would have to be written in another way there.
    pub fn read(&self, text: &str, ids: IdKind) -> Option<Value> {
        let value = match &self.kind {
            Kind::Text { .. } | Kind::Time => return None,
            Kind::Whole { .. } => whole(text)?,
            Kind::YesNo => text.parse::<bool>().ok()?.into(),
            Kind::Day | Kind::OneOf(_) => text.into(),
            Kind::Ref(_) => ids.read(text)?,
        };
        self.accepts(&value, ids).then_some(value)
    }

    pub fn can_be_asked_for(&self) -> bool {
        !matches!(self.kind, Kind::Text { .. } | Kind::Time)
    }

    /// Does each value of `other` fit in here? `word_ids`: a `ref` in `other` is a word and no number.
    pub fn takes(&self, other: &Self, word_ids: bool) -> bool {
        if other.optional && !self.optional {
            return false;
        }
        match (&self.kind, &other.kind) {
            (
                Kind::Text { min, max },
                Kind::Text {
                    min: low,
                    max: high,
                },
            ) => min <= low && high <= max,
            (Kind::Text { min, max }, Kind::OneOf(values)) => values
                .iter()
                .all(|value| (*min..=*max).contains(&value.len())),
            (Kind::Text { min, max }, Kind::Ref(_)) => word_ids && *min <= 1 && *max >= 64,
            (
                Kind::Whole { min, max },
                Kind::Whole {
                    min: low,
                    max: high,
                },
            ) => min <= low && high <= max,
            (Kind::OneOf(all), Kind::OneOf(values)) => {
                values.iter().all(|value| all.contains(value))
            }
            (own, other) => own == other,
        }
    }
}
