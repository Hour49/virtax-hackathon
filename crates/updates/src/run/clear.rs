//! After the switch, or after an update that was stopped: what nobody needs any more goes away.

use super::record::{Going, Halt, not_now};
use super::tries::made_by;
use super::used::{Moment, Uses, carried_over, is_accepted, is_replaced, uses};
use super::{How, Now, Updates};
use crate::plan::{Event, Versions, left_behind, result, sharing_of_new_build};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::access::PersonAccess;
use yours_core::ids::{PersonId, ReleaseId, VersionId};
use yours_core::ports::fleet::Retire;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{Sharing, UpdateRecord, UpdateState, VersionRecord, VersionResult};

/// The last build of each version that the update has tried, by the ID of the old one.
type Made = BTreeMap<VersionId, VersionId>;

fn made_in(record: &UpdateRecord) -> Result<Made, Halt> {
    let mut made = Made::new();
    for (old, row) in &record.versions {
        if let Some(tries) = &row.tries {
            let new = made_by(&record.id, old, tries).map_err(not_now)?;
            made.insert(old.clone(), new);
        }
    }
    Ok(made)
}

/// What the ledger and the live database say when the clearing up begins.
struct Found {
    rows: Vec<VersionRecord>,
    everyone: Vec<(PersonId, PersonAccess)>,
}

/// The versions as they were at the switch. Everybody has moved since then, but the update knows who used
/// what. An old version without a build is settled: only one whose new build passed loses it.
fn at_the_switch(record: &UpdateRecord, found: &Found) -> Result<Versions, Halt> {
    let rows = &found.rows;
    let has_build = |id: &VersionId| rows.iter().any(|row| row.id == *id && row.build.is_some());
    let used = record.used_before.iter();
    let used: Uses = used
        .filter(|(_, before)| has_build(&before.version))
        .map(|(person, before)| (person.clone(), before.version.clone()))
        .collect();
    let moment = Moment {
        from: &record.from,
        to: &record.to,
        uses: &used,
        everyone: &found.everyone,
    };
    let all = carried_over(rows, &moment).map_err(not_now)?;
    Versions::new(all).map_err(not_now)
}

/// The new builds that people can use, by the ID of the old one.
fn successors(record: &UpdateRecord, found: &Found, made: &Made) -> Result<Made, Halt> {
    if record.state != UpdateState::Done {
        return Ok(Made::new());
    }
    let versions = at_the_switch(record, found)?;
    let passed = |old: &VersionId| {
        let row = found.rows.iter().find(|row| row.id == *old);
        let is_settled = row.is_some_and(|row| row.build.is_none());
        is_settled || result(record, &versions, old) == Some(VersionResult::Passed)
    };
    let all = made.iter().filter(|(old, _)| passed(old));
    Ok(all.map(|(old, new)| (old.clone(), new.clone())).collect())
}

/// Everything that somebody uses or tries, every accepted version that no newer one has replaced, and
/// what these are built on. `rows` has no new build that failed.
fn needed(
    rows: &[VersionRecord],
    everyone: &[(PersonId, PersonAccess)],
    live: &ReleaseId,
    successors: &Made,
) -> BTreeSet<VersionId> {
    let trials = everyone.iter().filter_map(|(_, access)| {
        let trial = access.stored_trial()?;
        Some(trial.version.clone())
    });
    let mut open: Vec<_> = trials.collect();
    open.extend(uses(everyone).into_values());
    open.extend(successors.values().cloned());
    let kept = rows.iter().filter(|row| {
        is_accepted(row) && !successors.contains_key(&row.id) && !is_replaced(row, rows, live)
    });
    open.extend(kept.map(|row| row.id.clone()));

    let mut needed = BTreeSet::new();
    while let Some(id) = open.pop() {
        let row = rows.iter().find(|row| row.id == id);
        if let Some(AppVersion::Wish(parent)) = row.map(|row| &row.parent) {
            open.extend((!needed.contains(parent)).then(|| parent.clone()));
        }
        needed.insert(id);
    }
    needed
}

/// How many versions this one is built on. A child goes before its parent: if the program ends in
/// between, nothing is left that is built on something that is gone.
fn depth(rows: &[VersionRecord], of: &VersionRecord) -> usize {
    let (mut depth, mut row) = (0, Some(of));
    while let Some(AppVersion::Wish(parent)) = row.map(|row| &row.parent)
        && depth < rows.len()
    {
        depth += 1;
        row = rows.iter().find(|row| row.id == *parent);
    }
    depth
}

