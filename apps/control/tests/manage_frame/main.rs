//! What all pages on `manage` share (spec 03, "Pages on `manage`"), with one small page that uses it. The
//! browser of the frame's tests checks the policy of each answer.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod bar;
#[path = "../frame/browser.rs"]
mod browser;
mod deeds;
mod elsewhere;
mod pages;
mod signed_out;
mod site;
#[path = "../router/stage.rs"]
mod stage;
#[path = "../router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
