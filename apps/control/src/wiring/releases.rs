//! Reads the owner's releases from a folder on our server (spec 05, "Where a release comes from").

use super::Ports;
use super::package::AppPackage;
use crate::manage::wishes::place::KnownNames;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::Label;
use yours_core::formats::check::Check;
use yours_core::formats::release::{
    AppSource, AssetPath, Catalog, ContractName, LabelRename, Release, ReleaseError as Refused,
};
use yours_core::ids::{Hash, ReleaseId};
use yours_core::ports::live::ReleaseState;
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_core::serves::World;

/// We read no more of a file than this. The source of an app is read piece by piece, whatever its size is.
pub const MOST_BYTES: u64 = 1024 * 1024;

/// The most letters of a name in the source that an error shows.
const MOST_NAME: usize = 240;

const MANIFEST: &str = "release.json";

const CLASS_APP: &str = "class-app";

/// A data contract of the class app that our data service speaks.
struct Contract {
    version: u64,
    operations: &'static str,
    schema: &'static str,
}

const OURS: [Contract; 2] = [
    Contract {
        version: 1,
        operations: include_str!("../../../../contracts/class-app-v1/operations.json"),
        schema: include_str!("../../../../contracts/class-app-v1/schema.json"),
    },
    Contract {
        version: 2,
        operations: include_str!("../../../../guests/class-app-v2/stub/operations-v2.json"),
        schema: include_str!("../../../../guests/class-app-v2/stub/schema-v2.json"),
    },
];

/// What our app calls things before any wish.
const NAMES: &str = include_str!("../../../../contracts/check/app-names.json");
/// More texts of our app that somebody can point at. **They are not in that file, because it is part of the questions to the AI,**
/// and each stored answer belongs to a question to the letter. Both releases have them word for word.
const ONLY_TO_POINT_AT: [&str; 4] = [
    "Assignments to view",
    "Messages to read",
    "Status",
    "Your classes",
];

/// Each release has a folder in it, and that one's name is the SHA-256 of the `release.json` inside. It is
/// read again each time. An error names the rule and the file or field, and shows no content.
pub struct ReleaseFolder {
    pub(super) folder: PathBuf,
    package: Option<Arc<AppPackage>>,
}

impl ReleaseFolder {
    /// The releases of the class app.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            package: None,
        }
    }

    /// The releases of this app instead. Each has one of the contracts of the package. `None`: still those of the class
    /// app.
    pub fn of(self, package: Option<Arc<AppPackage>>) -> Self {
        Self { package, ..self }
    }
}

impl Releases for ReleaseFolder {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        let (releases, id, package) = (self.folder.clone(), id.clone(), self.package.clone());
        Box::pin(async move {
            // It hashes a whole app, and people use the same threads.
            let reading = tokio::task::spawn_blocking(move || {
                Found::new(&releases, &id)?.read(package.as_deref())
            });
            let read = reading.await;
            read.unwrap_or_else(|error| Err(failed("the reading", &error)))
        })
    }
}

pub(super) fn damaged(why: impl Into<String>) -> ReleaseError {
    ReleaseError::Damaged { why: why.into() }
}

pub(super) fn failed(what: &str, error: &dyn std::error::Error) -> ReleaseError {
    let why = format!("{what}: {error}");
    ReleaseError::Failed { why }
}

/// Only where it is wrong. What the parser says about it can have a part of the content.
fn not_the_format(what: &str, error: &serde_json::Error) -> ReleaseError {
    let (line, column) = (error.line(), error.column());
    damaged(format!(
        "{what} does not follow its format, at line {line}, column {column}"
    ))
}

/// The one folder that has the release.
struct Found {
    folder: PathBuf,
    manifest: Vec<u8>,
}

impl Found {
    fn new(releases: &Path, id: &ReleaseId) -> Result<Self, ReleaseError> {
        let not_now = |error: io::Error| failed("the folder of the releases", &error);
        let mut found = None;
        // It may be the one, so nobody can say that the release is missing.
        let mut unreadable = None;
        for entry in fs::read_dir(releases).map_err(not_now)? {
            let folder = entry.map_err(not_now)?.path();
            let (its, manifest) = match manifest(&folder) {
                Ok(Some(read)) => read,
                Ok(None) => continue,
                Err(why) => {
                    // To try again is better than to give up.
                    if !matches!(unreadable, Some(ReleaseError::Failed { .. })) {
                        unreadable = Some(why);
                    }
                    continue;
                }
            };
            if its == *id && found.replace(Self { folder, manifest }).is_some() {
                return Err(damaged(format!("two folders have {id}")));
            }
        }
        found.ok_or(unreadable.unwrap_or(ReleaseError::Missing))
    }

