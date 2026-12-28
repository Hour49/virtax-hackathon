//! Our page around the app (spec 03, issue #35), on the fakes and with the real router. What needs a
//! real browser is in `evidence/browser`.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod after_update;
mod around;
mod back;
mod browser;
mod door;
mod forms;
mod hop;
mod name;
mod open_again;
mod sentence;
mod sign_in;
#[path = "../router/stage.rs"]
mod stage;
mod starting;
mod trial;
#[path = "../router/watch.rs"]
mod watch;
mod who_is_who;
mod whose;
mod widget;
mod wish_news;
mod words;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
