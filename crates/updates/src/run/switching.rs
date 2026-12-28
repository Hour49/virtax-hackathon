//! The last look before the switch, and the switch.

use super::Updates;
use super::record::{Going, Halt, after, not_now};
use super::used::{uses, without_those_who_lost_it};
use crate::plan::Event;
use crate::switch::{Ended, Order};
use yours_core::ids::OperationId;
use yours_core::serves::World;
use yours_core::version::UsedBefore;

impl Updates {
    /// Stores who uses which version, so that the router can tell those who could not come along, and the clearing up knows who
    /// counted.
    pub(super) async fn prepare(&self, going: &mut Going) -> Result<(), Halt> {
        let everyone = self.parts.live.everyone(&World::Live).await;
        let everyone = everyone.map_err(not_now)?;
        let ledger = &self.parts.ledger;
        let rows = ledger.versions().await.map_err(not_now)?;
        let wishes = ledger.shared_wishes().await.map_err(not_now)?;
        let used = uses(&everyone);
        let used = without_those_who_lost_it(used, &rows, &wishes, Some(&going.versions));
        let used = everyone.into_iter().filter_map(|(person, access)| {
            let before = UsedBefore {
                version: used.get(&person)?.clone(),
                last_epoch: access.last_epoch(),
            };
            Some((person, before))
        });
        let used = used.collect();
        let alone = self.alone_with(going).await.map_err(not_now)?;
        let mut next = after(going, &[Event::Prepared]).map_err(not_now)?;
        next.used_before = used;
        self.store(&alone, going, next).await.map_err(not_now)
    }

    pub(super) async fn switch(&self, going: &mut Going) -> Result<(), Halt> {
        let live = self.parts.release.live(&World::Live).await;
        if live.map_err(not_now)?.release != going.record.from {
            // The switch would see that too, but only after it has changed the live database.
            let why = "the release that this update replaces is not live any more";
            return Err(Halt::Stop(why.to_owned()));
        }
        let release = self.release(&going.record.to).await?;
        // Somebody may have moved since then.
        self.prepare(going).await?;
        let order = Order {
            update: going.record.id.clone(),
            operation: OperationId::random(&*self.parts.ids),
            versions: going.versions.clone(),
            migrations: release.migrations,
        };
        match self.parts.switcher.switch(&order).await.map_err(not_now)? {
            Ended::NewRelease => Ok(()),
            // The switcher has stopped the update already, and does not say why.
            Ended::OldRelease { why } => match self.going_on().await.map_err(not_now)? {
                Some(record) => {
                    let said = self.says_why(record, &why).await;
                    said.map(|_| ()).map_err(not_now)
                }
                None => Ok(()),
            },
            Ended::PutOff { why } => Err(not_now(why)),
            Ended::NotOver { why, .. } => Err(not_now(why)),
        }
    }
}
