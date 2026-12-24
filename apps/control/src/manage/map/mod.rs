//! The live map of versions and machines (spec 03, "The live map").

use super::updates::Results;
use crate::frame::Frame;
use crate::shell::site::{Answered, Site};
use http::{Request, Response, StatusCode};
use std::sync::Arc;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::platform::Capacity;
use yours_core::ports::system::Clock;

/// On `manage.<host>`: the page. `?still` does not load itself again, and `?words` shows the wishes in
/// their own words. Both together: `?still&words`.
pub const MAP: &str = "/map";

/// Everything that the map reaches outside of itself. It only reads.
#[derive(Clone)]
pub struct Outside {
    pub frame: Arc<Frame>,
    pub ledger: Arc<dyn Ledger>,
    /// Says which release is live. The ledger doesn't know it.
    pub release: Arc<dyn ReleaseState>,
    /// The memory of the server, as virtax measures it.
    pub capacity: Arc<dyn Capacity>,
    /// `None`: this profile has no updates.
    pub results: Option<Arc<dyn Results>>,
    pub clock: Arc<dyn Clock>,
}

#[allow(dead_code)] // Until it is built.
pub struct MapPages {
    outside: Outside,
    owners: Vec<PersonId>,
}

impl MapPages {
    pub fn new(outside: Outside, owners: Vec<PersonId>) -> Self {
        Self { outside, owners }
    }
}

/// For every address on `manage` that begins with `MAP`.
impl Site for MapPages {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async {
            let mut answer = Response::new(b"not built yet".to_vec());
            *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
            answer
        })
    }
}
