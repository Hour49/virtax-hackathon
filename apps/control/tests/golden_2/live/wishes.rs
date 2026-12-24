//! Three wishes of first test 2, with the code and the checks that the AI wrote there
//! (`evidence/first-test-2/run`, build 1). Nothing here is written for this run.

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
    /// The folder in first test 2.
    folder: &'static str,
    pub author: &'static str,
    /// Under which its small records are stored. The code of first test 2 has this name in it.
    family: &'static str,
    /// Not the person's own words: only what the page of our results calls it.
    words: &'static str,
}

/// Comes along: the AI adapted it at its first try, and the check passed.
pub const MISSED: Wish = Wish {
    id: "missed-deadlines",
    folder: "wish-01",
    author: "teacher-1",
    family: "family-missed",
    words: "Two deadlines missed in a row",
};
/// Its check fills in a label that release 2 has renamed, so each of the three tries fails.
pub const WEEK: Wish = Wish {
    id: "this-week",
    folder: "wish-03",
    author: "parent-2",
    family: "family-week",
    words: "One page for this week",
};
/// Comes along, saves small records, and here the owner has to look at it.
pub const PUT_AWAY: Wish = Wish {
    id: "put-away",
    folder: "wish-09",
    author: "parent-1",
    family: "family-steps",
    words: "Put messages away",
};
pub const ALL: [Wish; 3] = [MISSED, WEEK, PUT_AWAY];

pub fn wish_of(id: &str) -> &'static Wish {
    ALL.iter().find(|wish| wish.id == id).unwrap()
}

impl Wish {
    /// What the AI answered for release 2 in this try. `None`: first test 2 had no such try.
    pub fn answer(&self, wishes: &Path, number: u8) -> Option<Change> {
        let file = format!("{}/move/try-{number}/answer.txt", self.folder);
        read_change(&wishes.join(file))
    }
}

fn read_change(file: &Path) -> Option<Change> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(parse(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display())))
}

/// The files of the app that a change may touch.
pub fn app_files(app: &str) -> Vec<SourceFile> {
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
pub fn hashes(files: &[SourceFile]) -> BTreeMap<FilePath, Hash> {
    let hashes = files
        .iter()
        .map(|file| (file.path.clone(), Hash::of(&file.content)));
    hashes.collect()
}

/// Each author uses their version from now on.
pub async fn put_in(stage: &Stage, wishes: &Path) {
    let release = ReleaseId::new("release-1").unwrap();
    let (ledger, fleet) = (&stage.live.ledger, &stage.live.fleet);
    let base = ledger.base(&release).await.unwrap().unwrap();
    let app = app_files("class-app");
    for wish in ALL {
        let folder = wishes.join(wish.folder).join("build-1");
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
                prompt_version: "first-test-2".to_owned(),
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
