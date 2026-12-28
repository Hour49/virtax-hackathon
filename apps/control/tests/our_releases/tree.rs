//! The repo, or a copy of the part that `releases/make` reads.

use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_testkit::build::release;

pub const MANIFESTS: [&str; 2] = [
    "releases/release-1/release.json",
    "releases/release-2/release.json",
];
const PARTS: [&str; 7] = [
    "guests/team-app",
    "guests/team-app-v2",
    "releases",
    "guests/class-app",
    "guests/class-app-v2",
    "contracts",
    "crates/adapters/postgres/src",
];

pub struct Tree {
    root: PathBuf,
    /// The repo itself stays.
    is_ours: bool,
}

impl Drop for Tree {
    fn drop(&mut self) {
        if self.is_ours {
            // What is left is in the build folder.
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let from = entry.unwrap().path();
        let to = to.join(from.file_name().unwrap());
        if from.is_dir() {
            copy(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

impl Tree {
    pub fn the_repo() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Self {
            root,
            is_ours: false,
        }
    }

    /// Without Git, and with nothing else of the repo.
    pub fn copy() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("our-releases-{}-{number}", std::process::id());
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        for part in PARTS {
            copy(&Self::the_repo().root.join(part), &root.join(part));
        }
        Self {
            root,
            is_ours: true,
        }
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    pub fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.at(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    pub fn write(&self, path: &str, bytes: &[u8]) {
        fs::write(self.at(path), bytes).unwrap();
    }

    /// `Err`: what it said when it failed.
    pub fn make(&self, arguments: &[&str]) -> Result<(), String> {
        // From another folder: nobody has to stand in the right one.
        let mut make = Command::new(self.at("releases/make").canonicalize().unwrap());
        let done = make.args(arguments).current_dir("/").output().unwrap();
        let said = String::from_utf8(done.stderr).unwrap();
        done.status.success().then_some(()).ok_or(said)
    }

    /// An empty folder in this tree.
    pub fn new_folder(&self) -> PathBuf {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder = self.root.join(format!("filled-{number}"));
        fs::create_dir(&folder).unwrap();
        folder
    }

    /// Both releases in a new folder.
    pub fn fill(&self, more: &[&str]) -> PathBuf {
        let folder = self.new_folder();
        let arguments = [&["--to", folder.to_str().unwrap()], more].concat();
        self.make(&arguments).unwrap();
        folder
    }

    /// As before anybody has read the renames.
    pub fn nobody_has_read(&self) {
        let mut manifest: Value = serde_json::from_slice(&self.read(MANIFESTS[1])).unwrap();
        for list in ["operation_renames", "label_renames"] {
            for rename in manifest[list].as_array_mut().unwrap() {
                for field in ["reviewed_by", "reviewed_at"] {
                    rename.as_object_mut().unwrap().remove(field);
                }
            }
        }
        self.write(MANIFESTS[1], &serde_json::to_vec_pretty(&manifest).unwrap());
        self.make(&[]).unwrap();
    }

    /// As a person does it, with an editor.
    pub fn reads_rename(&self, number: usize) {
        let mut manifest: Value = serde_json::from_slice(&self.read(MANIFESTS[1])).unwrap();
        let rename = &mut manifest["operation_renames"][number];
        rename["reviewed_by"] = json!("owner-1");
        rename["reviewed_at"] = json!("2026-12-24T12:00:00Z");
        self.write(MANIFESTS[1], &serde_json::to_vec_pretty(&manifest).unwrap());
        self.make(&[]).unwrap();
    }
}

pub async fn read(releases: &Path, id: &str) -> Result<NewRelease, ReleaseError> {
    let releases = ReleaseFolder::new(releases.to_owned());
    releases.release(&release(id)).await
}

pub fn folder_of(releases: &Path, id: &str) -> PathBuf {
    let folders = fs::read_dir(releases).unwrap();
    let folders = folders.map(|entry| entry.unwrap().path());
    let mut folders = folders.filter(|path| path.is_dir());
    let is_it = |folder: &PathBuf| {
        let manifest = fs::read(folder.join("release.json")).unwrap();
        serde_json::from_slice::<Value>(&manifest).unwrap()["id"] == json!(id)
    };
    folders.find(is_it).unwrap()
}
