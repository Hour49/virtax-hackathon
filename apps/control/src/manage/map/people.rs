//! Counts who uses what, from everybody's row in the live database. Only the numbers leave this file.

use super::People;
use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ports::live::{LiveStore, StoreError};
use yours_core::serves::{AppVersion, World};

/// Somebody who only tries a version counts for the one that they have accepted.
pub struct InUse(pub Arc<dyn LiveStore>);

impl People for InUse {
    fn count(&self) -> Answer<'_, Vec<(AppVersion, usize)>, StoreError> {
        Box::pin(async move {
            let mut count = BTreeMap::new();
            for (_, access) in self.0.everyone(&World::Live).await? {
                *count.entry(access.version().clone()).or_default() += 1;
            }
            Ok(count.into_iter().collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_core::ports::live::AccessChange;
    use yours_testkit::build::{epoch, person, release, school_time, version, wish};
    use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
    use yours_testkit::school::School;

    /// The invented school has ten people, and all of them begin with the normal app.
    fn school() -> Arc<FakeLive> {
        let school = School::invented();
        assert_eq!(school.people.len(), 10);
        Arc::new(FakeLive::new(school, release("release-1")))
    }

    async fn change(live: &FakeLive, who: &str, change: AccessChange) {
        let (who, now) = (person(who), school_time());
        let changed = live.change_access(&World::Live, &who, &change, now);
        changed.await.unwrap();
    }

    #[tokio::test]
    async fn everybody_counts_once_for_the_version_that_they_have_accepted() {
        let live = school();
        let tries = |id: &str| AccessChange::StartTrial {
            version: version(id),
            until: school_time().plus(60),
        };
        for who in ["pupil-1", "pupil-2"] {
            change(&live, who, tries("a")).await;
            let yes = AccessChange::Accept {
                epoch: epoch(2),
                copy_records: None,
            };
            change(&live, who, yes).await;
        }
        change(&live, "pupil-2", tries("b")).await;
        change(&live, "pupil-3", tries("b")).await;
        let count = InUse(live).count().await;
        assert_eq!(count, Ok(vec![(AppVersion::Main, 8), (wish("a"), 2)]));
    }

    /// An empty list would say that nobody uses anything.
    #[tokio::test]
    async fn a_failure_is_not_a_count() {
        let live = school();
        live.faults.next(LiveCall::Everyone, LiveFault::Fails);
        let count = InUse(live).count().await;
        assert!(matches!(count, Err(StoreError::Failed { .. })), "{count:?}");
    }
}
