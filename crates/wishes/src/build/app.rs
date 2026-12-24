//! The app that a change is made for: its clean point, its files, and an answer held against them.

use super::{NotUsable, Ports};
use crate::change::{apply, parse};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::ids::{PointId, ReleaseId};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::Ledger;
use yours_core::serves::AppVersion;

/// Every file of an app with its text, in the order of the paths.
pub(super) type Files = BTreeMap<FilePath, String>;

/// What a wish is built on. It is looked up once, so that every try starts from the same app.
#[derive(Serialize, Deserialize)]
pub(super) struct App {
    pub release: ReleaseId,
    /// The clean point of the version without the wish.
    pub parent: PointId,
    /// The database with the test school.
    pub school: PointId,
    pub files: Files,
}

/// In bytes, all files together. The AI gets all of them: to choose some, we would need a rule for what
/// matters, and a silent choice makes wrong code.
const LARGEST_APP: usize = 200 * 1024;

/// `NotBuilt` if there is none, or not any more.
pub(super) async fn clean_point(
    ledger: &dyn Ledger,
    app: &AppVersion,
    release: &ReleaseId,
) -> Result<PointId, FleetError> {
    let point = match app {
        AppVersion::Main => ledger.base(release).await?.map(|base| base.point),
        AppVersion::Wish(id) => {
            let build = ledger.version(id).await?.and_then(|version| version.build);
            build.map(|build| build.clean_point)
        }
    };
    point.ok_or(FleetError::NotBuilt)
}

/// Reads the files in a machine of its own.
pub(super) async fn read(ports: &Ports, point: &PointId) -> Result<Vec<SourceFile>, FleetError> {
    let lease = ports.fleet.workspace(point).await?;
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
    let changed = apply(&sources(files), change.as_slice());
    let changed = changed.map_err(|error| NotUsable(error.to_string()))?;
    if changed.is_empty() {
        let why = "The change fits, but it changes nothing.".to_owned();
        return Err(NotUsable(why));
    }
    Ok((change, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::build::{asked, file, release, wish};
    use yours_testkit::ledger::FakeLedger;
    use yours_testkit::run;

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

    #[test]
    fn a_version_that_is_not_built_has_no_clean_point() {
        let ledger = FakeLedger::default();
        run(ledger.save_version(&asked("asked"))).unwrap();
        for app in [AppVersion::Main, wish("asked"), wish("nobodys")] {
            let point = run(clean_point(&ledger, &app, &release("release-1")));
            assert_eq!(point, Err(FleetError::NotBuilt), "{app}");
        }
    }
}
