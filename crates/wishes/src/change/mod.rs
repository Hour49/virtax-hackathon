//! Reading the AI's code change and applying it: one matching place, all or nothing. The rules are in
//! `contracts/change/README.md`. Nothing here touches a real file. `apply` stands in `core`, because an update
//! needs it too.

mod diff;
#[cfg(test)]
mod more_tests;
mod parse;
#[cfg(test)]
mod tests;

pub use diff::diff;
pub use parse::{ParseError, parse};
pub use yours_core::files::{ApplyError, Misfit, apply};
