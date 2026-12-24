//! The whole update on fakes (spec 05, "The run").
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../../../core/tests/files/calls.rs"]
mod calls;
mod crash;
mod end;
mod gone;
mod later;
mod not_now;
mod order;
mod outside;
mod owner;
mod results;
mod side_by_side;
mod stage;
mod stops;
mod told;
mod twice;
mod two;
mod unsure;
mod walk;
mod yes;
