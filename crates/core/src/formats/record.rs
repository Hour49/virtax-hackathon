//! How a check names the small records of its own wish, without knowing the wish's family ID.

use crate::ids::{ExtraKey, RowId};
use crate::text::{Invalid, checked_text};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

checked_text! {
    /// The name of one kind of record, such as `step`.
    RecordName, "record name", |text| {
        text.len() <= 64
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
    };
    /// A name in braces in a key pattern.
    ParameterName, "parameter name", |text| {
        text.len() <= 32
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    /// Text that stands for a parameter.
    KeyText, "key text", |text| text.len() <= 64 && ExtraKey::new(text).is_ok();
    /// How the keys are made, such as `assignment-{assignment}.step-{n}`.
    KeyPattern, "key pattern", |text| is_pattern(text);
}

pub type Parameters = BTreeMap<ParameterName, KeyPart>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyPart {
    Number(RowId),
    Text(KeyText),
}

impl fmt::Display for KeyPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{}", u64::from(*number)),
            Self::Text(text) => text.fmt(f),
        }
    }
}

enum Part<'a> {
    Literal(&'a str),
    Parameter(ParameterName),
}

/// `None` if a brace has no partner or a parameter has a wrong name.
fn parts(pattern: &str) -> Option<Vec<Part<'_>>> {
    let mut found = Vec::new();
    let mut rest = pattern;
    while let Some((literal, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        found.push(Part::Literal(literal));
        found.push(Part::Parameter(ParameterName::new(name).ok()?));
        rest = after;
    }
    found.push(Part::Literal(rest));
    Some(found)
}

fn is_pattern(text: &str) -> bool {
    let Some(parts) = parts(text) else {
        return false;
    };
    let mut names = BTreeSet::new();
    let mut probe = String::new();
    for part in parts {
        match part {
            Part::Literal(literal) => probe.push_str(literal),
            Part::Parameter(name) => {
                probe.push('1');
                if !names.insert(name) {
                    return false;
                }
            }
        }
    }
    text.len() <= 128 && names.len() <= 16 && ExtraKey::new(probe).is_ok()
}

impl KeyPattern {
    /// The key for these parameters, which must be exactly the ones in the pattern.
    pub fn key(&self, parameters: &Parameters) -> Result<ExtraKey, Invalid> {
        const WRONG: Invalid = Invalid {
            what: "set of parameters",
        };
        let mut key = String::new();
        let mut used = 0;
        for part in parts(self.as_str()).ok_or(WRONG)? {
            match part {
                Part::Literal(literal) => key.push_str(literal),
                Part::Parameter(name) => {
                    let value = parameters.get(&name).ok_or(WRONG)?;
                    key.push_str(&value.to_string());
                    used += 1;
                }
            }
        }
        if used != parameters.len() {
            return Err(WRONG);
        }
        ExtraKey::new(key)
    }
}