    fn read(&self, package: Option<&AppPackage>) -> Result<NewRelease, ReleaseError> {
        let name = Hash::of(&self.manifest).to_string();
        if self.folder.file_name() != Some(name.as_ref()) {
            return Err(damaged(format!(
                "the name of its folder is not the SHA-256 of its {MANIFEST}"
            )));
        }
        let text = std::str::from_utf8(&self.manifest);
        let text = text.map_err(|_| damaged(format!("{MANIFEST} is not UTF-8")))?;
        // The contract of a package says itself what has another name. So a release of one can't say it, and is refused.
        let catalogs = match package {
            Some(_) => Vec::new(),
            None => catalogs()?,
        };
        let release = Release::read(text, &catalogs).map_err(|error| match error {
            Refused::NotReadable(error) => not_the_format(MANIFEST, &error),
            Refused::Rename { .. } | Refused::Label { .. } => damaged(error.to_string()),
        })?;
        fits_together(&release)?;
        self.has_our_contract(&release, package)?;
        if let AppSource::Source { path, sha256 } = &release.app {
            self.has_app(path, sha256)?;
        }
        for one in release.migrations.as_slice() {
            self.file(&one.path, &one.sha256)?;
        }
        let checks = release.owner_checks.as_slice().iter().map(|one| {
            let text = self.file(&one.path, &one.sha256)?;
            serde_json::from_slice::<Check>(&text)
                .map_err(|error| not_the_format(one.path.as_str(), &error))
        });
        let checks = checks.collect::<Result<Vec<_>, _>>()?;
        // A list that can't be used is refused here, before anything begins.
        let label_renames = release
            .label_renames(
                &our_labels(
                    package.map_or(NAMES, |its| its.names_before(release.data_contract.version)),
                )?,
                &checks,
            )
            .map_err(|error| damaged(error.to_string()))?
            .to_vec();
        let renames = match package {
            Some(package) => package.renames_to(release.data_contract.version),
            None => {
                let renames = Vec::from(release.operation_renames).into_iter();
                Ok(renames.map(Into::into).collect())
            }
        };
        Ok(NewRelease {
            owner_checks: checks,
            id: release.id,
            previous: release.previous,
            app: release.app,
            migrations: release.migrations.into(),
            contract: release.data_contract.version,
            keeps: release.data_contract.keeps.into(),
            renames: renames.map_err(|error| failed("the names in the contracts", &error))?,
            label_renames,
            endless_pages: [].into(),
        })
    }

    fn has_our_contract(
        &self,
        release: &Release,
        package: Option<&AppPackage>,
    ) -> Result<(), ReleaseError> {
        let contract = &release.data_contract;
        let version = u64::from(contract.version);
        let app = package.map_or(CLASS_APP, |package| package.contracts.first().app.as_str());
        if contract.name.as_str() != app {
            return Err(damaged(format!("it is not a release of {app}")));
        }
        let schema = match package {
            Some(package) => {
                let ours = package.contracts.numbered(contract.version);
                ours.map(|ours| ours.text())
            }
            None => {
                let ours = OURS.iter().find(|ours| ours.version == version);
                ours.map(|ours| ours.schema)
            }
        };
        let schema =
            schema.ok_or_else(|| damaged(format!("we have no data contract {version}")))?;
        let path = &contract.schema.path;
        if self.file(path, &contract.schema.sha256)? != schema.as_bytes() {
            return Err(damaged(format!(
                "{path} is not our schema of data contract {version}"
            )));
        }
        Ok(())
    }

    /// The app can be large, so it is never in the memory as a whole.
    fn has_app(&self, path: &AssetPath, sha256: &Hash) -> Result<(), ReleaseError> {
        let mut file = self.open(path)?;
        let (mut hasher, mut part) = (Sha256::new(), vec![0; 64 * 1024]);
        loop {
            let read = file.read(&mut part);
            let read = read.map_err(|error| failed(path.as_str(), &error))?;
            match part.get(..read) {
                Some(bytes) if read > 0 => hasher.update(bytes),
                _ => break,
            }
        }
        let hash = hasher.finalize();
        let hash: Vec<_> = hash.iter().map(|byte| format!("{byte:02x}")).collect();
        is_named(path, hash.concat() == sha256.as_str())?;
        file.rewind()
            .map_err(|error| failed(path.as_str(), &error))?;
        has_our_line_ends(path, file)
    }

    /// The whole file, if it is the one that the manifest names.
    fn file(&self, path: &AssetPath, sha256: &Hash) -> Result<Vec<u8>, ReleaseError> {
        let bytes = whole(self.open(path)?, path.as_str())?;
        is_named(path, Hash::of(&bytes) == *sha256)?;
        Ok(bytes)
    }

