//! What the owner hands in for a new release (`contracts/release`).

use super::FormatOne;
use crate::ids::{Hash, PersonId, ReleaseId};
use crate::text::{Few, checked_number, checked_text};
use crate::time::TextTime;
use serde::{Deserialize, Serialize};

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
    /// A version of the data contract, such as `class-app-v2`.
    ContractName, "contract name", |text| {
        text.strip_prefix("class-app-v").is_some_and(|number| {
            !number.starts_with('0') && number.parse::<u16>().is_ok_and(|n| n > 0)
        })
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
    pub name: AppName,
    pub version: ContractVersion,
    pub schema: Asset,
    /// Older contracts that old versions of the app may still use.
    pub keeps: Few<ContractVersion, 0, 20>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppName {
    #[serde(rename = "class-app")]
    ClassApp,
}

/// An operation that has a new name in the new contract. A person has read each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub from_contract: ContractName,
    pub to_contract: ContractName,
    pub from: OperationName,
    pub to: OperationName,
    pub kind: OperationKind,
    pub reviewed_by: PersonId,
    pub reviewed_at: TextTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Read,
    Write,
}
