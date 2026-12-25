//! Who has saved something since the copy that they were tested in (spec 05, "Whoever saves during the tests").
//!
//! It is asked when everything else is done, and never by the time of a save: a yes brings records that were saved
//! in the trial, perhaps long before the copy.

use super::Updates;
use super::record::{Going, Halt, not_now};
use crate::plan::{Event, MOST_COPIES, result};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{FamilyId, Hash, PersonId, VersionId};
use yours_core::ports::live::StoreError;
use yours_core::serves::World;
use yours_core::version::{Try, VersionResult};

impl Updates {
    /// All accepted small records of this wish that the person has there, keys and values, as one hash. A key can say
    /// something about a person, so neither is stored.
    pub(super) async fn hash_of_records(
        &self,
        world: &World,
        person: &PersonId,
        family: &FamilyId,
    ) -> Result<Hash, StoreError> {
        let live = &self.parts.live;
        let mut all = Vec::new();
        for key in live.records(world, person, family).await? {
            let record = ExtraRef {
                family: family.clone(),
                key,
            };
            // `None`: they took it away just now.
            let value = live.record(world, person, &record).await?;
            all.push((record.key, value));
        }
        let all = serde_json::to_vec(&all).map_err(|_| StoreError::Damaged {
            why: "small records can't be written as JSON".to_owned(),
        })?;
        Ok(Hash::of(&all))
    }

    /// The people of the versions that passed who have other records now. `None`: nobody, or no copy is left for them.
    pub(super) async fn saved_since(&self, going: &Going) -> Result<Option<Event>, Halt> {
        // The first one counts too.
        let copy = going.record.later_copies + 2;
        if copy > MOST_COPIES {
            return Ok(None);
        }
        let mut all: BTreeMap<VersionId, BTreeSet<PersonId>> = BTreeMap::new();
        for (id, row) in &going.record.versions {
            let Some(info) = going.versions.get(id) else {
                continue;
            };
            let Some(Try::Built(new)) = row.tries.as_ref().map(|tries| &tries.last) else {
                continue;
            };
            if result(&going.record, &going.versions, id) != Some(VersionResult::Passed) {
                continue;
            }
            let family = self.row(id).await?.family;
            for person in &info.people {
                let now = self.hash_of_records(&World::Live, person, &family);
                let now = now.await.map_err(not_now)?;
                if new.had_in_the_copy.get(person) != Some(&now) {
                    all.entry(id.clone()).or_default().insert(person.clone());
                }
            }
        }
        Ok((!all.is_empty()).then_some(Event::SavedSince { copy, people: all }))
    }

    /// Before anything is tested: the copy that the row names is there, and no older one. The first one is there since
    /// `Copied`.
    pub(super) async fn newest_copy(&self, going: &Going) -> Result<(), Halt> {
        if going.record.later_copies == 0 {
            return Ok(());
        }
        self.take_the_copy(going).await?;
        let dropped = self.parts.copier.drop_older(&going.record.id).await;
        dropped.map_err(not_now)
    }
}
