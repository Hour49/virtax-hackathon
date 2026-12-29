//! What the shell has to do. README.md maps each rule to its test.
//!
//! No sockets and no real time: connections are in memory, and tokio's clock stands still until
//! everything waits.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod ai;
mod contracts;
mod data;
#[path = "../../../../crates/access/tests/support/held.rs"]
mod held;
mod held_commit;
mod hosts;
mod jobs;
mod limits;
mod owners;
mod package;
mod refusals;
mod school;
mod sentence;
mod serve;
mod settings;
mod slow_data;
mod stage;
mod together;
mod work;
