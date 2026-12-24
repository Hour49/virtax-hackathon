//! Keeps the pages that the owner compares in files next to the ledger (spec 05, "Side by side").

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use yours_core::Answer;
use yours_core::ids::{UpdateId, VersionId};
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError, SideBySide};

/// Each update has a folder in it, with one file for each version. Only our own user can read them. An error
/// names no content.
pub struct KeptPagesFolder {
    folder: PathBuf,
    /// One change at a time, in the order in which they were asked for. The owner's "stop" drops a run that is
    /// just storing pages, but the writing goes on: without this, it could end after the pages were removed.
    changes: Arc<Mutex<()>>,
}

impl KeptPagesFolder {
    /// It is made with the first pages.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            changes: Arc::default(),
        }
    }

    /// `ledger.db` has `ledger.db.pages`, so two programs with two ledgers never share it.
    pub fn beside(ledger_file: &Path) -> Self {
        let mut folder = ledger_file.as_os_str().to_owned();
        folder.push(".pages");
        Self::new(folder.into())
    }

    /// It is done also if nobody waits for it any more.
    async fn change(
        &self,
        work: impl FnOnce() -> io::Result<()> + Send + 'static,
    ) -> Result<(), KeptPagesError> {
        let turn = self.changes.clone().lock_owned().await;
        on_the_disk(move || {
            let _turn = turn;
            work().map_err(failed)
        })
        .await
    }
}

/// People's pages use the same threads as we do, so the disk gets one of its own.
async fn on_the_disk<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, KeptPagesError> + Send + 'static,
) -> Result<T, KeptPagesError> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|error| Err(failed(error)))
}

fn failed(error: impl ToString) -> KeptPagesError {
    let why = error.to_string();
    KeptPagesError::Failed { why }
}

/// An ID has no dot and no slash, so nothing else gets a name like this.
fn file_of(folder: &Path, version: &VersionId) -> PathBuf {
    folder.join(format!("{version}.json"))
}

/// The new file takes the place of the old one in one step. After it, a power cut takes nothing away.
fn write(pages: &Path, folder: &Path, file: &Path, text: &[u8]) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let half = file.with_extension("half");
    if_there(fs::remove_file(&half))?;
    let mut new = OpenOptions::new();
    let mut new = new.write(true).create_new(true).mode(0o600).open(&half)?;
    new.write_all(text)?;
    new.sync_all()?;
    fs::rename(&half, file)?;
    for folder in [Some(folder), Some(pages), pages.parent()] {
        let folder = folder.filter(|folder| !folder.as_os_str().is_empty());
        sync(folder.unwrap_or(Path::new(".")))?;
    }
    Ok(())
}

/// What was changed in a folder is on the disk after it.
fn sync(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

fn if_there(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Only where it is wrong. What the parser says about it can have a part of a page.
fn read(text: &[u8], update: &UpdateId, version: &VersionId) -> Result<SideBySide, KeptPagesError> {
    let damaged = |why| Err(KeptPagesError::Damaged { why });
    match serde_json::from_slice::<SideBySide>(text) {
        Ok(pages) if pages.update == *update && pages.version == *version => Ok(pages),
        Ok(_) => damaged("the file is about another version".to_owned()),
        Err(error) => damaged(format!(
            "the file does not follow its format, at line {}, column {}",
            error.line(),
            error.column()
        )),
    }
}

impl KeptPages for KeptPagesFolder {
    fn keep<'a>(&'a self, pages: &'a SideBySide) -> Answer<'a, (), KeptPagesError> {
        Box::pin(async move {
            let text = serde_json::to_vec(pages).map_err(failed)?;
            let all = self.folder.clone();
            let folder = all.join(pages.update.as_str());
            let file = file_of(&folder, &pages.version);
            self.change(move || write(&all, &folder, &file, &text))
                .await
        })
    }

    fn kept<'a>(
        &'a self,
        update: &'a UpdateId,
        version: &'a VersionId,
    ) -> Answer<'a, Option<SideBySide>, KeptPagesError> {
        let file = file_of(&self.folder.join(update.as_str()), version);
        let (update, version) = (update.clone(), version.clone());
        Box::pin(on_the_disk(move || match fs::read(file) {
            Ok(text) => read(&text, &update, &version).map(Some),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(failed(error)),
        }))
    }

    fn remove<'a>(&'a self, update: &'a UpdateId) -> Answer<'a, (), KeptPagesError> {
        let all = self.folder.clone();
        let folder = all.join(update.as_str());
        Box::pin(self.change(move || {
            if_there(fs::remove_dir_all(folder))?;
            // Also if it was gone already: the program can have ended before this.
            if_there(sync(&all))
        }))
    }
}
