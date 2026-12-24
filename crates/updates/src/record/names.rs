//! Whose names the comparison knows, and what a journey typed (spec 05, "Names of people").

use super::{Planned, said};
use serde::Deserialize;
use std::collections::BTreeMap;
use yours_core::formats::check::Action;
use yours_core::formats::journey::JourneyId;
use yours_core::ids::PersonId;
use yours_core::ports::versions::CheckError;

#[derive(Deserialize)]
struct School {
    people: Vec<Person>,
}

#[derive(Deserialize)]
struct Person {
    id: PersonId,
    name: String,
}

/// Everybody in the school that the test worlds are filled with.
pub fn people() -> Result<BTreeMap<PersonId, String>, CheckError> {
    let school = include_str!("../../../../contracts/seed.json");
    let school: School = serde_json::from_str(school).map_err(|_| said::ours("the test school"))?;
    let people = school.people.into_iter();
    Ok(people.map(|person| (person.id, person.name)).collect())
}

/// What we planned, and never what a version saved: it could save all names and then show them.
pub fn typed(steps: &[Planned]) -> BTreeMap<JourneyId, Vec<String>> {
    let mut typed: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for Planned { key, action } in steps {
        if let Action::Submit(submit) = action {
            let values = submit
                .fields
                .as_slice()
                .iter()
                .map(|field| field.value.clone());
            typed.entry(key.journey.clone()).or_default().extend(values);
        }
    }
    typed
}
