//! What our data service writes down about a page that is watched: a visit to a test world. Nothing
//! that the app says decides which page an operation belongs to, only the pass and the machine.

use crate::pages::Pages;
use crate::{Error, Operation, Output};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::pass::Pass;
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::ids::{ClassId, Hash, PersonId, RequestId};
use yours_core::ports::versions::DataOperation;

/// The recording of one page. It lives and ends with the page.
pub(crate) struct Watch {
    operations: Vec<DataOperation>,
    most: usize,
    too_many: bool,
    failure: Option<Error>,
}

/// What `Access::end_watched` knows about the page that has just ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    /// All data requests that came with its pass from its machine, in the order in which they arrived.
    pub operations: Vec<DataOperation>,
    /// There were more than the limit. They were answered, and are not in the list.
    pub too_many: bool,
    /// The first one that failed for a reason that is not the version's fault.
    pub failure: Option<Error>,
    /// We don't know whether a save was done.
    pub save_uncertain: bool,
}

impl Watch {
    pub(crate) fn new(most: usize) -> Self {
        Self {
            operations: Vec::new(),
            most,
            too_many: false,
            failure: None,
        }
    }

    pub(crate) fn ended(self, save_uncertain: bool) -> Watched {
        Watched {
            operations: self.operations,
            too_many: self.too_many,
            failure: self.failure,
            save_uncertain,
        }
    }

    /// The place in the list. `None`: the list is full.
    fn write_down(&mut self, pass: &Pass, operation: &Operation) -> Result<Option<usize>, Error> {
        if self.operations.len() >= self.most {
            self.too_many = true;
            return Ok(None);
        }
        let Some(described) = describe(&pass.person, operation) else {
            self.failure.get_or_insert(Error::NotWrittenDown);
            return Err(Error::NotWrittenDown);
        };
        self.operations.push(described);
        Ok(Some(self.operations.len() - 1))
    }
}

/// One data request of a watched page. Without `over`, for example because the app hung up, it stays
/// in the list as one that got nothing.
pub(crate) struct Note<'a> {
    pages: &'a Pages,
    request: RequestId,
    place: Option<usize>,
}

impl<'a> Note<'a> {
    /// `pass` is authentic and of this machine. `None`: nobody watches its page. A request that cannot
    /// be written down is refused, because the list would hide it.
    pub(crate) fn new(
        pages: &'a Pages,
        pass: &Pass,
        operation: &Operation,
    ) -> Result<Option<Self>, Error> {
        let place = pages.watching(pass, |watch| watch.write_down(pass, operation));
        let place = place.transpose()?;
        Ok(place.map(|place| Self {
            pages,
            request: pass.request.clone(),
            place,
        }))
    }

    pub(crate) fn over(self, result: &Result<Output, Error>) {
        self.pages.watched(&self.request, |watch| match result {
            Ok(_) => {
                let place = self.place.and_then(|place| watch.operations.get_mut(place));
                if let Some(operation) = place {
                    operation.allowed = true;
                }
            }
            Err(error) if error.is_ours() => {
                watch.failure.get_or_insert(*error);
            }
            Err(_) => {}
        });
    }
}

/// As `DataOperation` says it, and not allowed yet.
fn describe(asks: &PersonId, operation: &Operation) -> Option<DataOperation> {
    let own = || vec![asks.clone()];
    let named = |pupil: &Option<PersonId>| vec![pupil.as_ref().unwrap_or(asks).clone()];
    let (name, kind, about, fields) = match operation {
        Operation::Read(read) => {
            let (name, about, fields) = match read {
                Read::Me => ("me.get", own(), json!({})),
                Read::Assignments { class } => {
                    ("assignments.list", vec![], json!({ "class": class }))
                }
                Read::Submissions { assignment, pupil } => (
                    "submissions.list",
                    named(pupil),
                    json!({ "assignment": assignment, "pupil": pupil }),
                ),
                Read::Messages { about_pupil } => (
                    "messages.list",
                    named(about_pupil),
                    json!({ "about_pupil": about_pupil }),
                ),
                Read::Extra(record) => ("extras.get", own(), json!(record)),
            };
            (name, OperationKind::Read, about, without_unset(fields))
        }
        Operation::Save { write, .. } => {
            let (name, about, fields) = match write {
                Write::CreateAssignment(new) => {
                    ("assignments.create", vec![], serde_json::to_value(new))
                }
                Write::CreateSubmission(new) => {
                    ("submissions.create", own(), serde_json::to_value(new))
                }
                Write::CreateMessage(new) => (
                    "messages.create",
                    vec![new.about_pupil.clone()],
                    serde_json::to_value(new),
                ),
                Write::PutExtra(ExtraRef { family, key }, value) => (
                    "extras.put",
                    own(),
                    Ok(json!({ "family": family, "key": key, "value": value.as_json() })),
                ),
                Write::DeleteExtra(record) => {
                    ("extras.delete", own(), serde_json::to_value(record))
                }
            };
            (name, OperationKind::Write, about, fields.ok()?)
        }
        // Not built yet.
        Operation::ReadV2(_) | Operation::SaveV2 { .. } => return None,
    };
    Some(DataOperation {
        contract: ContractName::new("class-app-v1").ok()?,
        operation: OperationName::new(name).ok()?,
        kind,
        about,
        classes: class(operation).into_iter().collect(),
        content: hashes(fields)?,
        allowed: false,
    })
}

/// The class that the request names.
fn class(operation: &Operation) -> Option<ClassId> {
    match operation {
        Operation::Read(Read::Assignments { class }) => class.clone(),
        Operation::Save {
            write: Write::CreateAssignment(new),
            ..
        } => Some(new.class.clone()),
        // Not built yet, see `describe`.
        Operation::ReadV2(_) | Operation::SaveV2 { .. } => None,
        Operation::Read(_) | Operation::Save { .. } => None,
    }
}

/// One for each field. The names in a JSON object of ours are sorted.
fn hashes(fields: Value) -> Option<BTreeMap<FieldName, Hash>> {
    let Value::Object(fields) = fields else {
        return None;
    };
    let hashes = fields.into_iter().map(|(name, value)| {
        let hash = Hash::of(value.to_string().as_bytes());
        FieldName::new(name).ok().map(|name| (name, hash))
    });
    hashes.collect()
}

/// Only for the filters of a read: in a save, `null` is something that a person can keep.
fn without_unset(mut fields: Value) -> Value {
    if let Value::Object(fields) = &mut fields {
        fields.retain(|_, value| !value.is_null());
    }
    fields
}
