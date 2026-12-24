//! How often each person saved through each version. Every save leaves its answer in the database for a day, and
//! a version decides how often it saves. In memory only: a restart begins again, and no version can cause one.

use crate::Error;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};
use yours_core::formats::pass::Pass;
use yours_core::ids::{PersonId, SaveStep};
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;

/// In 24 hours, for one person in one version (starting value).
const MOST_SAVES: usize = 5000;
/// People and versions that saved in these 24 hours (starting value).
const MOST_COUNTS: usize = 10_000;
/// A save counts for 24 hours and until the hour is full.
const HOURS: u64 = 25;

/// The version counts too, or a hostile one would use up what the person may save in the normal app.
type Who = (PersonId, AppVersion);
/// The hash of a save's name, and the hour of the save. Two with the same hash count as one, which hurts nobody.
type Count = BTreeMap<u64, u64>;

pub(crate) struct Saves {
    table: Mutex<Table>,
    most: usize,
}

#[derive(Default)]
struct Table {
    counts: BTreeMap<Who, Count>,
    hour: u64,
}

impl Default for Saves {
    fn default() -> Self {
        Self::at_most(MOST_SAVES)
    }
}

impl Saves {
    pub(crate) fn at_most(most: usize) -> Self {
        let table = Mutex::default();
        Self { table, most }
    }

    /// Before the store is asked. A save with the name of an earlier one doesn't count again, and always goes
    /// on: the store has its answer. Test worlds are not counted, or they would take the places of real people:
    /// their database goes with them, we open their pages, and one page saves at most 1,000 times.
    pub(crate) fn one_more(
        &self,
        world: &World,
        pass: &Pass,
        step: SaveStep,
        now: Time,
    ) -> Result<(), Error> {
        if *world != World::Live {
            return Ok(());
        }
        let who = (pass.person.clone(), pass.app_version.clone());
        let mut name = DefaultHasher::new();
        (pass.action.0.as_str(), u16::from(step)).hash(&mut name);
        self.count(who, name.finish(), now.seconds() / 3600)
    }

    fn count(&self, who: Who, name: u64, hour: u64) -> Result<(), Error> {
        // Nothing panics while it is locked.
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        if table.hour != hour {
            table.hour = hour;
            table.counts.retain(|_, count| {
                count.retain(|_, saved| hour < *saved + HOURS);
                !count.is_empty()
            });
        }
        // Nobody old has to go for somebody new, or a version could empty its own count.
        if table.counts.len() >= MOST_COUNTS && !table.counts.contains_key(&who) {
            return Err(Error::TooManySaves);
        }
        let count = table.counts.entry(who).or_default();
        if count.len() >= self.most && !count.contains_key(&name) {
            return Err(Error::TooManySaves);
        }
        count.entry(name).or_insert(hour);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_core::ids::TestWorldId;
    use yours_testkit::build::{Visitor, person, school_time, step};

    fn who(number: usize) -> Who {
        let person = person(&format!("pupil-{number}"));
        (person, AppVersion::Main)
    }

    #[test]
    fn five_thousand_in_a_day_and_not_one_more() {
        let saves = Saves::default();
        for name in 0..5000 {
            assert_eq!(saves.count(who(1), name, 100), Ok(()));
        }
        assert_eq!(saves.count(who(1), 5000, 100), Err(Error::TooManySaves));
        assert_eq!(saves.count(who(1), 4999, 100), Ok(()), "a repeat");
    }

    #[test]
    fn a_full_table_refuses_somebody_new_and_forgets_nobody_before_the_time() {
        let saves = Saves::default();
        for number in 0..MOST_COUNTS {
            assert_eq!(saves.count(who(number), 1, 100), Ok(()));
        }
        let new = || who(MOST_COUNTS);
        assert_eq!(saves.count(new(), 1, 100), Err(Error::TooManySaves));
        assert_eq!(saves.count(who(0), 2, 100), Ok(()));
        assert_eq!(saves.count(new(), 1, 124), Err(Error::TooManySaves));
        assert_eq!(saves.count(new(), 1, 125), Ok(()));
        assert_eq!(saves.table.lock().unwrap().counts.len(), 1);
    }

    /// They come by the thousand, and each is gone after some minutes, with its database.
    #[test]
    fn test_worlds_take_no_place_of_somebody_in_the_live_app() {
        let saves = Saves::default();
        let one_more = |world: &World, name: &str| {
            let pass = Visitor::new(name).pass();
            saves.one_more(world, &pass, step(1), school_time())
        };
        for number in 0..MOST_COUNTS {
            let world = TestWorldId::new(format!("copy-{number}")).unwrap();
            assert_eq!(one_more(&World::Test(world), "pupil-1"), Ok(()));
        }
        assert_eq!(one_more(&World::Live, "pupil-2"), Ok(()));
        let next = TestWorldId::new("copy-next").unwrap();
        assert_eq!(one_more(&World::Test(next), "pupil-1"), Ok(()));
    }
}
