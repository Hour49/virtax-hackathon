//! What our page around the app knows about the wishes of a person (spec 03).

use super::Frame;
use std::collections::BTreeSet;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::LedgerError;
use yours_core::version::VersionRecord;

impl Frame {
    /// The wish that they made last. `Ok(None)`: they have never made one. An update makes a new version of an
    /// older wish in the same family, and that is no new wish.
    pub(super) async fn latest_wish(
        &self,
        person: &PersonId,
    ) -> Result<Option<VersionRecord>, LedgerError> {
        let mut wishes = self.outside.ledger.versions().await?;
        let mut families = BTreeSet::new();
        wishes.retain(|one| one.author == *person && families.insert(one.family.clone()));
        Ok(wishes.pop())
    }
}
