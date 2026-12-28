//! Which versions an update carries over, and who uses them.

use super::{NotDone, Updates};
use crate::plan::{InUse, Versions};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::access::PersonAccess;
use yours_core::ids::{FamilyId, PersonId, ReleaseId, VersionId};
use yours_core::ports::ledger::LedgerError;
use yours_core::serves::{AppVersion, World};
use yours_core::sharing::SharedWish;
use yours_core::version::{UpdateRecord, VersionRecord, WishState};

/// Which version each person uses. Whoever is not in it is on the main app.
pub(super) type Uses = BTreeMap<PersonId, VersionId>;

pub(super) fn uses(everyone: &[(PersonId, PersonAccess)]) -> Uses {
    let its = |(person, access): &(PersonId, PersonAccess)| match access.version() {
        AppVersion::Main => None,
        AppVersion::Wish(version) => Some((person.clone(), version.clone())),
    };
    everyone.iter().filter_map(its).collect()
}

/// Takes out whoever may not use the change of somebody else any more, because an owner has said no to that (spec 13). Their row
/// still names it, and the router gives them the normal app. **So what they have saved must not decide whether its author gets the
/// new build,** and nothing is built for them.
///
/// `tested`: the versions that the tests went by. Whoever counted there stays in, because the switch goes by the same ones, and the
/// no can have come after that look.
pub(super) fn without_those_who_lost_it(
    mut uses: Uses,
    rows: &[VersionRecord],
    wishes: &[SharedWish],
    tested: Option<&Versions>,
) -> Uses {
    let back = wishes.iter().filter(|wish| wish.is_taken_back());
    let back: BTreeSet<&FamilyId> = back.map(|wish| &wish.family).collect();
    uses.retain(|person, version| {
        let row = rows.iter().find(|row| row.id == *version);
        let is_out = row.is_some_and(|row| row.author != *person && back.contains(&row.family));
        let info = tested.and_then(|versions| versions.get(version));
        !is_out || info.is_some_and(|info| info.people.contains(person))
    });
    uses
}

/// The user said yes to it.
pub(super) fn is_accepted(row: &VersionRecord) -> bool {
    match row.state {
        WishState::Accepted | WishState::Live => true,
        WishState::Asked
        | WishState::Sorted
        | WishState::NotBuilt
        | WishState::Building
        | WishState::Checking
        | WishState::Trying
        | WishState::Refused => false,
    }
}

fn is_for(row: &VersionRecord, release: &ReleaseId) -> bool {
    row.build
        .as_ref()
        .is_some_and(|build| build.release == *release)
}

/// A newer version of the same wish is accepted and runs on the live release, and this one does not. An
/// earlier update has made it, and nobody goes back from it.
pub(super) fn is_replaced(row: &VersionRecord, rows: &[VersionRecord], live: &ReleaseId) -> bool {
    let is_newer = |other: &VersionRecord| {
        other.family == row.family && is_accepted(other) && is_for(other, live)
    };
    !is_for(row, live) && rows.iter().any(is_newer)
}

/// Where an update begins and ends, and who uses what between them.
pub(super) struct Moment<'a> {
    pub from: &'a ReleaseId,
    pub to: &'a ReleaseId,
    pub uses: &'a Uses,
    pub everyone: &'a [(PersonId, PersonAccess)],
}

/// Somebody went back to it just while an update was clearing up. Nothing can be carried over.
fn has_lost_its_build(id: &VersionId, rows: &[VersionRecord]) -> bool {
    let row = rows.iter().find(|row| row.id == *id);
    row.is_some_and(|row| row.build.is_none())
}

/// The versions that go to the new release, from the rows of the ledger: those that somebody uses, all
/// that are accepted, because the author may come back to them, and all that these are built on. What the
/// update itself has built is of the new release already, so it is none of them. A version without a build is
/// left out, and whoever uses it gets the main app. If another one is built on it, the ledger is damaged.
pub(super) fn carried_over(
    rows: &[VersionRecord],
    moment: &Moment<'_>,
) -> Result<BTreeMap<VersionId, InUse>, LedgerError> {
    let mut people: BTreeMap<VersionId, BTreeSet<PersonId>> = BTreeMap::new();
    let uses = moment.uses.iter();
    for (person, version) in uses.filter(|(_, version)| !has_lost_its_build(version, rows)) {
        let its = people.entry(version.clone()).or_default();
        its.insert(person.clone());
    }
    let accepted = rows
        .iter()
        .filter(|row| row.build.is_some() && !is_for(row, moment.to) && is_accepted(row));
    for row in accepted.filter(|row| !is_replaced(row, rows, moment.from)) {
        let its = people.entry(row.id.clone()).or_default();
        // Somebody who has left the school has no records to look for.
        let is_there = moment.everyone.iter().any(|(id, _)| *id == row.author);
        its.extend(is_there.then(|| row.author.clone()));
    }
    let mut all = BTreeMap::new();
    while let Some((id, people_of_it)) = people.pop_first() {
        let row = rows.iter().find(|row| row.id == id);
        let row = row.ok_or(LedgerError::Missing)?;
        let build = row.build.as_ref().ok_or_else(|| LedgerError::Damaged {
            why: format!("something is built on the version {id}, and it has no build"),
        })?;
        if let AppVersion::Wish(parent) = &row.parent
            && !all.contains_key(parent)
        {
            people.entry(parent.clone()).or_default();
        }
        let in_use = InUse {
            parent: row.parent.clone(),
            build: build.hash.clone(),
            people: people_of_it,
        };
        all.insert(id, in_use);
    }
    Ok(all)
}

impl Updates {
    /// The versions as they are used now.
    pub(super) async fn versions(&self, record: &UpdateRecord) -> Result<Versions, NotDone> {
        let everyone = self.parts.live.everyone(&World::Live).await?;
        let rows = self.parts.ledger.versions().await?;
        let wishes = self.parts.ledger.shared_wishes().await?;
        let uses = without_those_who_lost_it(uses(&everyone), &rows, &wishes, None);
        let moment = Moment {
            from: &record.from,
            to: &record.to,
            uses: &uses,
            everyone: &everyone,
        };
        Ok(Versions::new(carried_over(&rows, &moment)?)?)
    }
}
