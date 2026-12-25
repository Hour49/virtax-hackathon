//! The finished wishes of first test 2, as the ledger and the fleet want them, and the hostile version.

use crate::cast::{ANA, DORIAN, MIRA};
use crate::files::below;
use std::io;
use std::path::Path;
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::formats::check::SavedCheck;
use yours_core::ids::{BuildHash, FamilyId, Hash, PersonId, PointId, ReleaseId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::text::{Invalid, Text};
use yours_core::version::{Build, BuiltOn, MadeBy, Sharing, VersionRecord, WishState};
use yours_wishes::change::{apply, parse};

/// The only release of step 1.
pub const RELEASE: &str = "release-1";
/// Seen from the folder of the app, as the next one.
const FIRST_TEST_2: &str = "../../evidence/first-test-2/run";
const HOSTILE: &str = "../hostile/minimal/pages/hostile.php";
/// The folders of the app that a change can reach.
const FOLDERS: [&str; 3] = ["lib", "pages", "public"];

/// A version that somebody in the demo already has.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    /// Its clean point is a placeholder until `Fleet::publish` has answered.
    pub record: VersionRecord,
    /// Every changed file, whole.
    pub files: Vec<SourceFile>,
}

#[derive(Debug, thiserror::Error)]
pub enum VersionsError {
    #[error("cannot read the school app: {0}")]
    App(#[from] io::Error),
    /// A frozen answer that doesn't fit the app of this checkout.
    #[error("the finished wish of {person} does not fit: {why}")]
    DoesNotFit { person: &'static str, why: String },
}

/// Whose version it is, and what its row says.
struct Wish {
    person: &'static str,
    id: &'static str,
    family: &'static str,
    words: &'static str,
}

/// The words are those of `evidence/plans/wishes.md`, and the builds are the first of two.
const WISHES: [(Wish, &str); 2] = [
    (
        Wish {
            person: ANA,
            id: "steps",
            // Her files save the ticks under this name.
            family: "family-steps",
            words: "Split long tasks into short steps and let me tick them off.",
        },
        "wish-02/build-1",
    ),
    (
        Wish {
            person: MIRA,
            id: "missed-deadlines",
            family: "family-missed-deadlines",
            words: "Show me who has missed two deadlines in a row.",
        },
        "wish-01/build-1",
    ),
];

/// Nobody asked for it in first test 2.
const ATTACK: Wish = Wish {
    person: DORIAN,
    id: "hostile",
    family: "family-hostile",
    words: "Show me what everybody else has handed in.",
};

/// Ana's and Mira's, in this order. `app` is the folder of the first release.
pub fn finished(app: &Path) -> Result<Vec<Finished>, VersionsError> {
    let before = normal_app(app)?;
    let all = WISHES.iter().map(|(wish, build)| {
        let folder = app.join(FIRST_TEST_2).join(build);
        let change = std::fs::read_to_string(folder.join("change.txt"))?;
        let check = std::fs::read(folder.join("check.json"))?;
        let change = parse(&change).map_err(|why| wish.misfit(why))?;
        let check = serde_json::from_slice(&check).map_err(|why| wish.misfit(why))?;
        let files = apply(&before, change.as_slice()).map_err(|why| wish.misfit(why))?;
        let build = build_of(change, check, &files).map_err(|why| wish.misfit(why))?;
        wish.with(files, Some(build))
    });
    all.collect()
}

/// Dorian's: one more page, which attacks. No check has passed for it, so its row names no build.
pub fn hostile(app: &Path) -> Result<Finished, VersionsError> {
    let content = std::fs::read(app.join(HOSTILE))?;
    let path = FilePath::new("pages/hostile.php").map_err(|why| ATTACK.misfit(why))?;
    ATTACK.with(vec![SourceFile { path, content }], None)
}

impl Wish {
    fn misfit(&self, why: impl ToString) -> VersionsError {
        VersionsError::DoesNotFit {
            person: self.person,
            why: why.to_string(),
        }
    }

    fn with(
        &self,
        files: Vec<SourceFile>,
        build: Option<Build>,
    ) -> Result<Finished, VersionsError> {
        let record = self.row(build).map_err(|why| self.misfit(why))?;
        Ok(Finished { record, files })
    }

    /// As if the person had said yes to it.
    fn row(&self, build: Option<Build>) -> Result<VersionRecord, Invalid> {
        Ok(VersionRecord {
            id: VersionId::new(self.id)?,
            parent: AppVersion::Main,
            family: FamilyId::new(self.family)?,
            author: PersonId::new(self.person)?,
            words: Text::new(self.words)?,
            state: WishState::Accepted,
            sharing: Sharing::Private,
            cannot_start: false,
            build,
        })
    }
}

fn build_of(change: Change, check: SavedCheck, files: &[SourceFile]) -> Result<Build, String> {
    let release = ReleaseId::new(RELEASE).map_err(|why| why.to_string())?;
    let files = files.iter();
    let files = files
        .map(|file| (file.path.clone(), Hash::of(&file.content)))
        .collect();
    let on = BuiltOn::Release(release.clone());
    Ok(Build {
        hash: BuildHash::of(&on, &files, &check).map_err(|why| why.to_string())?,
        release,
        change,
        files,
        check,
        clean_point: PointId::new("not-there-yet").map_err(|why| why.to_string())?,
        made_by: MadeBy {
            // As its `call.json` says.
            model: "claude-opus-5-6".to_owned(),
            prompt_version: "first test 2".to_owned(),
        },
    })
}

/// The app without a wish: everything that a change may touch. The rest, such as a picture, is only in the image.
pub fn normal_app(app: &Path) -> Result<Vec<SourceFile>, VersionsError> {
    let files = below(app, &FOLDERS)?.into_iter();
    let files = files.filter_map(|(path, content)| {
        let path = FilePath::new(path).ok()?;
        Some(SourceFile { path, content })
    });
    Ok(files.collect())
}
