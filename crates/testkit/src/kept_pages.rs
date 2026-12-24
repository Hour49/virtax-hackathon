//! The kept pages in memory. Rows are JSON, as a real store keeps them.

use crate::fault::Faults;
use crate::lock;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use yours_core::Answer;
use yours_core::ids::{UpdateId, VersionId};
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError, SideBySide};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeptCall {
    Keep,
    Read,
    Remove,
}

/// The fake of `KeptPages`. A planned failure changes nothing.
#[derive(Default)]
pub struct FakeKeptPages {
    rows: Mutex<BTreeMap<(UpdateId, VersionId), Value>>,
    pub faults: Faults<KeptCall, KeptPagesError>,
}

fn damaged(error: &serde_json::Error) -> KeptPagesError {
    let why = error.to_string();
    KeptPagesError::Damaged { why }
}

impl FakeKeptPages {
    /// Everything that is there, of all updates.
    pub fn all(&self) -> Vec<SideBySide> {
        let rows = lock(&self.rows);
        let rows = rows.values().cloned();
        rows.filter_map(|row| serde_json::from_value(row).ok())
            .collect()
    }

    fn call(&self, call: KeptCall) -> Result<(), KeptPagesError> {
        self.faults.take(&call).map_or(Ok(()), Err)
    }
}

impl KeptPages for FakeKeptPages {
    fn keep<'a>(&'a self, pages: &'a SideBySide) -> Answer<'a, (), KeptPagesError> {
        Box::pin(async move {
            self.call(KeptCall::Keep)?;
            let row = serde_json::to_value(pages).map_err(|error| damaged(&error))?;
            let key = (pages.update.clone(), pages.version.clone());
            lock(&self.rows).insert(key, row);
            Ok(())
        })
    }

    fn kept<'a>(
        &'a self,
        update: &'a UpdateId,
        version: &'a VersionId,
    ) -> Answer<'a, Option<SideBySide>, KeptPagesError> {
        Box::pin(async move {
            self.call(KeptCall::Read)?;
            let row = lock(&self.rows)
                .get(&(update.clone(), version.clone()))
                .cloned();
            row.map(serde_json::from_value)
                .transpose()
                .map_err(|error| damaged(&error))
        })
    }

    fn remove<'a>(&'a self, update: &'a UpdateId) -> Answer<'a, (), KeptPagesError> {
        Box::pin(async move {
            self.call(KeptCall::Remove)?;
            lock(&self.rows).retain(|(of, _), _| of != update);
            Ok(())
        })
    }
}