    fn open(&self, path: &AssetPath) -> Result<File, ReleaseError> {
        let file = open(&self.folder, path.as_str())?;
        file.ok_or_else(|| damaged(format!("{path} is not there")))
    }
}

/// A change of a wish is text with LF, so it fits only into files that are written like that. `app` is the tar
/// with the source.
fn has_our_line_ends(app: &AssetPath, file: File) -> Result<(), ReleaseError> {
    let trouble = |error: io::Error| match error.raw_os_error() {
        Some(_) => failed(app.as_str(), &error),
        None => damaged(format!("{app} is not a whole tar with files in it")),
    };
    let mut archive = tar::Archive::new(BufReader::new(file));
    let mut has_files = false;
    for entry in archive.entries().map_err(trouble)? {
        let mut entry = entry.map_err(trouble)?;
        has_files |= entry.header().entry_type().is_file();
        let ends = LineEnds::of(&mut entry).map_err(trouble)?;
        if let Some(wrong) = ends.wrong() {
            let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
            let name: String = name.escape_debug().take(MOST_NAME).collect();
            return Err(damaged(format!("{app}: {name} {wrong}")));
        }
    }
    if has_files {
        Ok(())
    } else {
        Err(trouble(ErrorKind::InvalidData.into()))
    }
}

/// What a file has. One with a zero byte is no text, as git sees it, whatever its letters are.
#[derive(Default)]
struct LineEnds {
    has_zero: bool,
    has_cr: bool,
    last: Option<u8>,
}

impl LineEnds {
    fn of(file: &mut impl Read) -> io::Result<Self> {
        let (mut found, mut part) = (Self::default(), vec![0; 64 * 1024]);
        loop {
            let read = file.read(&mut part)?;
            let bytes = part.get(..read).unwrap_or_default();
            let Some(last) = bytes.last() else {
                return Ok(found);
            };
            found.has_zero |= bytes.contains(&0);
            found.has_cr |= bytes.contains(&b'\r');
            found.last = Some(*last);
        }
    }

    fn wrong(&self) -> Option<&'static str> {
        if self.has_zero {
            None
        } else if self.has_cr {
            Some("has a CR, and a text file of an app has LF only")
        } else if self.last.is_some_and(|last| last != b'\n') {
            Some("has no line end at its end")
        } else {
            None
        }
    }
}

fn is_named(path: &AssetPath, is_it: bool) -> Result<(), ReleaseError> {
    is_it.then_some(()).ok_or_else(|| {
        damaged(format!(
            "{path} does not have the hash that {MANIFEST} says"
        ))
    })
}

/// The ID in the manifest of this folder, and the manifest. `None`: this is no folder of a release.
fn manifest(folder: &Path) -> Result<Option<(ReleaseId, Vec<u8>)>, ReleaseError> {
    #[derive(serde::Deserialize)]
    struct OnlyId {
        id: ReleaseId,
    }
    let what = "a folder of the releases";
    match fs::symlink_metadata(folder) {
        Ok(entry) if entry.is_symlink() => return Err(damaged(format!("{what} is a link"))),
        Ok(entry) if !entry.is_dir() => return Ok(None),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(what, &error)),
    }
    let Some(file) = open(folder, MANIFEST)? else {
        return Ok(None);
    };
    let text = whole(file, MANIFEST)?;
    let only: OnlyId =
        serde_json::from_slice(&text).map_err(|error| not_the_format(MANIFEST, &error))?;
    Ok(Some((only.id, text)))
}

/// An ordinary file. Nothing on the way to it is a link either, so it is in the folder. `None`: it is not
/// there.
pub(super) fn open(folder: &Path, path: &str) -> Result<Option<File>, ReleaseError> {
    let mut place = folder.to_owned();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        place.push(part);
        let entry = match fs::symlink_metadata(&place) {
            Ok(entry) => entry,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed(path, &error)),
        };
        let is_last = parts.peek().is_none();
        if !(entry.is_file() && is_last || entry.is_dir() && !is_last) {
            return Err(damaged(format!(
                "{path} is not an ordinary file, or a link leads to it"
            )));
        }
    }
    let file = File::open(&place).map_err(|error| failed(path, &error))?;
    Ok(Some(file))
}

pub(super) fn whole(file: File, path: &str) -> Result<Vec<u8>, ReleaseError> {
    let mut bytes = Vec::new();
    // One more, to see that there is more.
    let read = file.take(MOST_BYTES + 1).read_to_end(&mut bytes);
    let read = read.map_err(|error| failed(path, &error))?;
    if read as u64 > MOST_BYTES {
        return Err(damaged(format!("{path} has over {MOST_BYTES} bytes")));
    }
    Ok(bytes)
}

