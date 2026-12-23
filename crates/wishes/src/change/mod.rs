//! Reading the AI's code change and applying it: one matching place, all or nothing. The rules are in
//! `contracts/change/README.md`. Nothing here touches a real file.

mod apply;
mod diff;
#[cfg(test)]
mod more_tests;
mod parse;
#[cfg(test)]
mod tests;

pub use apply::{ApplyError, Misfit, apply};
pub use diff::diff;
pub use parse::{ParseError, parse};
