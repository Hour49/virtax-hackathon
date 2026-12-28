//! Sharing a version: matching, factory and approval (spec 06).
//!
//! `alike`, `factory`, `approval` and `joining` are the decisions: facts in, answer out. `shares` (for the
//! owner) and `joins` (for everybody) gather the facts and carry the answers out.
//!
//! `opening` (the decisions) and `openings` (which carries them out) are the smaller way of spec 13: others use the same
//! version, each in a machine of their own. They need no factory, and nothing of them opens a shared machine.
//!
//! **No program calls this crate yet.** `control` has no page for it, and the port `Factory` has only a fake.
//! So no real version can get as far as the owner's yes (`docs/KNOWN.md`). Its tests run on fakes.

pub mod alike;
pub mod approval;
pub mod factory;
pub mod joining;
pub mod joins;
pub mod opening;
pub mod openings;
pub mod shares;

/// Until it is built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("spec 13 is not built yet")
}
