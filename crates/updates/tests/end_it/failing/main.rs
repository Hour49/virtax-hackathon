//! The program `end-it` with a check that fails at one place. Only the browser test of `evidence/end-it` builds it, to see
//! that the page says so.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../ends.rs"]
mod ends;
#[path = "../../run/held.rs"]
mod held;
#[path = "../../run/held_fleet.rs"]
mod held_fleet;
#[path = "../../run/outside.rs"]
mod outside;
#[path = "../../run/stage.rs"]
mod stage;
#[path = "../../run/turnstile.rs"]
mod turnstile;

const FAILS_AT: usize = 7;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let look: ends::Look<'_> =
        &|place, _, _| assert!(place != FAILS_AT, "this check was planted to fail");
    ends::answer(&words, look, &mut |line| println!("{line}")).unwrap();
}
