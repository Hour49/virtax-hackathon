//! The ledger remembers rows that it has read (`memory.rs`). A write that goes past `SqliteLedger::write` leaves the
//! old row in there, and every test that opens the file again is still green. So this reads the source.
//!
//! `Thread::write` is there for tests only, so `self.0.write` doesn't even compile in the program.
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

const LEDGER: &str = include_str!("../src/lib.rs");
const TESTS: &str = include_str!("same_program.rs");

/// The text of each function in these lines, without comments.
fn functions(lines: &str) -> BTreeMap<&str, String> {
    let mut found: BTreeMap<&str, String> = BTreeMap::new();
    let mut now = "";
    for line in lines.lines().map(str::trim) {
        if line.starts_with("//") {
            continue;
        }
        if let Some((_, name)) = line.split_once("fn ") {
            now = name.split(['(', '<']).next().unwrap();
        }
        found.entry(now).or_default().push_str(line);
    }
    found
}

fn which<'a>(all: &BTreeMap<&'a str, String>, says: &[&str]) -> BTreeSet<&'a str> {
    let says_it = |text: &String| says.iter().any(|word| text.contains(word));
    let those = all.iter().filter(|(_, text)| says_it(text));
    those.map(|(name, _)| *name).collect()
}

/// `write` has the row forgotten, and `known` only reads.
#[test]
fn only_one_function_writes_on_the_thread() {
    let all = functions(LEDGER);
    assert_eq!(which(&all, &["self.0.call("]), ["known", "write"].into());
    assert_eq!(which(&all, &["store.write("]), ["write"].into());
    // A read gets the same connection, and nothing stops it from writing.
    let writes = ["execute", ".put(", ".insert(", "transaction("];
    let past: Vec<_> = which(&all, &["self.0.read("])
        .intersection(&which(&all, &writes))
        .copied()
        .collect();
    assert_eq!(past, Vec::<&str>::new(), "a write that calls itself a read");
}

/// The reads of the port. Whatever is not named here is a write.
const READS: [&str; 12] = [
    "machine",
    "machines",
    "machines_there",
    "base",
    "bases",
    "version",
    "versions",
    "approval",
    "update",
    "updates",
    "shared_wish",
    "shared_wishes",
];

/// `write` forgets the row that it is told. Only the tests of `same_program.rs` see whether that is the right one, so
/// each write of the port has to be in their list, whatever way it takes.
#[test]
fn every_write_of_the_port_is_in_the_tests_of_the_memory() {
    let (_, port) = LEDGER.split_once("impl Ledger for SqliteLedger {").unwrap();
    let (port, _) = port.split_once("\n}\n").unwrap();
    let mut port = functions(port);
    port.remove("");
    for name in READS {
        assert!(port.remove(name).is_some(), "{name} is no read of the port");
    }
    assert!(!port.is_empty());
    let list = functions(TESTS);
    let acts = &list["act"];
    for name in port.keys() {
        let its = "a write goes into the list of same_program.rs, a read into READS";
        assert!(acts.contains(&format!("ledger.{name}(")), "{name}: {its}");
    }
}
