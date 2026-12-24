//! All choices next to each other, and whether the rule was worth it.

use super::clicks::{Clicks, Origin};
use super::replay::{Bill, Choice, ReplayError, World};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// It cost less than always keeping and less than always deleting.
    BeatsBoth,
    /// These fixed choices cost as little as the rule, or less.
    DoesNotBeat(Vec<Choice>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub origin: Origin,
    pub about: String,
    pub world: World,
    /// In the order of `Choice::ALL`.
    pub bills: Vec<(Choice, Bill)>,
    pub verdict: Verdict,
    /// Room was short with one of the real choices. `BestPossible` had room for everybody, so then it is
    /// less than anybody could reach.
    pub best_is_out_of_reach: bool,
}

/// What is printed and published. Not built yet (#52).
impl fmt::Display for Comparison {
    fn fmt(&self, _to: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

pub fn compare(_clicks: &Clicks, _world: &World) -> Result<Comparison, ReplayError> {
    Err(ReplayError::NotBuilt)
}
