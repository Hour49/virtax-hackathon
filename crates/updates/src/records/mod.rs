//! Does a new version still find what its people saved with the old one (spec 05, "Extras of real
//! people")?

use crate::crawl::{Look, Shows, look_twice};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::release::OperationKind;
use yours_core::ids::{ExtraKey, FamilyId, Hash};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{OnePerson, RecordsOfPeople};
use yours_core::ports::versions::{CheckError, DataOperation, Observations, VisitError};
use yours_core::serves::World;
use yours_core::version::Verdict;

/// A record is found if the store has it, and the version asked for it while it made a page with status
/// 200. Its reasons and its log name no person, no wish and no key.
pub struct Records {
    pub live: Arc<dyn LiveStore>,
    pub observations: Arc<dyn Observations>,
    pub clock: Arc<dyn Clock>,
}

impl RecordsOfPeople for Records {
    fn are_found<'a>(&'a self, one: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError> {
        Box::pin(async move { Ok(self.compare(one).await?) })
    }
}

impl Records {
    async fn compare(&self, one: &OnePerson<'_>) -> Result<Verdict, VisitError> {
        let old_keys = self.keys(one, one.old_with_wish).await?;
        if old_keys.is_empty() {
            return Ok(Verdict::Passed);
        }
        let new_keys = self.keys(one, one.new_with_wish).await?;

        let old = self.look(one, one.old_with_wish).await?;
        let before = found(&old, one.family, &old_keys);
        // A page of the old version that breaks, or that we did not open, could have shown the others. If it has shown
        // all of them, there are no others. That says nothing about the new version: what it doesn't show is missing.
        let saw_old = before.len() == old_keys.len() || (old.saw_all && old.errors.is_empty());
        if before.is_empty() && saw_old {
            tracing::info!(
                records = old_keys.len(),
                "the old version shows none of somebody's records any more"
            );
            return Ok(Verdict::Passed);
        }
        let new = self.look(one, one.new_with_wish).await?;
        let after = found(&new, one.family, &new_keys);
        Ok(match before.is_subset(&after) {
            true if saw_old => Verdict::Passed,
            false if new.saw_all => Verdict::Failed,
            true | false => Verdict::Unsure,
        })
    }

    async fn keys(
        &self,
        one: &OnePerson<'_>,
        world: &TestWorld,
    ) -> Result<Vec<ExtraKey>, VisitError> {
        let world = World::Test(world.id.clone());
        let keys = self.live.records(&world, one.person, one.family);
        Ok(keys.await?)
    }

    async fn look(&self, one: &OnePerson<'_>, world: &TestWorld) -> Result<Look, VisitError> {
        let (observations, clock) = (&*self.observations, &*self.clock);
        look_twice(
            observations,
            clock,
            &world.app,
            one.person,
            one.endless_pages,
        )
        .await
    }
}

fn found<'k>(look: &Look, family: &FamilyId, keys: &'k [ExtraKey]) -> BTreeSet<&'k ExtraKey> {
    let family = as_field(family.as_str());
    let mut asked = BTreeSet::new();
    for page in &look.pages {
        if let Shows::Page {
            status: 200,
            operations,
            ..
        } = &page.shows
        {
            let its = operations.iter().filter(|one| {
                one.operation.as_str() == "extras.get"
                    && one.kind == OperationKind::Read
                    && one.allowed
                    && field(one, "family") == Some(&family)
            });
            asked.extend(its.filter_map(|one| field(one, "key")));
        }
    }
    let is_asked = |key: &&ExtraKey| asked.contains(&as_field(key.as_str()));
    keys.iter().filter(is_asked).collect()
}

fn field<'o>(operation: &'o DataOperation, name: &str) -> Option<&'o Hash> {
    let mut fields = operation.content.iter();
    fields
        .find(|(field, _)| field.as_str() == name)
        .map(|(_, hash)| hash)
}

/// As `DataOperation::content` has it.
fn as_field(text: &str) -> Hash {
    Hash::of(serde_json::Value::from(text).to_string().as_bytes())
}
