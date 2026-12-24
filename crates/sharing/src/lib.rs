//! Sharing a version: matching, factory and approval (spec 06).
//!
//! `alike`, `factory`, `approval` and `joining` are the decisions: facts in, answer out. `shares` (for the
//! owner) and `joins` (for everybody) gather the facts and carry the answers out.

pub mod alike;
pub mod approval;
pub mod factory;
pub mod joining;
pub mod joins;
pub mod shares;

/// Until it is built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("sharing is not built yet")
}
