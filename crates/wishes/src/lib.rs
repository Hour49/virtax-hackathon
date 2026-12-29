//! From a sentence to a tried and accepted version.

pub mod accept;
pub mod build;
pub mod change;
mod kind;
pub mod owner;
#[cfg(test)]
#[path = "versions_tests.rs"]
mod versions;
