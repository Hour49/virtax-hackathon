//! Comparing pages and data operations: noise and the four-way rule (spec 05, "Four-way check").

mod types;

pub use types::*;

/// A pure function: no input or output, no clock, and it runs nothing. Only the signature is here.
/// `tests/compare` says what it has to do, and its README lists the rules.
pub fn compare(_: &CompareInput) -> Comparison {
    not_built()
}

/// Goes away with the first real code.
#[allow(clippy::panic)]
fn not_built<T>() -> T {
    panic!("the comparison is not built yet")
}