fn catalogs() -> Result<Vec<Catalog>, ReleaseError> {
    let all = OURS.iter().map(|ours| {
        let what = format!("our data contract {}", ours.version);
        let name = ContractName::new(format!("{CLASS_APP}-v{}", ours.version));
        let name = name.map_err(|error| failed(&what, &error))?;
        let catalog = Catalog::parse(name, ours.operations, ours.schema);
        catalog.map_err(|error| failed(&what, &error))
    });
    all.collect()
}

fn our_labels(names: &str) -> Result<BTreeSet<Label>, ReleaseError> {
    #[derive(serde::Deserialize)]
    struct Names {
        labels: BTreeSet<Label>,
    }
    let names = serde_json::from_str(names);
    let Names { labels } = names.map_err(|error| failed("the names of our app", &error))?;
    Ok(labels)
}

/// What the app says today, for somebody who points at a place in it: the names of its links, headings and labels, with the
/// renames of the live release.
pub(super) struct NamesOfToday {
    releases: Arc<dyn Releases>,
    release: Arc<dyn ReleaseState>,
    package: Option<Arc<AppPackage>>,
}

impl NamesOfToday {
    pub fn new(ports: &Ports, package: Option<Arc<AppPackage>>) -> Self {
        Self {
            releases: ports.releases.clone(),
            release: ports.release.clone(),
            package,
        }
    }
}

impl KnownNames for NamesOfToday {
    fn today(&self) -> Answer<'_, BTreeSet<String>, ReleaseError> {
        Box::pin(async move {
            let live = self.release.live(&World::Live).await;
            let live = live.map_err(|error| failed("the live release", &error))?;
            let (contract, renames) = match self.releases.release(&live.release).await {
                Ok(release) => (Some(release.contract), release.label_renames),
                // The first release can come from the settings, and nobody has written it down then.
                Err(ReleaseError::Missing) => (None, vec![]),
                Err(error) => return Err(error),
            };
            let names = match self.package.as_deref() {
                Some(package) => all_names(package.names_of(contract))?,
                None => {
                    let mut names = all_names(NAMES)?;
                    names.extend(ONLY_TO_POINT_AT.map(str::to_owned));
                    names
                }
            };
            Ok(names_today(&names, &renames))
        })
    }
}

fn names_today(names: &BTreeSet<String>, renames: &[LabelRename]) -> BTreeSet<String> {
    let today = names.iter().map(|name| {
        let renamed = renames.iter().find(|one| one.from.as_str() == name);
        renamed
            .map_or(name.as_str(), |one| one.to.as_str())
            .to_owned()
    });
    today.collect()
}

fn all_names(names: &str) -> Result<BTreeSet<String>, ReleaseError> {
    #[derive(serde::Deserialize)]
    struct Names {
        links: Vec<String>,
        headings: Vec<String>,
        labels: Vec<String>,
    }
    let names = serde_json::from_str(names);
    let Names {
        links,
        headings,
        labels,
    } = names.map_err(|error| failed("the names of our app", &error))?;
    Ok(links.into_iter().chain(headings).chain(labels).collect())
}

/// The rules of `contracts/release/README.md` that look at more than one field. Those of the renames are
/// in `Release::read` and `Release::label_renames`.
fn fits_together(release: &Release) -> Result<(), ReleaseError> {
    let migrations = release.migrations.as_slice().iter();
    let checks = release.owner_checks.as_slice().iter();
    let version = release.data_contract.version;
    let keeps = release.data_contract.keeps.as_slice().iter();
    let rules = [
        (
            release.previous.as_ref() != Some(&release.id),
            "previous is the release itself",
        ),
        (
            all_differ(migrations.clone().map(|one| &one.id)),
            "two migrations have the same id",
        ),
        (
            all_differ(migrations.map(|one| &one.path)),
            "two migrations have the same path",
        ),
        (
            all_differ(checks.map(|one| &one.path)),
            "two owner_checks have the same path",
        ),
        (all_differ(keeps.clone()), "keeps has a contract twice"),
        (
            keeps.clone().all(|kept| *kept < version),
            "keeps has a contract that is not older",
        ),
    ];
    match rules.iter().find(|(holds, _)| !holds) {
        Some((_, why)) => Err(damaged(format!("{MANIFEST}: {why}"))),
        None => Ok(()),
    }
}

fn all_differ<T: Ord>(all: impl IntoIterator<Item = T>) -> bool {
    let mut seen = BTreeSet::new();
    all.into_iter().all(|one| seen.insert(one))
}
