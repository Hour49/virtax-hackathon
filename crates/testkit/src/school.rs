//! The invented school of `contracts/seed.json`, with the rules of `contracts/class-app-v1`.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use yours_core::access::Refusal;
pub use yours_core::access::Role;
use yours_core::formats::class_app_v1::{
    ExtraValue, MOST_ITEMS, MOST_LIST_TEXT, MOST_SENT, MOST_SENT_TEXT, NewAssignment, NewMessage,
    NewSubmission, Read, SENDER_SECONDS, Write,
};
use yours_core::ids::{ClassId, ExtraKey, FamilyId, PersonId, RowId};
use yours_core::text::Text;
use yours_core::time::{TextTime, Time};

const SEED: &str = include_str!("../../../contracts/seed.json");
const DEMO: &str = include_str!("../../../contracts/demo-school.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct School {
    version: u8,
    school: Value,
    pub now: TextTime,
    pub people: Vec<Person>,
    pub classes: Vec<Class>,
    pub parents: Vec<Parent>,
    pub assignments: Vec<Assignment>,
    pub submissions: Vec<Submission>,
    pub messages: Vec<Message>,
    pub extras: Vec<Extra>,
    /// Since release 2: the messages that only the pupil and the teacher may read. The seed has none.
    #[serde(skip)]
    pub(crate) teacher_only: BTreeSet<RowId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub id: PersonId,
    pub name: String,
    pub role: Role,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Class {
    pub id: ClassId,
    pub name: String,
    pub teachers: Vec<PersonId>,
    pub pupils: Vec<PersonId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parent {
    pub person: PersonId,
    pub children: Vec<PersonId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub id: RowId,
    pub class: ClassId,
    pub title: Text<512>,
    pub instructions: Text<16384>,
    pub deadline: TextTime,
    pub created_by: PersonId,
    pub created_at: TextTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    pub id: RowId,
    pub assignment: RowId,
    pub pupil: PersonId,
    pub work: Text<16384>,
    pub submitted_at: TextTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: RowId,
    pub from: PersonId,
    pub to: PersonId,
    pub about_pupil: PersonId,
    pub text: Text<8192>,
    pub sent_at: TextTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extra {
    pub family: FamilyId,
    pub person: PersonId,
    pub key: ExtraKey,
    pub value: ExtraValue,
}

impl Default for School {
    fn default() -> Self {
        Self::invented()
    }
}

/// What a person typed into a new row, and when we saved it. Long lists and senders are measured by it.
trait Typed {
    fn at(&self) -> (TextTime, RowId);
    fn size(&self) -> usize;
}

impl Typed for Assignment {
    fn at(&self) -> (TextTime, RowId) {
        (self.created_at, self.id)
    }

    fn size(&self) -> usize {
        self.title.as_str().len() + self.instructions.as_str().len()
    }
}

impl Typed for Message {
    fn at(&self) -> (TextTime, RowId) {
        (self.sent_at, self.id)
    }

    fn size(&self) -> usize {
        self.text.as_str().len()
    }
}

/// The newest rows, up to the first one that doesn't fit into a list any more.
fn newest<T: Typed>(mut rows: Vec<&T>) -> Vec<&T> {
    rows.sort_by_key(|row| Reverse(row.at()));
    rows.truncate(MOST_ITEMS);
    let mut size = 0;
    let fits = |row: &&T| {
        size += row.size();
        size <= MOST_LIST_TEXT
    };
    rows.into_iter().take_while(fits).collect()
}

/// May this person add `new` to the rows that they have saved?
fn may_send<'a, T: Typed + 'a>(
    saved: impl Iterator<Item = &'a T>,
    new: &T,
    now: Time,
) -> Result<(), Refusal> {
    let counts = |row: &&T| {
        let at = row.at().0.0;
        at <= now && now.since(at) < SENDER_SECONDS
    };
    let sizes: Vec<_> = saved.filter(counts).map(Typed::size).collect();
    let size = sizes.iter().sum::<usize>() + new.size();
    if sizes.len() < MOST_SENT && size <= MOST_SENT_TEXT {
        Ok(())
    } else {
        Err(Refusal::AppRule)
    }
}

fn next_id(ids: impl Iterator<Item = RowId>) -> Result<RowId, Refusal> {
    let last = ids.map(u64::from).max().unwrap_or(0);
    RowId::try_from(last + 1).map_err(|_| Refusal::AppRule)
}

impl School {
    /// A school without anybody and anything, for a database that has another app.
    pub(crate) fn nobody() -> Self {
        Self {
            people: Vec::new(),
            classes: Vec::new(),
            parents: Vec::new(),
            assignments: Vec::new(),
            submissions: Vec::new(),
            messages: Vec::new(),
            extras: Vec::new(),
            ..Self::invented()
        }
    }

    /// The school as `contracts/seed.json` has it.
    #[allow(clippy::expect_used)] // The file is part of the program, and a test reads it.
    pub fn invented() -> Self {
        serde_json::from_str(SEED).expect("contracts/seed.json fits its types")
    }

    /// The school that the demo's live database begins with (`contracts/demo-school.json`). Test worlds never
    /// have it.
    #[allow(clippy::expect_used)] // As above.
    pub fn for_the_demo() -> Self {
        serde_json::from_str(DEMO).expect("contracts/demo-school.json fits its types")
    }

    pub fn person(&self, id: &PersonId) -> Option<&Person> {
        self.people.iter().find(|person| person.id == *id)
    }

    pub fn role(&self, id: &PersonId) -> Option<Role> {
        self.person(id).map(|person| person.role)
    }

    fn children(&self, id: &PersonId) -> &[PersonId] {
        let parent = self.parents.iter().find(|parent| parent.person == *id);
        parent.map_or(&[], |parent| &parent.children)
    }

    /// The classes a person may see.
    fn classes_of(&self, id: &PersonId) -> Vec<&Class> {
        let children = self.children(id);
        let sees = |class: &&Class| {
            class.teachers.contains(id)
                || class
                    .pupils
                    .iter()
                    .any(|pupil| pupil == id || children.contains(pupil))
        };
        self.classes.iter().filter(sees).collect()
    }

    fn teaches(&self, teacher: &PersonId, pupil: &PersonId) -> bool {
        let both = |class: &Class| class.teachers.contains(teacher) && class.pupils.contains(pupil);
        self.classes.iter().any(both)
    }

    fn public(&self, id: &PersonId) -> Value {
        json!({ "id": id, "name": self.person(id).map(|person| &person.name) })
    }

    fn with_role(&self, id: &PersonId) -> Value {
        let person = self.person(id);
        json!({
            "id": id,
            "name": person.map(|person| &person.name),
            "role": person.map(|person| person.role),
        })
    }

    /// The answer to a read. Small records are not the school's business.
    pub(crate) fn read(&self, who: &PersonId, read: &Read, now: Time) -> Result<Value, Refusal> {
        let role = self.role(who).ok_or(Refusal::AppRule)?;
        match read {
            Read::Me => Ok(self.me(who, role, now)),
            Read::Assignments { class } => {
                let seen = self.classes_of(who);
                let mut rows: Vec<_> = self.assignments.iter().collect();
                rows.retain(|row| seen.iter().any(|one| one.id == row.class));
                rows.retain(|row| class.as_ref().is_none_or(|class| *class == row.class));
                rows = newest(rows);
                rows.sort_by_key(|row| (row.deadline, row.id));
                Ok(json!({ "items": rows }))
            }
            Read::Submissions { assignment, pupil } => {
                let mut rows: Vec<_> = self.submissions.iter().collect();
                rows.retain(|row| self.sees_submission(who, role, row));
                rows.retain(|row| assignment.is_none_or(|assignment| assignment == row.assignment));
                rows.retain(|row| pupil.as_ref().is_none_or(|pupil| *pupil == row.pupil));
                // Never cut: a missing one would say "not handed in".
                if rows.len() > MOST_ITEMS {
                    return Err(Refusal::AppRule);
                }
                rows.sort_by_key(|row| (row.assignment, &row.pupil, row.id));
                Ok(json!({ "items": rows }))
            }
            Read::Messages { about_pupil } => {
                let children = self.children(who);
                let sees = |id: &PersonId| id == who || children.contains(id);
                let mut rows: Vec<_> = self.messages.iter().collect();
                rows.retain(|row| sees(&row.from) || sees(&row.to));
                rows.retain(|row| {
                    !self.teacher_only.contains(&row.id) || row.from == *who || row.to == *who
                });
                rows.retain(|row| about_pupil.as_ref().is_none_or(|id| *id == row.about_pupil));
                rows = newest(rows);
                rows.sort_by_key(|row| (row.sent_at, row.id));
                Ok(json!({ "items": rows }))
            }
            Read::Extra(_) => Err(Refusal::OperationNotAllowed),
        }
    }

    fn sees_submission(&self, who: &PersonId, role: Role, row: &Submission) -> bool {
        match role {
            Role::Pupil => row.pupil == *who,
            Role::Parent => self.children(who).contains(&row.pupil),
            Role::Teacher => self
                .class_of(row.assignment)
                .is_some_and(|class| class.teachers.contains(who)),
            Role::Of(_) => false,
        }
    }

    fn class_of(&self, assignment: RowId) -> Option<&Class> {
        let row = self.assignments.iter().find(|row| row.id == assignment)?;
        self.classes.iter().find(|class| class.id == row.class)
    }

    fn me(&self, who: &PersonId, role: Role, now: Time) -> Value {
        let children = self.children(who);
        let sees =
            |pupil: &&PersonId| role == Role::Teacher || *pupil == who || children.contains(pupil);
        let people = |ids: Vec<&PersonId>| -> Vec<Value> {
            ids.into_iter().map(|id| self.public(id)).collect()
        };
        let classes: Vec<_> = self
            .classes_of(who)
            .into_iter()
            .map(|class| {
                json!({
                    "id": class.id,
                    "name": class.name,
                    "teachers": people(class.teachers.iter().collect()),
                    "pupils": people(class.pupils.iter().filter(sees).collect()),
                })
            })
            .collect();
        json!({
            "person": self.with_role(who),
            "now": TextTime(now),
            "classes": classes,
            "children": people(children.iter().collect()),
            "contacts": self.contacts(who, role),
        })
    }

    /// Whom a person may write to, and about which pupils.
    fn contacts(&self, who: &PersonId, role: Role) -> Vec<Value> {
        let contact = |id: &PersonId, about: Vec<&PersonId>| json!({ "person": self.with_role(id), "pupils": about });
        let mut found: Vec<(&PersonId, Vec<&PersonId>)> = Vec::new();
        for class in self.classes_of(who) {
            let others = match role {
                Role::Pupil => class.teachers.iter().map(|id| (id, vec![who])).collect(),
                Role::Teacher => class.pupils.iter().map(|id| (id, vec![id])).collect(),
                Role::Parent | Role::Of(_) => Vec::new(),
            };
            for other in others {
                if !found.contains(&other) {
                    found.push(other);
                }
            }
        }
        if role == Role::Teacher {
            for parent in &self.parents {
                let mut taught: Vec<_> = parent.children.iter().collect();
                taught.retain(|child| self.teaches(who, child));
                if !taught.is_empty() {
                    found.push((&parent.person, taught));
                }
            }
        }
        let contacts = found.into_iter();
        contacts.map(|(id, about)| contact(id, about)).collect()
    }

    /// May this person do this at all? Asked again before a repeated save gets its old answer.
    pub(crate) fn may_write(&self, who: &PersonId, write: &Write) -> Result<(), Refusal> {
        let role = self.role(who).ok_or(Refusal::AppRule)?;
        let allowed = match write {
            Write::CreateAssignment(new) => {
                let class = self.classes.iter().find(|class| class.id == new.class);
                class.is_some_and(|class| class.teachers.contains(who))
            }
            Write::CreateSubmission(new) => {
                role == Role::Pupil
                    && self
                        .class_of(new.assignment)
                        .is_some_and(|class| class.pupils.contains(who))
            }
            Write::CreateMessage(new) => match role {
                Role::Pupil => new.about_pupil == *who && self.teaches(&new.to, who),
                Role::Teacher => {
                    self.teaches(who, &new.about_pupil)
                        && (new.to == new.about_pupil
                            || self.children(&new.to).contains(&new.about_pupil))
                }
                Role::Parent | Role::Of(_) => false,
            },
            Write::PutExtra(..) | Write::DeleteExtra(_) => true,
        };
        if allowed {
            Ok(())
        } else {
            Err(Refusal::AppRule)
        }
    }

    /// Beside `may_write`: may this person ask for it?
    pub(crate) fn may_be_teacher_only(&self, who: &PersonId) -> Result<(), Refusal> {
        match self.role(who) {
            Some(Role::Pupil) => Ok(()),
            _ => Err(Refusal::AppRule),
        }
    }

    /// The change and its answer. What it refuses here depends on what is saved already, so a
    /// repeated save must never come this far.
    pub(crate) fn write(
        &mut self,
        who: &PersonId,
        write: &Write,
        now: Time,
    ) -> Result<Value, Refusal> {
        match write {
            Write::CreateAssignment(new) => self.add_assignment(who, new, now),
            Write::CreateSubmission(new) => self.add_submission(who, new, now),
            Write::CreateMessage(new) => self.add_message(who, new, now),
            Write::PutExtra(..) | Write::DeleteExtra(_) => Err(Refusal::OperationNotAllowed),
        }
    }

    fn add_assignment(
        &mut self,
        who: &PersonId,
        new: &NewAssignment,
        now: Time,
    ) -> Result<Value, Refusal> {
        if new.deadline.0 <= now {
            return Err(Refusal::AppRule);
        }
        let row = Assignment {
            id: next_id(self.assignments.iter().map(|row| row.id))?,
            class: new.class.clone(),
            title: new.title.clone(),
            instructions: new.instructions.clone(),
            deadline: new.deadline,
            created_by: who.clone(),
            created_at: TextTime(now),
        };
        let saved = self.assignments.iter();
        may_send(saved.filter(|old| old.created_by == *who), &row, now)?;
        let answer = json!(row);
        self.assignments.push(row);
        Ok(answer)
    }

    fn add_submission(
        &mut self,
        who: &PersonId,
        new: &NewSubmission,
        now: Time,
    ) -> Result<Value, Refusal> {
        let same = |row: &Submission| row.assignment == new.assignment && row.pupil == *who;
        if self.submissions.iter().any(same) {
            return Err(Refusal::AppRule);
        }
        let row = Submission {
            id: next_id(self.submissions.iter().map(|row| row.id))?,
            assignment: new.assignment,
            pupil: who.clone(),
            work: new.work.clone(),
            submitted_at: TextTime(now),
        };
        let answer = json!(row);
        self.submissions.push(row);
        Ok(answer)
    }

    fn add_message(
        &mut self,
        who: &PersonId,
        new: &NewMessage,
        now: Time,
    ) -> Result<Value, Refusal> {
        let row = Message {
            id: next_id(self.messages.iter().map(|row| row.id))?,
            from: who.clone(),
            to: new.to.clone(),
            about_pupil: new.about_pupil.clone(),
            text: new.text.clone(),
            sent_at: TextTime(now),
        };
        let saved = self.messages.iter();
        may_send(saved.filter(|old| old.from == *who), &row, now)?;
        let answer = json!(row);
        self.messages.push(row);
        Ok(answer)
    }
}
