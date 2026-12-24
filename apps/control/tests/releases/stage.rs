//! Folders with releases, as the owner puts them on our server.

use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use yours_core::ids::Hash;
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_testkit::build::release;

pub const SCHEMA_2: &str = include_str!("../../../../guests/class-app-v2/stub/schema-v2.json");
pub const SCHEMA_1: &str = include_str!("../../../../contracts/class-app-v1/schema.json");
const PUPIL: &str = include_str!("../../../../contracts/check/examples/valid-pupil.json");
const TEACHER: &str = include_str!("../../../../contracts/check/examples/valid-teacher.json");
/// What the data service proposes, before the owner has read it.
const PROPOSED: &str = include_str!("../../../../crates/adapters/postgres/src/v2/renames.json");
/// It stands in every file here, and has to be in no error.
pub const SECRET: &str = "a-secret-word";

/// A folder of a test. It goes away with it.
pub struct Folder(PathBuf);

impl Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // What is left is in the build folder.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// With nothing in it.
pub fn empty_folder() -> Folder {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let name = format!("releases-{}-{number}", std::process::id());
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir(&folder).unwrap();
    Folder(folder)
}

/// The hash that the manifest gives for a file, whatever the file is.
pub fn hash(bytes: &[u8]) -> Value {
    json!(Hash::of(bytes))
}

pub fn proposed() -> Vec<Value> {
    serde_json::from_str(PROPOSED).unwrap()
}

/// The same, after somebody has read them.
pub fn reviewed() -> Vec<Value> {
    let mut all = proposed();
    for one in &mut all {
        let rename = one.as_object_mut().unwrap();
        rename.remove("why");
        rename.insert("reviewed_by".into(), json!("owner-1"));
        rename.insert("reviewed_at".into(), json!("2026-12-23T12:00:00Z"));
    }
    all
}

/// The source of an app, with these files in it.
pub fn app(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut packed = tar::Builder::new(Vec::new());
    for (name, content) in files {
        let mut entry = tar::Header::new_ustar();
        entry.set_size(content.len() as u64);
        entry.set_mode(0o644);
        packed.append_data(&mut entry, name, *content).unwrap();
    }
    packed.into_inner().unwrap()
}

/// A release that is not in a folder yet. A test changes one thing in it.
pub struct Draft {
    pub manifest: Value,
    pub files: BTreeMap<&'static str, Vec<u8>>,
}

/// From the first release to the second one. Everything in it fits.
pub fn good() -> Draft {
    let sql = |what: &str| format!("-- {SECRET}\nSELECT {what};\n").into_bytes();
    let files = BTreeMap::from([
        (
            "app/class-app-2.tar",
            app(&[
                ("pages/home.php", format!("<?php\n// {SECRET}\n").as_bytes()),
                ("public/app.css", b"p { margin: 0 }\n"),
            ]),
        ),
        ("migrations/b-first.sql", sql("1")),
        ("migrations/a-second.sql", sql("2")),
        ("contract/schema.json", SCHEMA_2.into()),
        ("checks/teacher.json", TEACHER.into()),
        ("checks/pupil.json", PUPIL.into()),
    ]);
    let asset = |path: &str| json!({ "path": path, "sha256": hash(&files[path]) });
    let migration = |id: &str, path: &str| {
        let mut migration = asset(path);
        migration["id"] = json!(id);
        migration
    };
    let mut app = asset("app/class-app-2.tar");
    app["kind"] = json!("source");
    let manifest = json!({
        "version": 1,
        "id": "release-2",
        "previous": "release-1",
        "app": app,
        "migrations": [
            migration("first", "migrations/b-first.sql"),
            migration("second", "migrations/a-second.sql"),
        ],
        "data_contract": {
            "name": "class-app",
            "version": 2,
            "schema": asset("contract/schema.json"),
            "keeps": [1],
        },
        "policy_revision": "policy-2",
        "owner_checks": [asset("checks/teacher.json"), asset("checks/pupil.json")],
        "operation_renames": reviewed(),
    });
    Draft { manifest, files }
}

impl Draft {
    /// A file with new content, and its hash in the manifest.
    pub fn replace(&mut self, path: &'static str, bytes: Vec<u8>) {
        let (old, new) = (hash(&self.files[path]), hash(&bytes));
        let text = self.manifest.to_string();
        let (old, new) = (old.as_str().unwrap(), new.as_str().unwrap());
        assert!(text.contains(old), "the manifest does not name {path}");
        self.manifest = serde_json::from_str(&text.replace(old, new)).unwrap();
        self.files.insert(path, bytes);
    }

    /// Puts it into a folder with the right name, and returns that one.
    pub fn put(&self, releases: &Path) -> PathBuf {
        let text = serde_json::to_vec_pretty(&self.manifest).unwrap();
        let name = Hash::of(&text).to_string();
        self.put_as(releases, &name)
    }

    pub fn put_as(&self, releases: &Path, name: &str) -> PathBuf {
        let folder = releases.join(name);
        fs::create_dir(&folder).unwrap();
        let text = serde_json::to_vec_pretty(&self.manifest).unwrap();
        fs::write(folder.join("release.json"), text).unwrap();
        for (path, bytes) in &self.files {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        folder
    }
}

pub async fn read(releases: &Path, id: &str) -> Result<NewRelease, ReleaseError> {
    let releases = ReleaseFolder::new(releases.to_owned());
    releases.release(&release(id)).await
}

/// Why `release-2` cannot be used. It says nothing of what is in the files.
pub async fn damaged(releases: &Path) -> String {
    match read(releases, "release-2").await {
        Err(ReleaseError::Damaged { why }) => {
            assert!(!why.contains(SECRET), "{why}");
            assert!(why.len() < 500, "{why}");
            why
        }
        other => panic!("{other:?}"),
    }
}

/// The same for a good release in which one thing was changed before it got its folder.
pub async fn refused(change: impl FnOnce(&mut Draft)) -> String {
    let releases = empty_folder();
    let mut draft = good();
    change(&mut draft);
    draft.put(&releases);
    damaged(&releases).await
}
