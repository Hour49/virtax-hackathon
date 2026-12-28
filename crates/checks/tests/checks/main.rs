//! One test for each acceptance criterion of #27. All of them go through `Checks::run`: a small site
//! in place of the test world, and a check as a document.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod broken;
mod documents;
mod forms;
#[path = "../../../pages/tests/pages/hostile_pages.rs"]
mod hostile_pages;
mod package;
mod page;
mod requests;
mod runs;
mod site;
mod unseen;