impl Updates {
    /// All of it can be repeated, and `cleared_up` comes last.
    pub(super) async fn clear_up(&self, going: &mut Going) -> Result<Now, Halt> {
        let everyone = self.parts.live.everyone(&World::Live).await;
        let rows = self.parts.ledger.versions().await.map_err(not_now)?;
        let everyone = everyone.map_err(not_now)?;
        let found = Found { rows, everyone };
        let made = made_in(&going.record)?;
        let successors = successors(&going.record, &found, &made)?;
        // First of all, so that nobody goes back to one of them meanwhile.
        self.mark_left_behind(&going.record, &found).await?;
        self.offer_to_share(&found.rows, &successors).await?;
        let cleared = self.parts.copier.clear(&going.record.id).await;
        cleared.map_err(not_now)?;

        for (old, new) in &made {
            if !successors.contains_key(old) {
                self.retire_version(new).await?;
            }
        }
        self.retire_unused(&going.record, &made, &successors)
            .await?;
        let how = match &going.record.why_stopped {
            _ if going.record.state == UpdateState::Done => How::Switched,
            why => {
                self.retire_the_release(&going.record).await?;
                let why = why.clone().unwrap_or_default();
                How::Stopped { why }
            }
        };
        let told = self.tell(going, &[Event::ClearedUp]).await;
        told.map_err(not_now)?;
        let update = going.record.id.clone();
        Ok(Now::Over { update, how })
    }

    async fn mark_left_behind(&self, record: &UpdateRecord, found: &Found) -> Result<(), Halt> {
        if record.state != UpdateState::Done {
            return Ok(());
        }
        let left = left_behind(record, &at_the_switch(record, found)?);
        let rows = &found.rows;
        let marked = rows
            .iter()
            .filter(|row| left.contains(&row.id) && !row.cannot_start);
        for row in marked {
            let row = VersionRecord {
                cannot_start: true,
                ..row.clone()
            };
            let saved = self.parts.ledger.save_version(&row).await;
            saved.map_err(not_now)?;
        }
        Ok(())
    }

    /// Nobody has approved the new code yet.
    async fn offer_to_share(&self, rows: &[VersionRecord], successors: &Made) -> Result<(), Halt> {
        let row = |id: &VersionId| rows.iter().find(|row| row.id == *id);
        for (old, new) in successors {
            let (Some(old), Some(new)) = (row(old), row(new)) else {
                continue;
            };
            let sharing = sharing_of_new_build(old.sharing, false);
            if new.sharing != Sharing::Private || sharing == Sharing::Private {
                continue;
            }
            let row = VersionRecord {
                sharing,
                ..new.clone()
            };
            let saved = self.parts.ledger.save_version(&row).await;
            saved.map_err(not_now)?;
        }
        Ok(())
    }

    /// Asks again who uses what: people are back in, and somebody may have begun to try a version.
    async fn retire_unused(
        &self,
        record: &UpdateRecord,
        made: &Made,
        successors: &Made,
    ) -> Result<(), Halt> {
        let live = match record.state {
            UpdateState::Done => &record.to,
            UpdateState::Planned
            | UpdateState::Copied
            | UpdateState::Migrated
            | UpdateState::VersionsTested
            | UpdateState::Ready
            | UpdateState::Switching
            | UpdateState::Stopped => &record.from,
        };
        let failed: BTreeSet<_> = made
            .iter()
            .filter(|(old, _)| !successors.contains_key(*old))
            .map(|(_, new)| new)
            .collect();
        let mut rows = self.parts.ledger.versions().await.map_err(not_now)?;
        rows.retain(|row| !failed.contains(&row.id));
        let everyone = self.parts.live.everyone(&World::Live).await;
        let needed = needed(&rows, &everyone.map_err(not_now)?, live, successors);
        let mut unused: Vec<_> = rows
            .iter()
            .filter(|row| row.build.is_some() && is_accepted(row) && !needed.contains(&row.id))
            .collect();
        unused.sort_by_key(|row| std::cmp::Reverse(depth(&rows, row)));
        for row in unused {
            self.retire_version(&row.id).await?;
        }
        Ok(())
    }

    /// It never became the live one, unless somebody else switched to it.
    async fn retire_the_release(&self, record: &UpdateRecord) -> Result<(), Halt> {
        let live = self.parts.release.live(&World::Live).await;
        if live.map_err(not_now)?.release == record.to {
            return Ok(());
        }
        let release = Retire::Release(record.to.clone());
        let retired = self.parts.fleet.retire(&release).await;
        retired.map_err(not_now)?;
        let dropped = self.parts.copier.drop_school(&record.to).await;
        dropped.map_err(not_now)
    }
}
