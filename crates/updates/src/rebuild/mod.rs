//! Rebuilding a version on a new release: merge first, then the AI.
//!
//! One call is one try. The run of the update counts them and tests what comes out (spec 05, "Build every
//! version again").

#[cfg_attr(not(test), expect(dead_code))] // Until the code is written.
mod blocks;
#[cfg_attr(not(test), expect(dead_code))]
mod merge;

use std::sync::Arc;
use yours_core::Answer;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Workspace;
use yours_core::ports::updates::{BuildAgain, BuiltAgain, NoBuild, TryOrder};
use yours_core::ports::versions::Rebuild;

/// All that a try works with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    pub workspace: Arc<dyn Workspace>,
    pub rebuild: Arc<dyn Rebuild>,
}

/// The real side of `BuildAgain`. It remembers nothing between two calls.
pub struct Rebuilder {
    #[expect(dead_code)] // Until the code is written.
    ports: Ports,
}

impl Rebuilder {
    pub fn new(ports: Ports) -> Self {
        Self { ports }
    }
}

impl BuildAgain for Rebuilder {
    fn one_try<'a>(&'a self, _: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        let why = "not written yet".to_owned();
        Box::pin(async { Err(NoBuild::NotNow { why }) })
    }
}
