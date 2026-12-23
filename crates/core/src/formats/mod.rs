//! The formats in `contracts/`, as types. Reading one checks every field and every limit.
//!
//! A few rules look at several fields at once, or at things outside the document. The package that
//! reads the document checks those: names, people and records in a check (`crates/checks`), who a journey
//! belongs to and the lists in a release (`crates/updates`).

pub mod change;
pub mod check;
pub mod class_app_v1;
pub mod journey;
pub mod pass;
pub mod record;
pub mod release;
pub mod save;

use crate::text::{Invalid, checked_text};
use serde::{Deserialize, Serialize};

checked_text! {
    /// What a person sees on the page: the text of a link, a heading or a label.
    Label, "label", |text| {
        text.chars().count() <= 120
            && !text.is_empty()
            && text.trim() == text
            && !text.contains(['\r', '\n'])
    };
    /// An address inside the app. It can never name another site.
    Route, "route", |text| {
        text.len() <= 512
            && text.starts_with('/')
            && !text.starts_with("//")
            && text.split('%').skip(1).all(|rest| {
                rest.get(..2).is_some_and(|code| code.chars().all(|c| c.is_ascii_hexdigit()))
            })
            && text.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, '_' | '/' | '?' | '=' | '&' | '.' | '-' | '%')
            })
    };
    /// An element ID that the app makes from its data, such as `assignment-12`.
    DataId, "data ID", |text| {
        text.len() <= 96
            && text.split_once('-').is_some_and(|(kind, id)| match kind {
                "assignment" | "submission" | "message" => {
                    !id.is_empty() && !id.starts_with('0') && id.chars().all(|c| c.is_ascii_digit())
                }
                "person" => crate::ids::PersonId::new(id).is_ok(),
                _ => false,
            })
    };
}

/// The version number of a format. Only 1 exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct FormatOne;

impl TryFrom<u8> for FormatOne {
    type Error = Invalid;
    fn try_from(number: u8) -> Result<Self, Invalid> {
        if number == 1 {
            Ok(Self)
        } else {
            Err(Invalid {
                what: "format version",
            })
        }
    }
}

impl From<FormatOne> for u8 {
    fn from(_: FormatOne) -> Self {
        1
    }
}
