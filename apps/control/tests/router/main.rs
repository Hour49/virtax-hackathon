//! The router (spec 03, issue #26), on the fakes.
//!
//! No test waits for real time or counts on luck: tokio's clock stands still and jumps when nobody
//! has anything to do, and `yours_testkit::orders` decides which call goes next. Only `bytes` opens a
//! socket. What needs a real browser is tested with our own page (W1-16).
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod after_update;
mod browsers;
mod bytes;
mod door;
mod forms;
mod gate;
mod headers;
mod reading;
mod requests;
mod rules;
mod slow_data;
mod stage;
mod trial_saves;
// An owner has taken a change back (spec 13).
#[path = "../shared_branch/taken_back.rs"]
mod taken_back;
mod views;
mod watch;
