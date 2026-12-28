//! Every limit in time is measured with our clock, so a slow server looks like a slow version. Before "we
//! don't know" counts against a version, the plain new app says whether our server is quick enough (spec 05,
//! "Is our server quick enough?").

use super::Updates;
use super::look::plain_new_app;
use super::new_app::owner_checks;
use super::record::{Going, Halt, not_now};
use crate::crawl::{FAIR_SECONDS, MOST_ADDRESSES, look_around};
use std::collections::BTreeSet;
use yours_core::ids::PersonId;
use yours_core::ports::fleet::TestWorld;
use yours_core::version::UpdateRecord;

fn too_slow(why: &str) -> Halt {
    Halt::NotNow(format!(
        "Our server is too slow for a fair test now: {why}."
    ))
}

impl Updates {
    /// Comes before the first "we don't know" of a round is written down. `Err` is always `NotNow`, so the
    /// round is given back. One look is enough for a round.
    pub(super) async fn server_is_quick(&self, going: &mut Going) -> Result<(), Halt> {
        if going.server_is_quick {
            return Ok(());
        }
        let looked = self.look_at_the_speed(&going.record).await;
        // Also after a failure. If this fails too, the next call removes what is left.
        let left = self.retire_worlds(&going.record.id).await;
        match looked.and(left.map_err(not_now)) {
            Ok(()) => {
                going.server_is_quick = true;
                Ok(())
            }
            // Nobody knows how quick the server is, and that is no reason to stop the update.
            Err(Halt::NotNow(why) | Halt::Unclear(why) | Halt::Stop(why)) => Err(Halt::NotNow(why)),
        }
    }

    async fn look_at_the_speed(&self, record: &UpdateRecord) -> Result<(), Halt> {
        // The machines of the version could be what makes the server slow.
        self.retire_worlds(&record.id).await.map_err(not_now)?;
        let release = self.release(&record.to).await?;
        let base = self.base(&record.to).await?;
        let base = base.ok_or_else(|| not_now("the new release has no base"))?;
        let wanted = plain_new_app(&release, base, &owner_checks(&release));
        let world = self.world(record, &wanted).await.map_err(not_now)?;
        self.looks_quick(&world, &wanted.people, &release.endless_pages)
            .await
    }

    /// Each of them looks around in the plain new app that runs in this world, one after the other.
    pub(super) async fn looks_quick(
        &self,
        world: &TestWorld,
        people: &[PersonId],
        endless: &BTreeSet<String>,
    ) -> Result<(), Halt> {
        let (observations, clock) = (&*self.parts.observations, &*self.parts.clock);
        for person in people {
            let begin = clock.now();
            let look = look_around(observations, clock, &world.app, person, endless).await;
            let look = look.map_err(not_now)?;
            let seconds = clock.now().since(begin);
            if seconds > FAIR_SECONDS {
                return Err(too_slow(&format!(
                    "the plain new app took {seconds} seconds for one person, and {FAIR_SECONDS} is the most"
                )));
            }
            // In good time, only a page without an answer or too many addresses end it early.
            if !look.saw_all && look.pages.len() < MOST_ADDRESSES {
                return Err(too_slow("a page of the plain new app gave no answer"));
            }
        }
        Ok(())
    }
}
