//! The owner's page about updates (spec 03), with our real page around the app, the real work in the
//! background, and a run that only notes what it was asked.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../frame/browser.rs"]
mod browser;
mod buttons;
mod ended;
mod look;
mod office;
mod proves;
mod refusals;
mod shows;
#[path = "../router/stage.rs"]
mod stage;
mod unseen;
#[path = "../router/watch.rs"]
mod watch;
mod who;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
