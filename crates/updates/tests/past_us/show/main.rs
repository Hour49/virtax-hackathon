//! `cargo run --release -p yours-updates --example past-us -- compare`. The page of `evidence/past-us` runs the same
//! program in a browser.
#![allow(dead_code, clippy::indexing_slicing)]

#[path = "../answers.rs"]
mod answers;
#[path = "../kept.rs"]
mod kept;

use std::process::ExitCode;

/// The builder puts the recording here with `include_str!`, so that the browser needs no file.
const RECORDED: &str = "";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match answers::answer(&words, RECORDED) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(answers::Refused(why)) => {
            eprintln!("past-us: {why}");
            eprintln!("usage: past-us shown | compare | compare CHANGES | compare harmless");
            ExitCode::from(2)
        }
    }
}
