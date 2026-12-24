//! Reads the owner's releases from a folder on our server (spec 05, "Where a release comes from").

use std::path::PathBuf;
use yours_core::Answer;
use yours_core::ids::ReleaseId;
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};

/// We read no more of a file than this. The source of an app is only hashed, whatever its size is.
pub const MOST_BYTES: u64 = 1024 * 1024;

/// Each release has a folder in it, and that one's name is the SHA-256 of the `release.json` inside. It is
/// read again each time. An error names the rule and the file or field, and shows no content.
pub struct ReleaseFolder {
    #[expect(dead_code, reason = "reading is not built yet")]
    folder: PathBuf,
}

impl ReleaseFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}

impl Releases for ReleaseFolder {
    fn release<'a>(&'a self, _: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        let why = "reading a release is not built yet".to_owned();
        Box::pin(async { Err(ReleaseError::Failed { why }) })
    }
}
