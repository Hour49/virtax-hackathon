//! Keeps the pages that the owner compares in files next to the ledger (spec 05, "Side by side").

use std::path::{Path, PathBuf};
use yours_core::Answer;
use yours_core::ids::{UpdateId, VersionId};
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError, SideBySide};

/// Each update has a folder in it, with one file for each version. Only our own user can read them. An error
/// names no content.
pub struct KeptPagesFolder {
    folder: PathBuf,
}

impl KeptPagesFolder {
    /// It is made with the first pages.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// `ledger.db` has `ledger.db.pages`, so two programs with two ledgers never share it.
    pub fn beside(ledger_file: &Path) -> Self {
        let mut folder = ledger_file.as_os_str().to_owned();
        folder.push(".pages");
        Self::new(folder.into())
    }
}

impl KeptPagesFolder {
    fn not_built(&self) -> KeptPagesError {
        let why = format!("not built yet: {}", self.folder.display());
        KeptPagesError::Failed { why }
    }
}

impl KeptPages for KeptPagesFolder {
    fn keep<'a>(&'a self, _: &'a SideBySide) -> Answer<'a, (), KeptPagesError> {
        Box::pin(async { Err(self.not_built()) })
    }

    fn kept<'a>(
        &'a self,
        _: &'a UpdateId,
        _: &'a VersionId,
    ) -> Answer<'a, Option<SideBySide>, KeptPagesError> {
        Box::pin(async { Err(self.not_built()) })
    }

    fn remove<'a>(&'a self, _: &'a UpdateId) -> Answer<'a, (), KeptPagesError> {
        Box::pin(async { Err(self.not_built()) })
    }
}
