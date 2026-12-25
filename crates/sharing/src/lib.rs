//! Sharing a version: matching, factory and approval (spec 06).
//!
//! `alike`, `factory`, `approval` and `joining` are the decisions: facts in, answer out. `shares` (for the
//! owner) and `joins` (for everybody) gather the facts and carry the answers out.
//!
//! **No program calls this crate yet.** `control` has no page for it, and the port `Factory` has only a fake.
//! So no real version can get as far as the owner's yes (`docs/KNOWN.md`). Its tests run on fakes.

pub mod alike;
pub mod approval;
pub mod factory;
pub mod joining;
pub mod joins;
pub mod shares;
