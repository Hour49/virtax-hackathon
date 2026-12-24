//! The invented school of `contracts/seed.json`, as far as the program needs it: whom a visitor can choose, and
//! which time it is in a test world. The live database is filled from the same file.

use crate::frame::TestPerson;
use yours_core::time::Time;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct School {
    /// In the order of the file, with what the school says about each (`people.rs` has the words today). Without
    /// their e-mail addresses: nothing here needs them.
    pub people: Vec<TestPerson>,
    pub now: Time,
}

/// NOT BUILT YET: the tests in `tests/invented_school.rs` say what it has to do.
pub fn invented() -> Result<School, serde_json::Error> {
    Err(serde::de::Error::custom("not built yet"))
}
