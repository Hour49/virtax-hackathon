//! What the update tester does in every world (`contracts/journey`).

use super::FormatOne;
use super::check::{Action, Names, Scene};
use crate::ids::PersonId;
use crate::text::{Few, checked_text};
use crate::time::TextTime;
use serde::{Deserialize, Serialize};

checked_text! {
    JourneyId, "journey ID", |text| PersonId::new(text).is_ok();
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journey {
    pub version: FormatOne,
    pub id: JourneyId,
    /// What the app is told the time is. It is the same in every world.
    pub now: TextTime,
    pub source: Source,
    pub names: Names,
    pub scenes: Few<Scene<Action>, 1, 10>,
}

/// Whose data the journey runs on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    /// The invented school.
    Seed,
    /// A real person, in their own copy. Every scene must be theirs.
    Person { person: PersonId },
}
