//! The person themself, with the classes, children and contacts they may see.

use super::pool::{Tx, damaged, get};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::access::Role;
use yours_core::ports::live::StoreError;
use yours_core::time::{TextTime, Time};

struct Class {
    id: String,
    name: String,
    teachers: Vec<String>,
    pupils: Vec<String>,
}

/// Someone the person may write to, and about which pupils.
type Contact = (String, Vec<String>);

/// ID to name and role. A name that is asked for and not there is damage.
struct Names(BTreeMap<String, (String, String)>);

impl Names {
    fn find(&self, id: &str) -> Result<&(String, String), StoreError> {
        let person = self.0.get(id);
        person.ok_or_else(|| damaged("a class or a family names an unknown person"))
    }

    fn public(&self, id: &str) -> Result<Value, StoreError> {
        let (name, _) = self.find(id)?;
        Ok(json!({ "id": id, "name": name }))
    }

    fn with_role(&self, id: &str) -> Result<Value, StoreError> {
        let (name, role) = self.find(id)?;
        Ok(json!({ "id": id, "name": name, "role": role }))
    }

    fn list(&self, ids: &[String]) -> Result<Vec<Value>, StoreError> {
        ids.iter().map(|id| self.public(id)).collect()
    }
}

pub async fn me(
    tx: &Tx,
    who: &str,
    role: Role,
    children: &[String],
    now: Time,
) -> Result<Value, StoreError> {
    let mut classes = classes(tx, who, children).await?;
    let contacts = match role {
        Role::Pupil => teachers_of(who, &classes),
        Role::Teacher => taught_by(tx, who, &classes).await?,
        Role::Parent | Role::Of(_) => Vec::new(),
    };
    if role != Role::Teacher {
        for class in &mut classes {
            class
                .pupils
                .retain(|pupil| pupil == who || children.contains(pupil));
        }
    }

    let mut ids: BTreeSet<&str> = children.iter().map(String::as_str).collect();
    ids.insert(who);
    for class in &classes {
        ids.extend(
            class
                .teachers
                .iter()
                .chain(&class.pupils)
                .map(String::as_str),
        );
    }
    ids.extend(contacts.iter().map(|(id, _)| id.as_str()));
    let names = names(tx, ids.into_iter().collect()).await?;

    let classes = classes.iter().map(|class| {
        Ok(json!({
            "id": class.id,
            "name": class.name,
            "teachers": names.list(&class.teachers)?,
            "pupils": names.list(&class.pupils)?,
        }))
    });
    let contacts = contacts
        .iter()
        .map(|(id, about)| Ok(json!({ "person": names.with_role(id)?, "pupils": about })));
    Ok(json!({
        "person": names.with_role(who)?,
        "now": TextTime(now),
        "classes": classes.collect::<Result<Vec<_>, StoreError>>()?,
        "children": names.list(children)?,
        "contacts": contacts.collect::<Result<Vec<_>, StoreError>>()?,
    }))
}

async fn classes(tx: &Tx, who: &str, children: &[String]) -> Result<Vec<Class>, StoreError> {
    let sql = r#"SELECT id, name, teachers, pupils FROM classes
         WHERE $1 = ANY (teachers) OR $1 = ANY (pupils) OR pupils && $2
         ORDER BY id COLLATE "C""#;
    let rows = tx.rows("classes", sql, &[&who, &children]).await?;
    rows.iter()
        .map(|row| {
            Ok(Class {
                id: get(row, "id")?,
                name: get(row, "name")?,
                teachers: get(row, "teachers")?,
                pupils: get(row, "pupils")?,
            })
        })
        .collect()
}

fn teachers_of(who: &str, classes: &[Class]) -> Vec<Contact> {
    let teachers = classes.iter().flat_map(|class| &class.teachers);
    once_each(teachers.map(|teacher| (teacher.clone(), vec![who.to_owned()])))
}

/// The pupils a teacher teaches, then their parents.
async fn taught_by(tx: &Tx, who: &str, classes: &[Class]) -> Result<Vec<Contact>, StoreError> {
    let mine = classes
        .iter()
        .filter(|class| class.teachers.iter().any(|id| id == who));
    let pupils: Vec<String> = mine.flat_map(|class| class.pupils.clone()).collect();
    let mut contacts = once_each(
        pupils
            .iter()
            .map(|pupil| (pupil.clone(), vec![pupil.clone()])),
    );

    let sql = r#"SELECT person, children FROM parents WHERE children && $1
         ORDER BY person COLLATE "C""#;
    for row in tx.rows("parents", sql, &[&pupils]).await? {
        let mut about: Vec<String> = get(&row, "children")?;
        about.retain(|child| pupils.contains(child));
        contacts.push((get(&row, "person")?, about));
    }
    Ok(contacts)
}

/// Keeps the order. Someone can share two classes with the person.
fn once_each(contacts: impl Iterator<Item = Contact>) -> Vec<Contact> {
    let mut seen = BTreeSet::new();
    contacts
        .filter(|contact| seen.insert(contact.clone()))
        .collect()
}

async fn names(tx: &Tx, ids: Vec<&str>) -> Result<Names, StoreError> {
    let sql = "SELECT id, name, role FROM people WHERE id = ANY ($1)";
    let rows = tx.rows("names", sql, &[&ids]).await?;
    let names = rows
        .iter()
        .map(|row| Ok((get(row, "id")?, (get(row, "name")?, get(row, "role")?))));
    names.collect::<Result<_, StoreError>>().map(Names)
}
