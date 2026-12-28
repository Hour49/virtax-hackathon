//! What the owner hands in for a new release (`contracts/release`).

use super::check::{Check, not_null};
use super::{FormatOne, Label};
use crate::app::AppWord;
use crate::ids::{Hash, PersonId, ReleaseId};
use crate::text::{Few, checked_number, checked_text};
use crate::time::TextTime;
use serde::de::{Error as _, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

checked_text! {
    /// A file of the release.
    AssetPath, "asset path", |text| {
        if text.len() > 240 {
            return false;
        }
        let Some((folder, name)) = text.split_once('/') else {
            let name = text.rsplit_once('.').map_or(text, |(name, _)| name);
            return name.chars().all(plain) && is_file(text);
        };
        !folder.is_empty()
            && folder.chars().all(plain)
            && name.split('/').all(|part| {
                !part.is_empty() && part.chars().all(|c| plain(c) || c == '.')
                    && !part.chars().all(|c| c == '.')
            })
            && is_file(name)
    };
    /// A container image, fixed by its digest.
    ImageRef, "image", |text| {
        text.len() <= 512
            && text.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && text.split_once("@sha256:").is_some_and(|(name, digest)| {
                Hash::new(digest).is_ok()
                    && name.chars().all(|c| {
                        c.is_ascii_lowercase()
                            || c.is_ascii_digit()
                            || matches!(c, '.' | '/' | ':' | '_' | '-')
                    })
            })
    };
    MigrationId, "migration ID", |text| PersonId::new(text).is_ok();
    /// Which set of privacy rules a release uses.
    PolicyRevision, "policy revision", |text| PersonId::new(text).is_ok();
    /// A version of the data contract of an app, such as `class-app-v2`.
    ContractName, "contract name", |text| {
        text.rsplit_once("-v").is_some_and(|(app, number)| {
            AppWord::new(app).is_ok()
                && number.starts_with(|c: char| matches!(c, '1'..='9'))
                && number.parse::<u16>().is_ok()
        })
    };
    /// A field of a request, such as `about_pupil`.
    FieldName, "field name", |text| {
        text.len() <= 64
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    /// A data operation, such as `assignments.list`.
    OperationName, "operation name", |text| {
        text.len() <= 64
            && text.split_once('.').is_some_and(|(thing, verb)| {
                [thing, verb].iter().all(|part| {
                    part.starts_with(|c: char| c.is_ascii_lowercase())
                        && part
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                })
            })
    };
}

checked_number! {
    /// The version number of a data contract.
    ContractVersion, u16, 1..=1000;
}

fn plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
}

/// Ends in a short file type.
fn is_file(text: &str) -> bool {
    text.rsplit_once('.').is_some_and(|(name, kind)| {
        name.starts_with(plain)
            && !kind.is_empty()
            && kind
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub version: FormatOne,
    pub id: ReleaseId,
    pub previous: Option<ReleaseId>,
    pub app: AppSource,
    /// The database changes, in order.
    pub migrations: Few<Migration, 0, 100>,
    pub data_contract: DataContract,
    pub policy_revision: PolicyRevision,
    pub owner_checks: Few<Asset, 1, 100>,
    pub operation_renames: Few<Rename, 0, 100>,
    /// `None`, and never an empty list. So there is one way to write a release without one, and its hash stays.
    /// Only `Release::label_renames` hands them out.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    label_renames: Option<Few<LabelRename, 1, 100>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AppSource {
    Source { path: AssetPath, sha256: Hash },
    Image { reference: ImageRef },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Migration {
    pub id: MigrationId,
    pub path: AssetPath,
    pub sha256: Hash,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub path: AssetPath,
    pub sha256: Hash,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataContract {
    pub name: AppWord,
    pub version: ContractVersion,
    pub schema: Asset,
    /// Older contracts that old versions of the app may still use.
    pub keeps: Few<ContractVersion, 0, 20>,
}

/// An operation that has a new name in the new contract, or new names for its fields. Then the operation
/// itself may keep its name. A person has read each one, with its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub from_contract: ContractName,
    pub to_contract: ContractName,
    pub from: OperationName,
    pub to: OperationName,
    pub kind: OperationKind,
    /// From the old name to the new one. The value is the same.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renamed_fields: BTreeMap<FieldName, FieldName>,
    /// Fields that the old contract does not have, each with the value that means "as before". Any other
    /// value is a difference.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub new_fields: BTreeMap<FieldName, Value>,
    pub reviewed_by: PersonId,
    pub reviewed_at: TextTime,
}

/// What a `Rename` says, for the comparison. In an app package the contract says it itself (`was`), and nobody writes it
/// into the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenamedOperation {
    pub from_contract: ContractName,
    pub to_contract: ContractName,
    pub from: OperationName,
    pub to: OperationName,
    pub kind: OperationKind,
    /// As in `Rename`, and so are the new fields.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renamed_fields: BTreeMap<FieldName, FieldName>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub new_fields: BTreeMap<FieldName, Value>,
}

impl From<Rename> for RenamedOperation {
    fn from(rename: Rename) -> Self {
        Self {
            from_contract: rename.from_contract,
            to_contract: rename.to_contract,
            from: rename.from,
            to: rename.to,
            kind: rename.kind,
            renamed_fields: rename.renamed_fields,
            new_fields: rename.new_fields,
        }
    }
}

/// A label that has another text than in the release before, such as the name of a field or the caption of a
/// button. A person has read each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelRename {
    pub from: Label,
    pub to: Label,
    pub reviewed_by: PersonId,
    pub reviewed_at: TextTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Read,
    Write,
}

/// The operations of one contract, from its `operations.json`, and their fields, from its `schema.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    contract: ContractName,
    operations: BTreeMap<OperationName, Operation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Operation {
    kind: OperationKind,
    fields: BTreeSet<FieldName>,
}

/// What we read of the schema of one request. Its headers are not here, because they say nothing about the
/// content.
#[derive(Deserialize)]
struct Request {
    properties: Parts,
}

#[derive(Deserialize)]
struct Parts {
    parameters: Part,
    query: Part,
    body: Part,
}

/// Anything else is an error, or a field could be missed.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Part {
    Null,
    Object {
        properties: BTreeMap<FieldName, IgnoredAny>,
    },
}

impl Request {
    fn fields(self) -> BTreeSet<FieldName> {
        let Parts {
            parameters,
            query,
            body,
        } = self.properties;
        let parts = [parameters, query, body].into_iter();
        let fields = parts.flat_map(|part| match part {
            Part::Null => BTreeMap::new(),
            Part::Object { properties } => properties,
        });
        fields.map(|(name, _)| name).collect()
    }
}

impl Catalog {
    /// An operation without a request in the schema is an error.
    pub fn parse(
        contract: ContractName,
        operations: &str,
        schema: &str,
    ) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Line {
            operation: OperationName,
            kind: OperationKind,
        }
        #[derive(Deserialize)]
        struct Schema {
            #[serde(rename = "$defs")]
            all: BTreeMap<String, Value>,
        }
        let lines: Vec<Line> = serde_json::from_str(operations)?;
        let mut schema: Schema = serde_json::from_str(schema)?;
        let operations = lines.into_iter().map(|Line { operation, kind }| {
            let request = schema.all.remove(&format!("{operation}.request"));
            let request = request.ok_or_else(|| {
                serde_json::Error::custom(format!("the schema has no request of {operation}"))
            })?;
            let fields = serde_json::from_value::<Request>(request)?.fields();
            Ok((operation, Operation { kind, fields }))
        });
        let operations = operations.collect::<Result<_, serde_json::Error>>()?;
        Ok(Self {
            contract,
            operations,
        })
    }

    /// What a request of this operation can hold: in its address, its query and its body. `None`: there is
    /// no such operation.
    pub fn fields(&self, operation: &OperationName) -> Option<BTreeSet<FieldName>> {
        self.operations.get(operation).map(|one| one.fields.clone())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    #[error("the release is not readable: {0}")]
    NotReadable(#[from] serde_json::Error),
    #[error("the rename of {from} to {to}: {why}")]
    Rename {
        from: OperationName,
        to: OperationName,
        why: RenameError,
    },
    /// The owner reads this.
    #[error("the label \"{from}\" is now \"{to}\", {why}")]
    Label {
        from: Label,
        to: Label,
        why: LabelError,
    },
}

/// Why a renamed label can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LabelError {
    #[error("and another entry has one of these two texts")]
    TextTwice,
    #[error("but the app before has no label with the old text")]
    UnknownLabel,
    #[error("and the app has that label already")]
    NotNew,
    /// The owner's checks pass on the new app, so the label is still there.
    #[error("but a check of the owner still looks for a label with the old text")]
    StillLookedFor,
    /// A wrong word in the new text would show only in the wishes, and look like their fault.
    #[error("but no check of the owner needs a label with the new text")]
    NotLookedFor,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenameError {
    #[error("it does not lead from an older contract to the one of the release")]
    OtherContract,
    #[error("we don't have the operations of its contracts")]
    UnknownContract,
    #[error("its contract has no such operation")]
    UnknownOperation,
    #[error("the operations are not both of the kind that it says")]
    OtherKind,
    #[error("another rename has the same operation")]
    OperationTwice,
    #[error("two fields get the same name")]
    FieldTwice,
    /// The old request does not have what gets another name, or the new one does not have what it becomes.
    #[error("the request of its operation has no field {0}")]
    UnknownField(FieldName),
    /// So the entry would say what it means when it is left out, and it can't be.
    #[error("the field {0} is called new, and the old request has it")]
    NotNew(FieldName),
}

impl Release {
    /// The only way to read a release that is used. `known` are the operations of our contracts. The other
    /// rules that look at more than one field (`contracts/release/README.md`) are not checked here.
    pub fn read(text: &str, known: &[Catalog]) -> Result<Self, ReleaseError> {
        let release: Self = serde_json::from_str(text)?;
        let mut seen = BTreeSet::new();
        for rename in release.operation_renames.as_slice() {
            let ends = [
                (&rename.from_contract, &rename.from),
                (&rename.to_contract, &rename.to),
            ];
            let checked = rename.check(release.data_contract.version, known);
            let checked = checked.and_then(|()| {
                let is_new = ends.map(|end| seen.insert(end)) == [true, true];
                is_new.then_some(()).ok_or(RenameError::OperationTwice)
            });
            checked.map_err(|why| ReleaseError::Rename {
                from: rename.from.clone(),
                to: rename.to.clone(),
                why,
            })?;
        }
        Ok(release)
    }
}

impl Release {
    /// The labels that have another text now, if all of them can be used. There is no other way to them.
    ///
    /// `app` are the labels of the app in the release before (`contracts/check/app-names.json`), and
    /// `owner_checks` are the documents that this manifest names.
    pub fn label_renames(
        &self,
        app: &BTreeSet<Label>,
        owner_checks: &[Check],
    ) -> Result<&[LabelRename], ReleaseError> {
        let Some(renames) = &self.label_renames else {
            return Ok(&[]);
        };
        // The walk over the labels can change them, so it gets a copy.
        let mut checks = owner_checks.to_vec();
        let looked_for = checks.iter_mut().flat_map(Check::labels_looked_for);
        let looked_for: BTreeSet<&Label> = looked_for.map(|label| &*label).collect();
        let mut texts = BTreeSet::new();
        for LabelRename { from, to, .. } in renames.as_slice() {
            let why = if !app.contains(from) {
                LabelError::UnknownLabel
            } else if app.contains(to) {
                LabelError::NotNew
            } else if !(texts.insert(from) && texts.insert(to)) {
                // A text on both sides was found above: the app has every old one, and no new one.
                LabelError::TextTwice
            } else if looked_for.contains(from) {
                LabelError::StillLookedFor
            } else if !looked_for.contains(to) {
                LabelError::NotLookedFor
            } else {
                continue;
            };
            let (from, to) = (from.clone(), to.clone());
            return Err(ReleaseError::Label { from, to, why });
        }
        Ok(renames.as_slice())
    }
}

impl Rename {
    fn check(&self, version: ContractVersion, known: &[Catalog]) -> Result<(), RenameError> {
        let version = u64::from(version);
        let is_older = self.from_contract.number() < version;
        if !is_older || self.to_contract.number() != version {
            return Err(RenameError::OtherContract);
        }
        let fields = |contract: &ContractName, name: &OperationName| {
            let catalog = known.iter().find(|one| one.contract == *contract);
            let catalog = catalog.ok_or(RenameError::UnknownContract)?;
            let operation = catalog.operations.get(name);
            let operation = operation.ok_or(RenameError::UnknownOperation)?;
            if operation.kind == self.kind {
                Ok(&operation.fields)
            } else {
                Err(RenameError::OtherKind)
            }
        };
        let old = fields(&self.from_contract, &self.from)?;
        let new = fields(&self.to_contract, &self.to)?;
        let mut names = BTreeSet::new();
        let mut in_new = self.renamed_fields.values().chain(self.new_fields.keys());
        let differ = in_new.all(|name| names.insert(name));
        // An old field that is not renamed keeps its name.
        let kept = |name| old.contains(name) && !self.renamed_fields.contains_key(name);
        if !differ || self.renamed_fields.values().any(kept) {
            return Err(RenameError::FieldTwice);
        }
        let unknown_old = self.renamed_fields.keys().find(|name| !old.contains(*name));
        let unknown_new = names.into_iter().find(|name| !new.contains(*name));
        if let Some(name) = unknown_old.or(unknown_new) {
            return Err(RenameError::UnknownField(name.clone()));
        }
        match self.new_fields.keys().find(|name| old.contains(*name)) {
            Some(name) => Err(RenameError::NotNew(name.clone())),
            None => Ok(()),
        }
    }
}

impl ContractName {
    /// 2 for `class-app-v2`. The name was checked when it was made.
    fn number(&self) -> u64 {
        let number = self.as_str().rsplit_once("-v");
        number
            .and_then(|(_, number)| number.parse().ok())
            .unwrap_or(0)
    }
}
