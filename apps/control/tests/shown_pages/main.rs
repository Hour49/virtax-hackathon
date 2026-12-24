//! The kept pages on addresses of their own (spec 03, "Two pages side by side"). They come from a version, so
//! they are as hostile as the version itself.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod door;
mod mounted;
mod policy;
mod stage;
