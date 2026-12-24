//! The owner begins an update, sees how far it is, and stops it (spec 03, "The owner's page about updates").

use crate::frame::Frame;
use crate::shell::site::{Answered, Site};
use crate::updates::OwnersUpdate;
use http::{Request, Response, StatusCode};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::system::Clock;
use yours_core::version::UpdateRecord;
use yours_updates::run::{NotDone, Stands, Updates};

/// On `manage.<host>`: the page.
pub const UPDATES: &str = "/updates";
/// `POST` with the field `RELEASE`.
pub const BEGIN: &str = "/updates/begin";
/// `POST`.
pub const STOP: &str = "/updates/stop";
/// `POST`: go on without an answer.
pub const GO_ON: &str = "/updates/go-on";
/// The field with the ID of the release.
pub const RELEASE: &str = "release";

/// How the versions of an update stand. `Updates` is the real one.
pub trait Results: Send + Sync {
    fn results<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone>;
}

impl Results for Updates {
    fn results<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone> {
        Box::pin(Updates::results(self, update))
    }
}

/// Everything that the page reaches outside of itself.
#[derive(Clone)]
pub struct Outside {
    pub frame: Arc<Frame>,
    pub ledger: Arc<dyn Ledger>,
    pub work: Arc<OwnersUpdate>,
    pub results: Arc<dyn Results>,
    /// The same as the work has.
    pub clock: Arc<dyn Clock>,
}

pub struct UpdatePages {
    #[expect(dead_code, reason = "the page is not built yet")]
    outside: Outside,
    #[expect(dead_code, reason = "the page is not built yet")]
    owners: Vec<PersonId>,
}

impl UpdatePages {
    pub fn new(outside: Outside, owners: Vec<PersonId>) -> Self {
        Self { outside, owners }
    }
}

/// For every address on `manage` that begins with `UPDATES`.
impl Site for UpdatePages {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async {
            let mut answer = Response::new(Vec::new());
            *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
            answer
        })
    }
}
