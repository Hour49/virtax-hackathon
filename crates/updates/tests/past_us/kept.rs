//! The form in which two steps of a comparison are kept in `evidence/past-us/recorded.json`. The stage of
//! `evidence/faults` writes it, and the program `past-us` reads it.

use yours_updates::compare::{CompareInput, StepKey};

/// These steps of all five worlds, and all else that `compare` needs, as JSON. `Err`: this step is not in every world.
pub fn keep(_input: &CompareInput, steps: &[StepKey]) -> Result<String, StepKey> {
    Err(steps[0].clone())
}

/// What `keep` wrote. `Err` says what is wrong with it.
pub fn read(_kept: &str) -> Result<CompareInput, String> {
    Err("not built yet".into())
}
