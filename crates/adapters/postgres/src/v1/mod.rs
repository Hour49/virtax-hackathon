//! Contract v1: the save transaction, the gate, the access row and extras.

use serde_json::Value;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::release::Migration;
use yours_core::ids::{JobId, PersonId, SaveStep};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, ReleaseState, Saved,
    Session, StoreError, Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::time::Time;

/// The real database adapter. Only its test-facing signatures exist so far.
pub struct Postgres {
    _private: (),
}

fn not_built() -> StoreError {
    StoreError::Failed {
        why: "not built yet: Postgres v1".to_owned(),
    }
}

impl Postgres {
    /// Trusted configuration binds each world to its own database. An absent world must fail
    /// closed. Connection strings are hidden and retain their configured application_name.
    pub async fn connect(_databases: Vec<(World, Secret<String>)>) -> Result<Self, StoreError> {
        Err(not_built())
    }
}

impl LiveStore for Postgres {
    fn read<'a>(&'a self, _: &'a Arrived, _: &'a Read, _: Time) -> Answer<'a, Value, DataError> {
        Box::pin(async { Err(not_built().into()) })
    }

    fn save<'a>(
        &'a self,
        _: &'a Arrived,
        _: SaveStep,
        _: &'a Write,
        _: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async { Err(not_built().into()) })
    }

    fn record<'a>(
        &'a self,
        _: &'a World,
        _: &'a PersonId,
        _: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn access<'a>(
        &'a self,
        _: &'a World,
        _: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn everyone<'a>(
        &'a self,
        _: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn change_access<'a>(
        &'a self,
        _: &'a World,
        _: &'a PersonId,
        _: &'a AccessChange,
        _: Time,
    ) -> Answer<'a, PersonAccess, ChangeError> {
        Box::pin(async { Err(not_built().into()) })
    }

    fn add_session<'a>(&'a self, _: &'a Session) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn session<'a>(
        &'a self,
        _: &'a Secret<String>,
        _: Time,
    ) -> Answer<'a, Option<Session>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn end_session<'a>(&'a self, _: &'a Secret<String>) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn add_job<'a>(&'a self, _: &'a Job) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn finish_job<'a>(&'a self, _: &'a JobId) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }
}

impl ReleaseState for Postgres {
    fn live<'a>(&'a self, _: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn gate<'a>(&'a self, _: &'a World) -> Answer<'a, Gate, StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn close_gate<'a>(&'a self, _: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn open_gate<'a>(&'a self, _: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn migrate<'a>(&'a self, _: &'a World, _: &'a [Migration]) -> Answer<'a, (), StoreError> {
        Box::pin(async { Err(not_built()) })
    }

    fn switch<'a>(&'a self, _: &'a World, _: &'a Switch) -> Answer<'a, (), SwitchError> {
        Box::pin(async { Err(not_built().into()) })
    }
}
