//! The pages that the owner compares before an answer about a version (spec 05, "Side by side"). They are
//! copies from a test world, so they show data of real people, and a version wrote them.
//!
//! They are not in the ledger: they are large, and the row of an update is saved after every step.

use crate::Answer;
use crate::formats::Route;
use crate::ids::{BuildHash, UpdateId, VersionId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Done means stored: after a restart they are still there.
pub trait KeptPages: Send + Sync {
    /// In place of what was kept for this version of this update.
    fn keep<'a>(&'a self, pages: &'a SideBySide) -> Answer<'a, (), KeptPagesError>;
    /// `Ok(None)`: we looked, and there are none. Whoever shows them looks at `build` too: they can be of an
    /// earlier try.
    fn kept<'a>(
        &'a self,
        update: &'a UpdateId,
        version: &'a VersionId,
    ) -> Answer<'a, Option<SideBySide>, KeptPagesError>;
    /// Nothing of this update is left after it. Repeating it does no harm.
    fn remove<'a>(&'a self, update: &'a UpdateId) -> Answer<'a, (), KeptPagesError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideBySide {
    pub update: UpdateId,
    /// The one that people use now.
    pub version: VersionId,
    /// The new one that was compared with it.
    pub build: BuildHash,
    pub differs: Differs,
}

/// What a person has to judge.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Differs {
    /// By the name of the journey and the number of the step. Two pairs are never the same.
    pub pairs: Vec<PagePair>,
    /// Where else a page looks different, and is not in `pairs` because there was no room for it.
    pub left_out: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagePair {
    /// Such as "journey check, step 2, on /messages". No word in it comes from a version.
    pub place: String,
    /// The old app with the wish: what people use now.
    pub old: KeptPage,
    /// The new app with the wish.
    pub new: KeptPage,
}

/// One page and its style files, as they were recorded. **It is hostile.** `Debug` shows only sizes, so
/// that no log has a page.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptPage {
    /// Where it was, so that its style files are found. A version can have chosen it.
    pub address: Route,
    pub html: String,
    /// By the address that the page or another file asks for.
    pub styles: BTreeMap<Route, String>,
}

impl KeptPage {
    /// What the limit counts.
    pub fn bytes(&self) -> usize {
        let styles = self.styles.iter();
        let styles = styles.map(|(address, text)| address.as_str().len() + text.len());
        self.html.len() + styles.sum::<usize>()
    }
}

impl fmt::Debug for KeptPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (bytes, styles) = (self.bytes(), self.styles.len());
        write!(f, "KeptPage({bytes} bytes, {styles} style files)")
    }
}

/// It names no content.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeptPagesError {
    #[error("the kept pages cannot be read: {why}")]
    Damaged { why: String },
    #[error("the kept pages cannot be reached: {why}")]
    Failed { why: String },
}
