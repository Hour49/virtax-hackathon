//! The kept pages in files (spec 05, "Side by side"): the suite of the port, and what only a disk can show.
#![allow(clippy::unwrap_used, clippy::panic)]

use control::wiring::kept_pages::KeptPagesFolder;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError, SideBySide};
use yours_testkit::suite::kept_pages::{self, Setup, pages};

/// An empty folder that goes away with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kept-pages-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    /// The program makes it itself.
    fn pages(&self) -> PathBuf {
        self.0.join("ledger.db.pages")
    }

    fn store(&self) -> KeptPagesFolder {
        KeptPagesFolder::beside(&self.0.join("ledger.db"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// All files and folders below it.
fn below(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(below(&path));
        }
        found.push(path);
    }
    found
}

fn files(folder: &Folder) -> Vec<PathBuf> {
    let all = below(&folder.pages()).into_iter();
    all.filter(|path| path.is_file()).collect()
}

async fn kept(
    store: &KeptPagesFolder,
    one: &SideBySide,
) -> Result<Option<SideBySide>, KeptPagesError> {
    store.kept(&one.update, &one.version).await
}

#[tokio::test]
async fn the_folder_passes_the_suite() {
    kept_pages::run(async || {
        let folder = Arc::new(Folder::new());
        let open = move || {
            let folder = folder.clone();
            let store: Arc<dyn KeptPages> = Arc::new(folder.store());
            Box::pin(async move { store }) as std::pin::Pin<Box<dyn Future<Output = _>>>
        };
        Setup {
            open: Box::new(open),
        }
    })
    .await;
}

/// They have the messages of real people in them, as the live database does.
#[tokio::test]
async fn only_our_own_user_can_read_them() {
    let folder = Folder::new();
    let store = folder.store();
    store.keep(&pages("first", "steps", "text")).await.unwrap();
    store.keep(&pages("first", "steps", "again")).await.unwrap();
    let all = below(&folder.pages());
    assert!(!all.is_empty());
    for path in all.iter().chain([&folder.pages()]) {
        let mode = fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let expected = if path.is_dir() { 0o700 } else { 0o600 };
        assert_eq!(mode, expected, "{}", path.display());
    }
}

/// The program can end while it writes. So the new file takes the place of the old one in one step, which
/// shows as another file with the same name.
#[tokio::test]
async fn new_pages_take_the_place_of_the_old_ones_in_one_step() {
    let folder = Folder::new();
    let store = folder.store();
    store.keep(&pages("first", "steps", "one")).await.unwrap();
    let before = files(&folder);
    assert_eq!(before.len(), 1);
    // It still has the old file open, so that its number can't be used again.
    let open = fs::File::open(&before[0]).unwrap();
    let two = pages("first", "steps", "two");
    store.keep(&two).await.unwrap();
    assert_eq!(files(&folder), before, "and nothing is left beside it");
    let new = fs::metadata(&before[0]).unwrap().ino();
    assert_ne!(open.metadata().unwrap().ino(), new);
    assert_eq!(kept(&store, &two).await, Ok(Some(two)));
}

/// What a crash left half goes with the update, and is no page before that.
#[tokio::test]
async fn nothing_of_a_cut_off_write_is_shown_or_stays() {
    let folder = Folder::new();
    let store = folder.store();
    let one = pages("first", "steps", "one");
    store.keep(&one).await.unwrap();
    let file = files(&folder).remove(0);
    let beside = file.parent().unwrap().join("half-written");
    fs::write(&beside, "{").unwrap();
    assert_eq!(kept(&store, &one).await, Ok(Some(one.clone())));
    store.remove(&one.update).await.unwrap();
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
    assert!(!beside.exists());
}

/// "There is none" would say that nobody kept any.
#[tokio::test]
async fn a_damaged_file_is_an_error_that_shows_nothing_of_it() {
    let folder = Folder::new();
    let store = folder.store();
    let one = pages("first", "steps", "kestrel");
    store.keep(&one).await.unwrap();
    let file = files(&folder).remove(0);
    let whole = fs::read_to_string(&file).unwrap();
    let (before, _) = whole.split_once("kestrel").unwrap();
    let half = format!("{before}kestrel");
    for damaged in ["", "{}", "[\"kestrel\"]", "\"kestrel\"", &half] {
        fs::write(&file, damaged).unwrap();
        let error = kept(&store, &one).await.unwrap_err();
        assert!(matches!(error, KeptPagesError::Damaged { .. }), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("kestrel"), "{error}");
    }
    // They can be kept again, and removed.
    store.keep(&one).await.unwrap();
    assert_eq!(kept(&store, &one).await, Ok(Some(one.clone())));
    fs::write(&file, "").unwrap();
    assert_eq!(store.remove(&one.update).await, Ok(()));
    assert_eq!(kept(&store, &one).await, Ok(None));
}

/// The pages of one version were put into the place of another one.
#[tokio::test]
async fn a_file_in_the_wrong_place_is_damaged() {
    let folder = Folder::new();
    let store = folder.store();
    let (steps, dark) = (
        pages("first", "steps", "one"),
        pages("first", "dark", "two"),
    );
    store.keep(&steps).await.unwrap();
    let file = files(&folder).remove(0);
    let content = fs::read(&file).unwrap();
    store.keep(&dark).await.unwrap();
    let mut all = files(&folder);
    all.retain(|path| *path != file);
    fs::write(&all[0], content).unwrap();
    let damaged = kept(&store, &dark).await;
    assert!(
        matches!(damaged, Err(KeptPagesError::Damaged { .. })),
        "{damaged:?}"
    );
    assert_eq!(kept(&store, &steps).await, Ok(Some(steps)));
}

/// A file stands where the folder should be. The update waits then, and the owner reads why.
#[tokio::test]
async fn a_disk_that_does_not_work_is_a_failure_and_not_an_answer() {
    let folder = Folder::new();
    fs::write(folder.pages(), "in the way").unwrap();
    let store = folder.store();
    let one = pages("first", "steps", "one");
    let failed = |error: &KeptPagesError| matches!(error, KeptPagesError::Failed { .. });
    assert!(store.keep(&one).await.is_err_and(|error| failed(&error)));
    assert!(kept(&store, &one).await.is_err_and(|error| failed(&error)));
    assert!(
        store
            .remove(&one.update)
            .await
            .is_err_and(|error| failed(&error))
    );
    assert_eq!(fs::read(folder.pages()).unwrap(), b"in the way");
}

/// Removing the pages of an update never follows a link out of the folder.
#[tokio::test]
async fn it_removes_only_what_is_in_its_folder() {
    let folder = Folder::new();
    let store = folder.store();
    let one = pages("first", "steps", "one");
    store.keep(&one).await.unwrap();
    let outside = folder.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("mine"), "keep me").unwrap();
    let its = files(&folder).remove(0);
    symlink(&outside, its.parent().unwrap().join("link")).unwrap();
    store.remove(&one.update).await.unwrap();
    assert_eq!(fs::read(outside.join("mine")).unwrap(), b"keep me");
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
}
