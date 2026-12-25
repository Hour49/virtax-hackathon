//! The app that a change is made for: its clean point, its files, and an answer held against them.

use super::{NotUsable, Ports};
use crate::change::{apply, no_forbidden_call, parse};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::files::MadeOf;
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::ids::{Hash, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::platform::PlatformError;

/// Every file of an app with its text, in the order of the paths.
pub(super) type Files = BTreeMap<FilePath, String>;

/// What a wish is built on. It is looked up once, so that every try starts from the same app.
#[derive(Serialize, Deserialize)]
pub(super) struct App {
    pub release: ReleaseId,
    /// The clean point of the version without the wish. It only says which build of that one the files are from.
    pub parent: PointId,
    /// The database with the test school.
    pub school: PointId,
    pub files: Files,
    /// `None`: an older program wrote this row (`Job::start_of`).
    #[serde(default)]
    pub start: Option<Start>,
}

impl App {
    /// Has it every file that a build on the way names, as the last build that names it has made it? The files in a row of
    /// an older program can be what the machine of the wish below said, and that can be anything.
    pub(super) fn has_all_of(&self, made_of: &MadeOf) -> bool {
        let named = made_of.builds.iter().flat_map(|build| &build.files);
        // Of two builds with the same file, the later one stays.
        let named: BTreeMap<_, _> = named.collect();
        named.into_iter().all(|(path, hash)| {
            let text = self.files.get(path);
            text.is_some_and(|text| Hash::of(text.as_bytes()) == *hash)
        })
    }
}

/// What each test world starts from, and what comes in before the change.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Start {
    /// The clean point of the main app.
    pub main: PointId,
    /// Which files of the app are those of the wishes below.
    pub below: BTreeSet<FilePath>,
}

impl From<MadeOf> for Start {
    fn from(made_of: MadeOf) -> Self {
        Self {
            below: made_of.named(),
            main: made_of.main,
        }
    }
}

/// In bytes, all files together. The AI gets all of them: to choose some, we would need a rule for what
/// matters, and a silent choice makes wrong code.
const LARGEST_APP: usize = 200 * 1024;

/// Every file in this machine. It is given back before this answers, so none waits while the AI thinks.
pub(super) async fn read(ports: &Ports, lease: Lease) -> Result<Vec<SourceFile>, PlatformError> {
    let files = ports.workspace.read_all(lease.machine()).await?;
    lease.finish();
    Ok(files)
}

/// The files as the AI gets them. The error is for the owner: no other answer repairs it.
pub(super) fn as_text(files: Vec<SourceFile>) -> Result<Files, NotUsable> {
    let bytes: usize = files.iter().map(|file| file.content.len()).sum();
    if bytes > LARGEST_APP {
        let why = format!("The app has {bytes} bytes, and at most {LARGEST_APP} go to the AI.");
        return Err(NotUsable(why));
    }
    let text = |SourceFile { path, content }| {
        // The rule of `apply` for a file that a block changes.
        let text = String::from_utf8(content)
            .ok()
            .filter(|text| !text.contains(['\r', '\0']))
            .filter(|text| text.is_empty() || text.ends_with('\n'));
        let why = || NotUsable(format!("{path} is not UTF-8 text with LF line ends."));
        let text = text.ok_or_else(why)?;
        Ok((path, text))
    };
    files.into_iter().map(text).collect()
}

/// The same files as `apply` takes them.
pub(super) fn sources(files: &Files) -> Vec<SourceFile> {
    let files = files.iter().map(|(path, text)| SourceFile {
        path: path.clone(),
        content: text.clone().into_bytes(),
    });
    files.collect()
}

/// The change in an answer, and every file that it changes.
pub(super) fn read_change(
    answer: &str,
    files: &Files,
) -> Result<(Change, Vec<SourceFile>), NotUsable> {
    let change = parse(answer).map_err(|error| NotUsable(error.to_string()))?;
    let before = sources(files);
    let changed = apply(&before, change.as_slice());
    let changed = changed.map_err(|error| NotUsable(error.to_string()))?;
    if changed.is_empty() {
        let why = "The change fits, but it changes nothing.".to_owned();
        return Err(NotUsable(why));
    }
    // Only answers of the AI come by here. So what was accepted before can be refused only if the AI builds it again.
    let allowed = no_forbidden_call(&before, &changed);
    allowed.map_err(|error| NotUsable(error.to_string()))?;
    Ok((change, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::build::file;

    #[test]
    fn the_ai_gets_a_small_app_of_texts_or_nothing() {
        let page = |content: &[u8]| SourceFile {
            path: FilePath::new("pages/home.php").unwrap(),
            content: content.to_vec(),
        };
        let style = file("lib/a.css", "ă\n");
        let most = page(&[&b"x".repeat(LARGEST_APP - 4)[..], b"\n"].concat());
        let texts = as_text(vec![most.clone(), style.clone()]).unwrap();
        // In the order of the paths.
        assert_eq!(sources(&texts), [style.clone(), most.clone()]);
        assert_eq!(sources(&as_text(vec![page(b"")]).unwrap()), [page(b"")]);

        let over = as_text(vec![most, style, file("lib/b.css", "\n")]);
        let why = "The app has 204801 bytes, and at most 204800 go to the AI.";
        assert_eq!(over, Err(NotUsable(why.to_owned())));
        for content in [&b"a\r\n"[..], b"a\0\n", b"\xff\n", b"a"] {
            let why = "pages/home.php is not UTF-8 text with LF line ends.";
            assert_eq!(as_text(vec![page(content)]), Err(NotUsable(why.to_owned())));
        }
    }
}
