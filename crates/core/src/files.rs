//! The files of an app in memory: a change on them, and how the files of a version are made again from what the
//! ledger keeps. The machine of a version is never asked for them, because whoever made it decides what it says.

use crate::formats::change::{Block, Change, FilePath, MAX_CHANGE, SourceFile};
use crate::ids::{BuildHash, Hash, PointId, ReleaseId, VersionId};
use crate::ports::ledger::{Ledger, LedgerError};
use crate::serves::AppVersion;
use crate::text::Text;
use crate::version::Build;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The first block that does not fit. The text goes to the AI with its next try.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Block {block} ({file}): {why}")]
pub struct ApplyError {
    /// Its place in the blocks that `apply` got, from 1.
    pub block: usize,
    pub file: FilePath,
    pub why: Misfit,
}

/// `start` is the first line of the text to find that is not blank, trimmed and cut to 80 characters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Misfit {
    #[error("There is no such file. A new file is made with NEW.")]
    Missing,
    #[error("This file exists already. It is changed with FILE.")]
    Exists,
    /// Not the AI's fault, and no new try can repair it.
    #[error("This file is not UTF-8 text with LF line ends, so no block can change it.")]
    Source,
    #[error(
        "The lines from {start:?} on are not in the file. Copy whole lines as they are there. An \
         earlier block may have changed them."
    )]
    NoMatch { start: String },
    #[error(
        "The lines from {start:?} on fit in more than one place. Add lines before or after them \
         until they fit only one."
    )]
    Ambiguous { start: String },
}

/// Applies the blocks in order. `files` is the app before the change, each path once. Returns every
/// file that differs afterwards: whole, once, sorted by path. After an error there is no result, so
/// nothing can be written by mistake.
pub fn apply(files: &[SourceFile], blocks: &[Block]) -> Result<Vec<SourceFile>, ApplyError> {
    let before: BTreeMap<_, _> = files
        .iter()
        .map(|file| (&file.path, Cow::from(&file.content)))
        .collect();
    let mut after = before.clone();
    for (number, block) in (1..).zip(blocks) {
        let (Block::Edit { file, .. } | Block::New { file, .. }) = block;
        let result = match (block, after.get(file)) {
            (Block::Edit { find, replace, .. }, Some(content)) => edit(content, find, replace),
            (Block::Edit { .. }, None) => Err(Misfit::Missing),
            (Block::New { content, .. }, None) => Ok(content.clone()),
            (Block::New { .. }, Some(_)) => Err(Misfit::Exists),
        };
        let content = result.map_err(|why| ApplyError {
            block: number,
            file: file.clone(),
            why,
        })?;
        after.insert(file, content.into_bytes().into());
    }
    after.retain(|path, content| before.get(path) != Some(content));
    let changed = after.into_iter().map(|(path, content)| SourceFile {
        path: path.clone(),
        content: content.into_owned(),
    });
    Ok(changed.collect())
}

/// What counts when two lines are compared, from strict to loose.
const LEVELS: [fn(&str) -> &str; 3] = [
    |line| line,
    |line| line.trim_end_matches([' ', '\t', '\n']),
    |line| line.trim_matches([' ', '\t', '\n']),
];

/// Replaces the one place that fits. A looser level is tried only if nothing fits at the one before.
fn edit(content: &[u8], find: &Text<MAX_CHANGE>, replace: &str) -> Result<String, Misfit> {
    let text = str::from_utf8(content)
        .ok()
        .filter(|text| !text.contains(['\r', '\0']))
        .filter(|text| text.is_empty() || text.ends_with('\n'))
        .ok_or(Misfit::Source)?;
    let find = find.as_str();
    let start = find.lines().map(str::trim).find(|line| !line.is_empty());
    let start = quote(start.unwrap_or_default());
    let lines = || text.split_inclusive('\n');
    for level in LEVELS {
        let have: Vec<&str> = lines().map(level).collect();
        let want: Vec<&str> = find.split_inclusive('\n').map(level).collect();
        // `windows` needs at least one line, and a `Text` is never empty.
        let mut places = (0..)
            .zip(have.windows(want.len()))
            .filter(|(_, place)| *place == want);
        match (places.next(), places.next()) {
            (None, _) => {}
            (Some((before, _)), None) => {
                let after = lines().skip(before + want.len());
                return Ok(lines().take(before).chain([replace]).chain(after).collect());
            }
            (Some(_), Some(_)) => return Err(Misfit::Ambiguous { start }),
        }
    }
    Err(Misfit::NoMatch { start })
}

/// What the files of an app are made of, from the ledger.
#[derive(Debug, Clone, PartialEq)]
pub struct MadeOf {
    /// The clean point of the main app of its release. Only a fresh machine from here is asked for files: no
    /// person has ever used it, and only the owner's code ran in it.
    pub main: PointId,
    /// From the one on the main app up to the version itself. Empty: it is the main app.
    pub builds: Vec<Build>,
}

