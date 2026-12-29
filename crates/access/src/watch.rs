//! What our data service writes down about a page that is watched: a visit to a test world. Nothing
//! that the app says decides which page an operation belongs to, only the pass and the machine.

use crate::pages::Pages;
use crate::{Error, Operation, Output};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::app::{AppRead, AppWrite};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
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
    /// Saves whose time is over, and that have no answer yet.
    late_saves: usize,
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
            late_saves: 0,
        }
    }

    pub(crate) fn ended(self, save_uncertain: bool) -> Watched {
        let too_late = (self.late_saves > 0).then_some(Error::TookTooLong);
        Watched {
            operations: self.operations,
            too_many: self.too_many,
            failure: self.failure.or(too_late),
            save_uncertain,
        }
    }

    /// The first failure that is not the version's fault stays.
    pub(crate) fn our_failure(&mut self, error: Error) {
        self.failure.get_or_insert(error);
    }

    pub(crate) fn a_save_is_late(&mut self) {
        self.late_saves += 1;
    }

    pub(crate) fn a_late_save_has_its_answer(&mut self) {
        self.late_saves = self.late_saves.saturating_sub(1);
    }

    /// The place in the list. `None`: the list is full.
    fn write_down(&mut self, pass: &Pass, operation: &Operation) -> Result<Option<usize>, Error> {
        if self.operations.len() >= self.most {
            self.too_many = true;
            return Ok(None);
        }
        let Some(described) = describe(&pass.person, operation) else {
            self.our_failure(Error::NotWrittenDown);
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
            Err(error) if error.is_ours() => watch.our_failure(*error),
            Err(_) => {}
        });
    }
}

/// As `DataOperation` says it, and not allowed yet.
fn describe(asks: &PersonId, operation: &Operation) -> Option<DataOperation> {
    let (contract, kind, asked) = match operation {
        Operation::Read(read) => (V1, OperationKind::Read, a_read(asks, read)),
        // The questions are the same.
        Operation::ReadV2(read) => (V2, OperationKind::Read, a_read(asks, read)),
        Operation::Save { write, .. } => (V1, OperationKind::Write, a_save(asks, write)?),
        Operation::SaveV2 { write, .. } => (V2, OperationKind::Write, a_save_v2(asks, write)?),
        Operation::ReadApp { contract, read } => (
            contract.as_str(),
            OperationKind::Read,
            an_app_read(asks, read),
        ),
        Operation::SaveApp {
            contract, write, ..
        } => (
            contract.as_str(),
            OperationKind::Write,
            an_app_save(asks, write)?,
        ),
    };
    Some(DataOperation {
        contract: ContractName::new(contract).ok()?,
        operation: OperationName::new(asked.name).ok()?,
        kind,
        about: asked.about,
        classes: class(operation).into_iter().collect(),
        content: hashes(asked.fields)?,
        allowed: false,
    })
}

const V1: &str = "class-app-v1";
const V2: &str = "class-app-v2";

struct Asked<'a> {
    name: &'a str,
    about: Vec<PersonId>,
    fields: Value,
}

/// The name in the contracts. Nothing in it comes from a person or an app.
pub(crate) fn name_of(read: &Read) -> &'static str {
    match read {
        Read::Me => "me.get",
        Read::Assignments { .. } => "assignments.list",
        Read::Submissions { .. } => "submissions.list",
        Read::Messages { .. } => "messages.list",
        Read::Extra(_) => "extras.get",
    }
}

pub(crate) fn name_in_app(read: &AppRead) -> &str {
    match read {
        AppRead::Me => "me.get",
        AppRead::List(asked) => asked.operation().as_str(),
        AppRead::Extra(_) => "extras.get",
    }
}

/// Whom a row is about, only the app knows. So `about` names nobody but the one who asks, and only where it is certain.
fn an_app_read<'a>(asks: &PersonId, read: &'a AppRead) -> Asked<'a> {
    let own = || vec![asks.clone()];
    let (about, fields) = match read {
        AppRead::Me => (own(), json!({})),
        AppRead::List(asked) => (vec![], json!(asked.values())),
        AppRead::Extra(record) => (own(), json!(record)),
    };
    Asked {
        name: name_in_app(read),
        about,
        fields,
    }
}

fn an_app_save<'a>(asks: &PersonId, write: &'a AppWrite) -> Option<Asked<'a>> {
    match write {
        AppWrite::Change(asked) => Some(Asked {
            name: asked.operation().as_str(),
            about: vec![],
            fields: json!(asked.values()),
        }),
        AppWrite::PutExtra(extra, value) => {
            a_save(asks, &Write::PutExtra(extra.clone(), value.clone()))
        }
        AppWrite::DeleteExtra(extra) => a_save(asks, &Write::DeleteExtra(extra.clone())),
    }
}

fn a_read(asks: &PersonId, read: &Read) -> Asked<'static> {
    let own = || vec![asks.clone()];
    let named = |pupil: &Option<PersonId>| vec![pupil.as_ref().unwrap_or(asks).clone()];
    let (about, fields) = match read {
        Read::Me => (own(), json!({})),
        Read::Assignments { class } => (vec![], json!({ "class": class })),
        Read::Submissions { assignment, pupil } => (
            named(pupil),
            json!({ "assignment": assignment, "pupil": pupil }),
        ),
        Read::Messages { about_pupil } => {
            (named(about_pupil), json!({ "about_pupil": about_pupil }))
        }
        Read::Extra(record) => (own(), json!(record)),
    };
    let fields = without_unset(fields);
    Asked {
        name: name_of(read),
        about,
        fields,
    }
}

fn a_save(asks: &PersonId, write: &Write) -> Option<Asked<'static>> {
    let own = || vec![asks.clone()];
    let (name, about, fields) = match write {
        Write::CreateAssignment(new) => ("assignments.create", vec![], serde_json::to_value(new)),
        Write::CreateSubmission(new) => ("submissions.create", own(), serde_json::to_value(new)),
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
        Write::DeleteExtra(record) => ("extras.delete", own(), serde_json::to_value(record)),
    };
    let fields = fields.ok()?;
    Some(Asked {
        name,
        about,
        fields,
    })
}

/// Its own names and fields, where they are not those of contract 1.
fn a_save_v2(asks: &PersonId, write: &class_app_v2::Write) -> Option<Asked<'static>> {
    use class_app_v2::Write as WriteV2;
    let same = a_save(asks, &write.in_v1())?;
    let (name, fields) = match write {
        WriteV2::ScheduleAssignment(new) => ("assignments.schedule", serde_json::to_value(new)),
        WriteV2::CreateMessage(new) => (same.name, serde_json::to_value(new)),
        WriteV2::CreateSubmission(_) | WriteV2::PutExtra(..) | WriteV2::DeleteExtra(_) => {
            return Some(same);
        }
    };
    let (about, fields) = (same.about, fields.ok()?);
    Some(Asked {
        name,
        about,
        fields,
    })
}

/// The class that the request names.
fn class(operation: &Operation) -> Option<ClassId> {
    match operation {
        Operation::Read(Read::Assignments { class })
        | Operation::ReadV2(Read::Assignments { class }) => class.clone(),
        Operation::Save {
            write: Write::CreateAssignment(new),
            ..
        } => Some(new.class.clone()),
        Operation::SaveV2 {
            write: class_app_v2::Write::ScheduleAssignment(new),
            ..
        } => Some(new.class.clone()),
        Operation::Read(_)
        | Operation::ReadV2(_)
        | Operation::Save { .. }
        | Operation::SaveV2 { .. }
        | Operation::ReadApp { .. }
        | Operation::SaveApp { .. } => None,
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
