//! Sharing a version: matching, factory and approval (spec 06).
//!
//! `alike`, `factory` and `approval` are the decisions: facts in, answer out. `shares` gathers the facts and
//! carries the answers out.

pub mod alike;
pub mod approval;
pub mod factory;
pub mod shares;

/// Until it is built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("sharing is not built yet")
}
