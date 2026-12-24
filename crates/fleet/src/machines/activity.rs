//! Who uses which machine at this moment, and since when nobody does.

use super::coordinator::{Coordinator, Key, lock};
use super::locks::Names;
use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use yours_core::ids::MachineId;
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::FleetError;
use yours_core::time::Time;

struct Activity {
    open: usize,
    last_used: Time,
}

#[derive(Default)]
pub(super) struct Leases {
    activity: Mutex<BTreeMap<MachineId, Activity>>,
    /// Where a request looks first. The ledger says if it is still right.
    known: Mutex<BTreeMap<Key, MachineId>>,
    returned: Notify,
}

impl Leases {
    pub fn known(&self, key: &Key) -> Option<MachineId> {
        lock(&self.known).get(key).cloned()
    }

    pub fn remember(&self, key: &Key, id: &MachineId) {
        lock(&self.known).insert(key.clone(), id.clone());
    }

    pub fn forget(&self, id: &MachineId) {
        lock(&self.activity).remove(id);
        lock(&self.known).retain(|_, known| known != id);
    }

    pub fn open(&self, id: &MachineId) -> usize {
        lock(&self.activity).get(id).map_or(0, |used| used.open)
    }

    fn begin(&self, row: &MachineRecord) {
        let mut activity = lock(&self.activity);
        let used = activity.entry(row.id.clone()).or_insert(Activity {
            open: 0,
            last_used: row.last_used,
        });
        used.open += 1;
    }

    /// Nothing happens for a machine that was forgotten: it is gone, and another one took its place.
    fn end(&self, id: &MachineId, now: Time) {
        if let Some(used) = lock(&self.activity).get_mut(id) {
            used.open = used.open.saturating_sub(1);
            if used.open == 0 {
                used.last_used = now;
            }
        }
        self.returned.notify_waiters();
    }

    /// Waits until nobody uses these machines, but not longer than `limit`. Whoever calls it has made
    /// sure that no new lease begins.
    pub async fn drain(&self, rows: &[MachineRecord], limit: Duration) {
        let wait = async {
            loop {
                let mut returned = pin!(self.returned.notified());
                // A lease that comes back from here on is not missed.
                returned.as_mut().enable();
                if rows.iter().all(|row| {
                    matches!(row.state, MachineState::Retiring | MachineState::Gone)
                        || self.open(&row.id) == 0
                }) {
                    break;
                }
                returned.await;
            }
        };
        let _ = tokio::time::timeout(limit, wait).await;
    }
}

impl Coordinator {
    pub fn last_used(&self, row: &mut MachineRecord) {
        if let Some(activity) = lock(&self.leases.activity).get(&row.id) {
            row.last_used = activity.last_used;
        }
    }

    /// Counts the lease before anybody gets it. The caller holds the names of this machine, so
    /// nobody is just putting it to sleep.
    pub fn hold(self: &Arc<Self>, row: &MachineRecord) -> Lease {
        self.leases.begin(row);
        let (this, row) = (self.clone(), row.clone());
        Lease::new(row.id.clone(), move |_| {
            // A lease that was given up counts as finished too (spec 01).
            this.leases.end(&row.id, this.outside.clock.now());
            if matches!(row.purpose, Purpose::Workspace { .. })
                && let Ok(runtime) = tokio::runtime::Handle::try_current()
            {
                // If it fails, the regular work finds the row.
                runtime.spawn(async move { this.end_workspace(row).await });
            }
        })
    }

    async fn end_workspace(&self, row: MachineRecord) -> Result<(), FleetError> {
        let (held, _) = self.enter(Names::of(&row)).await?;
        match self.outside.ledger.machine(&row.id).await? {
            Some(row) if row.state != MachineState::Gone => self.remove(&held, &row).await,
            Some(_) | None => Ok(()),
        }
    }
}