impl MadeOf {
    /// The clean point of the app itself, so of the same build as its files.
    #[must_use]
    pub fn point(&self) -> &PointId {
        let itself = self.builds.last();
        itself.map_or(&self.main, |build| &build.clean_point)
    }

    /// Every file that a build on the way names. All others are as in the main app.
    #[must_use]
    pub fn named(&self) -> BTreeSet<FilePath> {
        let files = self.builds.iter().flat_map(|build| build.files.keys());
        files.cloned().collect()
    }
}

/// Why the ledger does not say what an app is made of.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoWay {
    /// No row, no build, or one for another release.
    #[error("the version {0} has no build for this release")]
    NotBuilt(VersionId),
    #[error("the release {0} has no clean point")]
    NoBase(ReleaseId),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
}

/// The way from the main app of this release to this version. It asks nobody but the ledger. If versions are built
/// on each other in a circle, the ledger is `Damaged`.
pub async fn made_of(
    ledger: &dyn Ledger,
    app: &AppVersion,
    release: &ReleaseId,
) -> Result<MadeOf, NoWay> {
    let mut seen = BTreeSet::new();
    let mut builds = Vec::new();
    let mut next = app.clone();
    while let AppVersion::Wish(id) = next {
        if !seen.insert(id.clone()) {
            let why = format!("the version {id} is built on itself");
            return Err(LedgerError::Damaged { why }.into());
        }
        let row = ledger.version(&id).await?;
        let its = row.and_then(|row| Some((row.parent, row.build?)));
        let its = its.filter(|(_, build)| build.release == *release);
        let (parent, build) = its.ok_or(NoWay::NotBuilt(id))?;
        builds.push(build);
        next = parent;
    }
    builds.reverse();
    let base = ledger.base(release).await?;
    let base = base.ok_or_else(|| NoWay::NoBase(release.clone()))?;
    Ok(MadeOf {
        main: base.point,
        builds,
    })
}

/// Every file of the app, sorted by path: those of the main app, and then the change of each build on the way.
/// `main` is what the machine from `MadeOf::main` says. Each build has to make exactly the files that it names.
pub fn files_of(main: Vec<SourceFile>, builds: &[Build]) -> Result<Vec<SourceFile>, NotAsBuilt> {
    let mut files = main;
    for build in builds {
        let changed = changed_by(&files, &build.change, &build.files);
        let changed = changed.map_err(|why| NotAsBuilt {
            build: build.hash.clone(),
            why,
        })?;
        files.retain(|file| !build.files.contains_key(&file.path));
        files.extend(changed);
    }
    files.sort_by(|one, other| one.path.cmp(&other.path));
    Ok(files)
}

/// Every file that this change makes or changes, whole. They have to be exactly the ones in `built`.
pub fn changed_by(
    files: &[SourceFile],
    change: &Change,
    built: &BTreeMap<FilePath, Hash>,
) -> Result<Vec<SourceFile>, Differs> {
    let changed = apply(files, change.as_slice()).map_err(Differs::Misfit)?;
    let made = changed.iter();
    let made = made.map(|file| (file.path.clone(), Hash::of(&file.content)));
    let made: BTreeMap<_, _> = made.collect();
    let mut names = made.keys().chain(built.keys());
    match names.find(|name| made.get(*name) != built.get(*name)) {
        Some(other) => Err(Differs::OtherFile(other.clone())),
        None => Ok(changed),
    }
}

/// What a fresh machine of the main app has to get to run this app with a change on top: every file that a build on the
/// way names or that the change makes, whole and as it is at the end. Each path once, sorted by path. `app` has all files
/// of the app, `named` is `MadeOf::named` of it, and `changed` is what the change makes of it.
pub fn on_the_main_app(
    app: &[SourceFile],
    named: &BTreeSet<FilePath>,
    changed: &[SourceFile],
) -> Vec<SourceFile> {
    let below = app.iter().filter(|file| named.contains(&file.path));
    // Of two files with one path the last one stays, so the change wins.
    let all = below.chain(changed).map(|file| (&file.path, file));
    let all: BTreeMap<_, _> = all.collect();
    all.into_values().cloned().collect()
}

/// A build that does not make the files that it names. That stays so: a build never changes. The text of this error
/// names the build and the file, and repeats no line of anybody's code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the build {} does not make its files again: {why}", .build.0)]
pub struct NotAsBuilt {
    pub build: BuildHash,
    pub why: Differs,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Differs {
    /// `ApplyError` has a text for the AI that wrote the block. It is not in this one.
    #[error("block {} does not fit {}", .0.block, .0.file)]
    Misfit(ApplyError),
    /// Another file, one too many, or one too few.
    #[error("{0} is another file")]
    OtherFile(FilePath),
}

/// What an error repeats of a text. A long line would flood the prompt.
pub fn quote(text: &str) -> String {
    text.chars().take(80).collect()
}
