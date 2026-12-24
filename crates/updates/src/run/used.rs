//! Which versions an update carries over, and who uses them.

use super::{NotDone, Updates};
use crate::plan::{InUse, Versions};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::access::PersonAccess;
use yours_core::ids::{PersonId, ReleaseId, VersionId};
use yours_core::ports::ledger::LedgerError;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{Sharing, VersionRecord, WishState};

/// Which version each person uses. Whoever is not in it is on the main app.
pub(super) type Uses = BTreeMap<PersonId, VersionId>;

pub(super) fn uses(everyone: &[(PersonId, PersonAccess)]) -> Uses {
    let its = |(person, access): &(PersonId, PersonAccess)| match access.version() {
        AppVersion::Main => None,
        AppVersion::Wish(version) => Some((person.clone(), version.clone())),
    };
    everyone.iter().filter_map(its).collect()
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

/// Its author is on the main app and can go back to it at any time.
pub(super) fn may_come_back(row: &VersionRecord, uses: &Uses) -> bool {
    is_accepted(row) && !uses.contains_key(&row.author)
}

/// The versions that go to this release, from the rows of the ledger: those that somebody uses, that
/// their author may come back to, or that everybody may join, and all that these are built on. What the
/// update itself has built is of the new release already, so it is none of them.
pub(super) fn carried_over(
    rows: &[VersionRecord],
    uses: &Uses,
    to: &ReleaseId,
) -> Result<BTreeMap<VersionId, InUse>, LedgerError> {
    let mut people: BTreeMap<VersionId, BTreeSet<PersonId>> = BTreeMap::new();
    for (person, version) in uses {
        let its = people.entry(version.clone()).or_default();
        its.insert(person.clone());
    }
    let has_old_build = |row: &&VersionRecord| {
        let build = row.build.as_ref();
        build.is_some_and(|build| build.release != *to)
    };
    for row in rows.iter().filter(has_old_build) {
        if may_come_back(row, uses) {
            let its = people.entry(row.id.clone()).or_default();
            its.insert(row.author.clone());
        }
        if row.sharing == Sharing::Shared {
            people.entry(row.id.clone()).or_default();
        }
    }
    let mut all = BTreeMap::new();
    while let Some((id, people_of_it)) = people.pop_first() {
        let row = rows.iter().find(|row| row.id == id);
        let row = row.ok_or(LedgerError::Missing)?;
        let build = row.build.as_ref().ok_or_else(|| LedgerError::Damaged {
            why: format!("the version {id} is used and has no build"),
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
    pub(super) async fn versions(&self, to: &ReleaseId) -> Result<Versions, NotDone> {
        let everyone = self.parts.live.everyone(&World::Live).await?;
        let rows = self.parts.ledger.versions().await?;
        let all = carried_over(&rows, &uses(&everyone), to)?;
        Ok(Versions::new(all)?)
    }
}
