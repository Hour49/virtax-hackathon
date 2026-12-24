//! `cargo run --release -p yours-updates --example end-it -- places`. The page of `evidence/end-it` runs the same
//! program in a browser.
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

use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let look: ends::Look<'_> = &|_, stage, program| ends::check(stage, program);
    match ends::answer(&words, look, &mut |line| println!("{line}")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(ends::Usage) => {
            eprintln!("usage: end-it places [off] | at PLACE [off] | from PLACE STEP [off]");
            ExitCode::from(2)
        }
    }
}
