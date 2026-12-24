//! `Observations`: visits to the app of a test world, for checks and for the tests of an update.
//!
//! It stands next to the router and uses its rules for forms and headers, so that they exist once. The
//! operations of a visit are written down where every data request is decided, in `crates/access`. So
//! the version can't change the list, and nobody else can put something into it.

use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use yours_access::Access;
use yours_core::Answer;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{MachineId, PersonId, TestWorldId};
use yours_core::ports::guest::{Dialer, PageRequest};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::versions::{Observation, Observations, VisitError};
use yours_core::time::Time;

/// How many operations of one visit are written down. An app that makes more is broken.
pub const MOST_OPERATIONS: usize = 1000;

pub struct Outside {
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    /// The same one as behind the data endpoint.
    pub access: Arc<Access>,
    pub dialer: Arc<dyn Dialer>,
    /// For passes and forms. Waiting uses tokio's time.
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// What the app is told that the time is, in every test world (spec 07).
    pub fixed_time: Time,
    /// These four as in the router.
    pub request_bytes: usize,
    pub answer_bytes: usize,
    pub answer_time: Duration,
    pub form_life: Duration,
}

impl Settings {
    pub fn new(fixed_time: Time) -> Self {
        let router = crate::router::Settings::new("http", "localhost");
        Self {
            fixed_time,
            request_bytes: router.request_bytes,
            answer_bytes: router.answer_bytes,
            answer_time: router.answer_time,
            form_life: router.form_life,
        }
    }
}

/// Use one for the whole program: it remembers the forms that it gave out.
pub struct Visits {
    #[expect(dead_code, reason = "not built yet")]
    outside: Outside,
    #[expect(dead_code, reason = "not built yet")]
    settings: Settings,
}

impl Visits {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self { outside, settings }
    }
}

fn not_built() -> StoreError {
    StoreError::Failed {
        why: "not built yet".to_owned(),
    }
}

impl Observations for Visits {
    fn visit<'a>(
        &'a self,
        _: &'a MachineId,
        _: &'a PersonId,
        _: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async { Err(not_built().into()) })
    }

    fn record<'a>(
        &'a self,
        _: &'a TestWorldId,
        _: &'a PersonId,
        _: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }
}
