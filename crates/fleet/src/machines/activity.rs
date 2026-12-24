use super::coordinator::{Coordinator, lock};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use yours_core::ids::MachineId;
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::FleetError;
use yours_core::time::Time;

pub(super) struct Activity {
    pub open: usize,
    pub last_used: Time,
}

#[derive(Default)]
pub(super) struct Leases {
    activity: Mutex<BTreeMap<MachineId, Activity>>,
    returned: Notify,
}

impl Leases {
    pub fn forget(&self, id: &MachineId) {
        lock(&self.activity).remove(id);
    }

    fn open(&self, id: &MachineId) -> usize {
        lock(&self.activity)
            .get(id)
            .map_or(0, |activity| activity.open)
    }

    pub async fn drain(&self, rows: &[MachineRecord], limit: Duration) {
        let wait = async {
            loop {
                let returned = self.returned.notified();
                // The coordinator admits one waiter; notify_one retains early returns.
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
    pub fn open(&self, id: &MachineId) -> usize {
        lock(&self.leases.activity)
            .get(id)
            .map_or(0, |activity| activity.open)
    }

    pub fn last_used(&self, row: &mut MachineRecord) {
        if let Some(activity) = lock(&self.leases.activity).get(&row.id) {
            row.last_used = activity.last_used;
        }
    }

    pub fn hold(self: &Arc<Self>, row: &MachineRecord) -> Lease {
        let mut activity = lock(&self.leases.activity);
        let used = activity.entry(row.id.clone()).or_insert(Activity {
            open: 0,
            last_used: row.last_used,
        });
        used.open += 1;
        let (this, id) = (self.clone(), row.id.clone());
        let workspace = matches!(row.purpose, Purpose::Workspace { .. });
        Lease::new(id.clone(), move |_| {
            // Spec 01 treats abandonment as completion. Capture time here; maintenance
            // persists it under the lifecycle lock, and workspaces are removed promptly.
            let last = {
                let mut activity = lock(&this.leases.activity);
                if let Some(used) = activity.get_mut(&id) {
                    used.open = used.open.saturating_sub(1);
                    if used.open == 0 {
                        used.last_used = this.outside.clock.now();
                    }
                    used.open == 0
                } else {
                    false
                }
            };
            this.leases.returned.notify_one();
            if last
                && workspace
                && let Ok(runtime) = tokio::runtime::Handle::try_current()
            {
                runtime.spawn(async move {
                    // A failed write stays dirty in Activity; the next lifecycle operation
                    // retries it. A workspace row also remains discoverable by tidy.
                    let _ = this.save_return(&id).await;
                });
            }
        })
    }

    async fn save_return(&self, id: &MachineId) -> Result<(), FleetError> {
        let _guard = self.gate.lock().await;
        let Some(mut row) = self.outside.ledger.machine(id).await? else {
            return Ok(());
        };
        if self.open(id) != 0 || row.state == MachineState::Gone {
            return Ok(());
        }
        self.last_used(&mut row);
        self.outside.ledger.save_machine(&row).await?;
        if matches!(row.purpose, Purpose::Workspace { .. }) {
            self.remove_rows(vec![row]).await?;
        }
        Ok(())
    }
}
