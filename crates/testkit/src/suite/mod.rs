//! One test suite for each port. The fake runs it here on every PR, and the real side runs the same
//! one, so that they cannot drift apart.
//!
//! A suite takes a function that makes a new, empty setup for every case. It prints the name of a
//! case before it runs, and panics when the port does something wrong. `NOT_PROVEN` in each suite
//! names what a fake cannot show and the real side has to test by itself.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

pub mod app;
pub mod app_next;
pub mod build_again;
pub mod checks;
pub mod connections;
pub mod contracts;
pub mod fleet;
pub mod gate;
pub mod guest;
pub mod identity;
pub mod kept_pages;
pub mod ledger;
pub mod lists;
pub mod live;
pub mod model;
pub mod observations;
pub mod platform;
pub mod rebuild;

/// Runs the cases one after the other, each with a setup of its own.
macro_rules! cases {
    ($make:expr; $($case:ident)*) => {$(
        eprintln!("case: {}", stringify!($case));
        $case($make().await).await;
    )*};
}
pub(crate) use cases;
