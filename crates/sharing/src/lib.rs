//! Sharing a version: matching, factory and approval (spec 06).
//!
//! So far these are the decisions only: facts in, answer out. Nothing here reads a row, starts a machine or
//! saves anything.

pub mod alike;
pub mod approval;
pub mod factory;

/// Until the decisions are built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("the decisions about sharing are not built yet")
}
