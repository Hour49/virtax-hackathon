//! Does a stored change still fit another release? `carry <app folder> <change.txt> <folder for the result>`
//!
//! It reads `lib/`, `pages/` and `public/` of the app, applies the change with the product's own `parse` and
//! `apply`, writes each file that differs into the result folder, and prints their paths. It ends with 1 and
//! the product's own sentence if the change does not fit. It asks nobody and decides nothing itself.
//!
//! A tool for one experiment of 24 December 2026 (the fourth wish). Not part of the product.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a throwaway tool for one experiment"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_wishes::change::{apply, parse};

fn files(app: &Path, folder: &Path, found: &mut Vec<SourceFile>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .expect("a folder of the app")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            files(app, &entry, found);
            continue;
        }
        let name = entry.strip_prefix(app).expect("inside the app");
        // What is no file that a change may touch stays out, as in the product.
        if let Ok(path) = FilePath::new(name.to_str().expect("a UTF-8 name")) {
            let content = fs::read(&entry).expect("a readable file");
            found.push(SourceFile { path, content });
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [app, change, out] = arguments.as_slice() else {
        eprintln!("usage: carry <app folder> <change.txt> <folder for the result>");
        return ExitCode::from(2);
    };
    let app = Path::new(app);
    let mut before = Vec::new();
    for folder in ["lib", "pages", "public"] {
        files(app, &app.join(folder), &mut before);
    }
    let reply = fs::read_to_string(change).expect("the change as text");
    let change = match parse(&reply) {
        Ok(change) => change,
        Err(error) => {
            println!("the change can't be read: {error}");
            return ExitCode::from(1);
        }
    };
    match apply(&before, change.as_slice()) {
        Ok(changed) => {
            for file in changed {
                let place = Path::new(out).join(file.path.as_str());
                fs::create_dir_all(place.parent().expect("a folder")).expect("the result folder");
                fs::write(&place, &file.content).expect("the result file");
                println!("fits: {}", file.path);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("does not fit: {error}");
            ExitCode::from(1)
        }
    }
}
