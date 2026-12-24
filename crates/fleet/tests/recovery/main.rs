//! What is left after a crash (spec 01, "After a crash", issue #45).
//!
//! It uses the stage of `tests/machines`. Its watch ends the program at every call to virtax and to the
//! ledger. Those are all places where the hook of the runner stops, and the ones between them.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../machines/stage.rs"]
mod stage;
#[allow(dead_code)]
#[path = "../machines/watch.rs"]
mod watch;

mod beside;
mod crashes;
mod failures;
mod leftovers;
mod live;
mod lost;
mod scene;
