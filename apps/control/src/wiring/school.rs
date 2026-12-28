//! The invented school of `contracts/seed.json`, as far as the program needs it: whom a visitor can choose, and
//! which time it is in a test world. The live database is filled from the same file.

use crate::frame::TestPerson;
use serde::Deserialize;
use yours_core::access::Role;
use yours_core::ids::PersonId;
use yours_core::time::{TextTime, Time};

const SEED: &str = include_str!("../../../../contracts/seed.json");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct School {
    /// In the order of the file, with what the school says about each. The school of the demo has the same people.
    /// Without their e-mail addresses: nothing here needs them.
    pub people: Vec<TestPerson>,
    pub now: Time,
}

/// The file has more than this.
#[derive(Deserialize)]
struct File {
    now: TextTime,
    people: Vec<Person>,
    classes: Vec<Class>,
    parents: Vec<Parent>,
}

#[derive(Deserialize)]
struct Person {
    id: PersonId,
    name: String,
    role: Role,
}

#[derive(Deserialize)]
struct Class {
    name: String,
    teachers: Vec<PersonId>,
    pupils: Vec<PersonId>,
}

#[derive(Deserialize)]
struct Parent {
    person: PersonId,
    children: Vec<PersonId>,
}

pub fn invented() -> Result<School, serde_json::Error> {
    let file: File = serde_json::from_str(SEED)?;
    let people = file.people.iter().map(|one| TestPerson {
        id: one.id.clone(),
        name: one.name.clone(),
        role: one.role,
        about: file.about(&one.id, one.role),
    });
    Ok(School {
        people: people.collect(),
        now: file.now.0,
    })
}

impl File {
    /// What the school says about them, in its order.
    fn about(&self, id: &PersonId, role: Role) -> Option<String> {
        let classes = |is_theirs: &dyn Fn(&Class) -> bool| {
            let theirs = self.classes.iter().filter(|class| is_theirs(class));
            theirs.map(|class| class.name.as_str()).collect::<Vec<_>>()
        };
        let (what, names, and) = match role {
            Role::Pupil => (
                "Class",
                classes(&|class| class.pupils.contains(id)),
                " and ",
            ),
            Role::Teacher => (
                "Teaches",
                classes(&|class| class.teachers.contains(id)),
                " and ",
            ),
            Role::Of(_) => return None,
            Role::Parent => {
                let parent = self.parents.iter().find(|one| one.person == *id)?;
                let person = |id: &PersonId| self.people.iter().find(|one| one.id == *id);
                let children = parent.children.iter().filter_map(person);
                let names: Vec<_> = children.map(|child| child.name.as_str()).collect();
                let what = if names.len() == 1 {
                    "Child:"
                } else {
                    "Children:"
                };
                (what, names, ", ")
            }
        };
        (!names.is_empty()).then(|| format!("{what} {}", names.join(and)))
    }
}
