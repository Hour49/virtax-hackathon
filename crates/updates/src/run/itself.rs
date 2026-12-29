//! The plain new app next to itself. What differs there would differ for every version, so none of them is
//! built before.

use super::Updates;
use super::record::{Going, Halt, not_now};
use super::worlds::{NoWorld, Wanted};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::updates::{Itself, NewRelease, Twice};
use yours_core::ports::versions::CheckError;

impl Updates {
    /// `one` is the new app on the live data, for everybody of the owner's checks. Two such worlds are made, in which the
    /// people of the owner's journeys use the new app, too.
    pub(super) async fn next_to_itself(
        &self,
        going: &Going,
        release: &NewRelease,
        one: Wanted<'_>,
    ) -> Result<(), Halt> {
        let people = self.parts.four_way.people(release).await;
        let mut people = people.map_err(not_now)?;
        people.extend(one.people);
        let two = [(); 2].map(|()| Wanted {
            app: one.app.clone(),
            people: people.iter().cloned().collect(),
            data: one.data.clone(),
        });
        let worlds = self.worlds(&going.record, &two).await;
        let worlds = worlds.map_err(|error| {
            // As for the first world of the new app.
            let is_its_fault = matches!(
                error,
                NoWorld::CannotStart { .. } | NoWorld::DatabaseChange { .. }
            );
            if is_its_fault {
                Halt::Stop(error.to_string())
            } else {
                not_now(error)
            }
        })?;
        let says = self.looks_twice(release, &worlds).await;
        let dropped = self.drop_worlds(&worlds).await;
        says?;
        dropped.map_err(not_now)
    }

    async fn looks_twice(&self, release: &NewRelease, worlds: &[TestWorld]) -> Result<(), Halt> {
        let [one, other] = worlds else {
            return Err(not_now("this test needs two worlds"));
        };
        let twice = Twice {
            release,
            one,
            other,
        };
        match self.parts.four_way.with_itself(&twice).await {
            Ok(Itself::Same) => Ok(()),
            Ok(Itself::Differs { why }) => Err(Halt::Stop(format!(
                "the new app is not the same as itself, so no version can be compared with it: {why}"
            ))),
            Ok(Itself::Unknown { why }) => Err(Halt::NotNow(format!(
                "nobody knows if the new app is the same as itself: {why}"
            ))),
            // It would be the same the next time, and no version is in these worlds.
            Err(error @ CheckError::BadCheck { .. }) => Err(Halt::Stop(format!(
                "the new app can't be compared with itself: {error}"
            ))),
            Err(error) => Err(not_now(error)),
        }
    }
}
