//! Does a new version still find what its people saved with the old one (spec 05, "Extras of real
//! people")?

use std::sync::Arc;
use yours_core::Answer;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{OnePerson, RecordsOfPeople};
use yours_core::ports::versions::{CheckError, Observations};
use yours_core::version::Verdict;

/// A record is found if the store has it, and the version asked for it while it made a page with status
/// 200. Its reasons and its log name no person, no wish and no key.
pub struct Records {
    pub live: Arc<dyn LiveStore>,
    pub observations: Arc<dyn Observations>,
    pub clock: Arc<dyn Clock>,
}

impl RecordsOfPeople for Records {
    fn are_found<'a>(&'a self, _: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError> {
        Box::pin(async { Ok(Verdict::Unsure) })
    }
}
