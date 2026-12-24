//! One slow machine must not stop everybody (spec 01, issue #21). Guests are hostile, so a machine
//! that never answers, or a lease that never comes back, holds up only itself.
//!
//! It uses the stage and the explorer of `tests/machines`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../machines/orders.rs"]
mod orders;
#[allow(dead_code)]
#[path = "../machines/stage.rs"]
mod stage;
#[allow(dead_code)]
#[path = "../machines/watch.rs"]
mod watch;

mod interrupted;
mod room;
mod slow;
