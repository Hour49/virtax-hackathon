//! Four wishes, with the code and the checks that the AI wrote for them: three of first test 2, and one that came
//! later (`evidence/fourth-wish`). Nothing of them is written for this run.

use crate::stage::Stage;
use control::wiring::system::SystemClock;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::ids::{BuildHash, FamilyId, Hash, ReleaseId};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::version::{Build, BuiltOn, MadeBy, VersionRecord};
use yours_testkit::build::{asked, person, version, wish};
use yours_wishes::change::{apply, parse};

/// A wish that somebody uses from the beginning.
pub struct Wish {
    pub id: &'static str,
    /// In `evidence/`.
    folder: &'static str,
    pub author: &'static str,
    /// Under which its small records are stored. The code of first test 2 has this name in it.
    family: &'static str,
    /// The person's own, as in first test 2.
    words: &'static str,
}

/// Git can put it into release 2, and then a page is broken. In first test 2 the AI adapted it at its first try.
pub const MISSED: Wish = Wish {
    id: "missed-deadlines",
    folder: "first-test-2/run/wish-01",
    author: "teacher-1",
    family: "family-missed",
    words: "Show me who has missed two deadlines in a row.",
};
/// Its check fills in a label that release 2 has renamed. Up to run 16 it couldn't pass there. Now the update gives it the new
/// label (#144), and we expect that it passes.
pub const WEEK: Wish = Wish {
    id: "this-week",
    folder: "first-test-2/run/wish-03",
    author: "parent-2",
    family: "family-week",
    words: "Show me one page with everything for this week.",
};
/// It saves small records, and git can't put it into release 2. In first test 2 the AI adapted it at its first try.
pub const PUT_AWAY: Wish = Wish {
    id: "put-away",
    folder: "first-test-2/run/wish-09",
    author: "parent-1",
    family: "family-steps",
    words: "Let me put away messages I've dealt with, so I only see the ones I still have to do something about.",
};
/// Git can put it into release 2, and nothing breaks there. So nobody has to ask the AI. It saves no records.
pub const HANDED_IN: Wish = Wish {
    id: "handed-in",
    folder: "fourth-wish/run/wish-11",
    author: "pupil-3",
    family: "family-handed-in",
    words: "At the top of my home page, tell me how many of my tasks I have handed in.",
};
pub const ALL: [Wish; 4] = [MISSED, WEEK, PUT_AWAY, HANDED_IN];

fn read_change(file: &Path) -> Option<Change> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(parse(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display())))
}

/// The files of the app that a change may touch.
fn app_files(app: &str) -> Vec<SourceFile> {
    let app = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../guests/{app}"));
    let mut files = Vec::new();
    let mut folders: Vec<_> = ["lib", "pages", "public"].map(|one| app.join(one)).into();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&app).unwrap().to_str().unwrap();
            if let Ok(name) = FilePath::new(name) {
                let content = std::fs::read(&path).unwrap();
                files.push(SourceFile {
                    path: name,
                    content,
                });
            }
        }
    }
    files
}

/// `files` is every changed file, whole. The point comes from the caller.
fn hashes(files: &[SourceFile]) -> BTreeMap<FilePath, Hash> {
    let hashes = files
        .iter()
        .map(|file| (file.path.clone(), Hash::of(&file.content)));
    hashes.collect()
}

/// Each author uses their version from now on.
pub async fn put_in(stage: &Stage, evidence: &Path) {
    let release = ReleaseId::new("release-1").unwrap();
    let (ledger, fleet) = (&stage.live.ledger, &stage.live.fleet);
    let base = ledger.base(&release).await.unwrap().unwrap();
    let app = app_files("class-app");
    for wish in ALL {
        let folder = evidence.join(wish.folder).join("build-1");
        let change = read_change(&folder.join("change.txt")).unwrap();
        let check = std::fs::read_to_string(folder.join("check.json")).unwrap();
        let check = serde_json::from_str(&check).unwrap();
        let files = apply(&app, change.as_slice()).unwrap();
        let hashes = hashes(&files);
        let on = BuiltOn::Release(release.clone());
        let hash = BuildHash::of(&on, &hashes, &check).unwrap();
        let new = NewBuild {
            version: version(wish.id),
            parent: base.point.clone(),
            files,
        };
        let build = Build {
            hash,
            release: release.clone(),
            change,
            files: hashes,
            check,
            clean_point: fleet.publish(&new).await.unwrap(),
            made_by: MadeBy {
                model: "claude-opus-5-6".to_owned(),
                // Where it is written down how the AI was asked.
                prompt_version: wish.folder.to_owned(),
            },
        };
        let record = VersionRecord {
            family: FamilyId::new(wish.family).unwrap(),
            author: person(wish.author),
            words: Text::new(wish.words).unwrap(),
            state: yours_core::version::WishState::Accepted,
            build: Some(build),
            ..asked(wish.id)
        };
        ledger.save_version(&record).await.unwrap();
        uses(stage, &wish).await;
    }
}

async fn uses(stage: &Stage, one: &Wish) {
    let (author, change) = (person(one.author), AccessChange::MoveTo(wish(one.id)));
    let store = &stage.live.store;
    let moved = store.change_access(&World::Live, &author, &change, SystemClock.now());
    moved.await.unwrap();
}
