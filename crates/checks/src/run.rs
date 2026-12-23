//! The only door into this crate.

use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckError, CheckRun, Checks, Observations};

/// Runs checks through `Observations`. It holds no session, pass, clock or network code, and logs
/// nothing.
pub struct Runner;

impl Runner {
    /// Reads the app's names and the test people from `contracts/`. Both files are built in.
    pub fn new(_: Arc<dyn Observations>) -> Result<Self, serde_json::Error> {
        Ok(Self)
    }
}

/// Not written yet: the tests in `tests/checks` say what it must do.
impl Checks for Runner {
    fn run<'a>(
        &'a self,
        _: &'a Check,
        _: Option<&'a FamilyId>,
        _: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async { Err(CheckError::BadCheck { why: String::new() }) })
    }
}
