//! The machine manager (spec 01, issue #21), on the fake platform and the fake ledger.
//!
//! No test waits for real time or counts on luck: tokio's clock stands still and jumps when nobody
//! has anything to do, and `orders` decides which call goes next.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod idle;
mod orders;
mod requests;
mod retire;
mod room;
mod stage;
mod start;
mod suite;
mod unknown;
mod watch;
