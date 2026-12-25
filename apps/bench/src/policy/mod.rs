//! E5: the smart fork rule on recorded clicks (spec 09, "E5").
//!
//! The same clicks with each choice, in whole seconds and without a clock. The rule and the order in which forks
//! make room are the functions of `yours_fleet::policy` that the product uses, not copies of them.

mod best;
pub mod clicks;
mod compare;
mod replay;

#[cfg(test)]
mod tests;

pub use compare::{Comparison, Verdict, compare};
pub use replay::{Bill, Choice, ReplayError, World, replay};
