//! Others use a change that one person has kept, each in a machine of their own (spec 13). `rules` are the decisions,
//! without a fake. The others play them on the fakes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod first;
mod meanwhile;
mod other_trial;
mod rules;
mod town;
mod way;

// Shared with the tests of spec 06, and not all of it is needed here.
#[allow(dead_code)]
#[path = "../shares/outside.rs"]
mod outside;
#[allow(dead_code)]
#[path = "../shares/stage.rs"]
mod stage;
