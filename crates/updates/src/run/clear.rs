//! After the switch, or after an update that was stopped: what nobody needs any more goes away.

use super::record::{Going, Halt, not_now};
use super::tries::made_by;
use super::used::{Uses, carried_over, is_accepted, may_come_back, uses};
use super::{How, Now, Updates};
use crate::plan::{Event, Versions, left_behind, result, sharing_of_new_build};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::access::PersonAccess;
use yours_core::ids::{PersonId, VersionId};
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

/// The versions as they were at the switch. Everybody has moved since then, but the update knows who used
/// what. An old version without a build is settled: only one whose new build passed loses it.
fn at_the_switch(record: &UpdateRecord, rows: &[VersionRecord]) -> Result<Versions, Halt> {
    let has_build = |id: &VersionId| rows.iter().any(|row| row.id == *id && row.build.is_some());
    let used = record.used_before.iter();
    let used: Uses = used
        .filter(|(_, before)| has_build(&before.version))
        .map(|(person, before)| (person.clone(), before.version.clone()))
        .collect();
    let all = carried_over(rows, &used, &record.to).map_err(not_now)?;
    Versions::new(all).map_err(not_now)
}

/// The new builds that people can use, by the ID of the old one.
fn successors(record: &UpdateRecord, rows: &[VersionRecord], made: &Made) -> Result<Made, Halt> {
    if record.state != UpdateState::Done {
        return Ok(Made::new());
    }
    let versions = at_the_switch(record, rows)?;
    let passed = |old: &VersionId| {
        let row = rows.iter().find(|row| row.id == *old);
        let is_settled = row.is_some_and(|row| row.build.is_none());
        is_settled || result(record, &versions, old) == Some(VersionResult::Passed)
    };
    let all = made.iter().filter(|(old, _)| passed(old));
    Ok(all.map(|(old, new)| (old.clone(), new.clone())).collect())
}

/// Everything that somebody uses, tries or can come back to, and what it is built on.
fn needed(
    rows: &[VersionRecord],
    everyone: &[(PersonId, PersonAccess)],
    successors: &Made,
) -> BTreeSet<VersionId> {
    let now = uses(everyone);
    let trials = everyone.iter().filter_map(|(_, access)| {
        let trial = access.stored_trial()?;
        Some(trial.version.clone())
    });
    let mut open: Vec<_> = trials.collect();
    open.extend(now.values().cloned());
    open.extend(successors.values().cloned());
    let old = rows.iter().filter(|row| !successors.contains_key(&row.id));
    let old = old.filter(|row| row.sharing == Sharing::Shared || may_come_back(row, &now));
    open.extend(old.map(|row| row.id.clone()));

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
        let rows = self.parts.ledger.versions().await.map_err(not_now)?;
        let made = made_in(&going.record)?;
        let successors = successors(&going.record, &rows, &made)?;
        // First of all, so that nobody goes back to one of them meanwhile.
        self.mark_left_behind(&going.record, &rows).await?;
        self.offer_to_share(&rows, &successors).await?;
        let cleared = self.parts.copier.clear(&going.record.id).await;
        cleared.map_err(not_now)?;

        for (old, new) in &made {
            if !successors.contains_key(old) {
                self.retire_version(new).await?;
            }
        }
        self.retire_unused(&rows, &made, &successors).await?;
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

    async fn mark_left_behind(
        &self,
        record: &UpdateRecord,
        rows: &[VersionRecord],
    ) -> Result<(), Halt> {
        if record.state != UpdateState::Done {
            return Ok(());
        }
        let left = left_behind(record, &at_the_switch(record, rows)?);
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

    async fn retire_unused(
        &self,
        rows: &[VersionRecord],
        made: &Made,
        successors: &Made,
    ) -> Result<(), Halt> {
        let everyone = self.parts.live.everyone(&World::Live).await;
        let needed = needed(rows, &everyone.map_err(not_now)?, successors);
        let is_new = |id| made.values().any(|new| new == id);
        let mut unused: Vec<_> = rows
            .iter()
            .filter(|row| row.build.is_some() && is_accepted(row))
            .filter(|row| !is_new(&row.id) && !needed.contains(&row.id))
            .collect();
        unused.sort_by_key(|row| std::cmp::Reverse(depth(rows, row)));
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
