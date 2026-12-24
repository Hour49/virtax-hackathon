//! The ledger may answer from memory, and then it does not see what a second one writes into the same file.
//! `Alone` keeps out other programs, and this looks for a second one in ours.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
}

/// `marked` opens the ledger and is done with it before `Live::new` does, and `first_database` is for another
/// program. Whoever adds a place has to know that no other ledger of this file is alive there.
#[test]
fn the_program_opens_its_ledger_only_where_no_other_one_is_alive() {
    let control = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/control/src");
    let mut files = Vec::new();
    sources(&control, &mut files);
    files.sort();
    let mut opens = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut function = "";
        for line in text.lines().map(str::trim) {
            if line.starts_with("//") {
                continue;
            }
            if let Some((_, name)) = line.split_once("fn ") {
                function = name.split(['(', '<']).next().unwrap();
            } else if line.contains("SqliteLedger::open") || line.contains("open_ledger(") {
                let name = file.file_name().unwrap().to_str().unwrap();
                opens.push(format!("{name}: {function}"));
            }
        }
    }
    let known = ["first_database", "marked", "open_ledger", "new"];
    assert_eq!(opens, known.map(|function| format!("live.rs: {function}")));
}
