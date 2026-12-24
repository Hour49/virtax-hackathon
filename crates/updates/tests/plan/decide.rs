//! The table in spec 05, "Decide", and the row for tests that we are not sure about.

use std::collections::BTreeSet;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::VersionResult::{Failed, NeedsPerson, ParentFailed, Passed, Unsure};
use yours_core::version::{OldVersionSafety, VersionResult};
use yours_updates::plan::GoesTo::{MainApp, NewVersion, OldVersion};
use yours_updates::plan::{Decision, GoesTo, Then, decide};

type Row = (VersionResult, OldVersionSafety, bool, GoesTo, Then);

/// With every "any" written out.
const TABLE: [Row; 20] = [
    (Passed, Safe, true, NewVersion, Then::Nothing),
    (Passed, Safe, false, NewVersion, Then::Nothing),
    (Passed, Unsafe, true, NewVersion, Then::Nothing),
    (Passed, Unsafe, false, NewVersion, Then::Nothing),
    (Failed, Safe, true, OldVersion, Then::TryAgain),
    (Failed, Unsafe, true, MainApp, Then::TryAgain),
    (Failed, Safe, false, OldVersion, Then::TellOwner),
    (Failed, Unsafe, false, MainApp, Then::TellOwnerAndUser),
    (NeedsPerson, Safe, true, OldVersion, Then::AskOwner),
    (NeedsPerson, Safe, false, OldVersion, Then::AskOwner),
    (NeedsPerson, Unsafe, true, MainApp, Then::AskOwner),
    (NeedsPerson, Unsafe, false, MainApp, Then::AskOwner),
    (ParentFailed, Safe, true, OldVersion, Then::WaitForParent),
    (ParentFailed, Safe, false, OldVersion, Then::WaitForParent),
    (ParentFailed, Unsafe, true, MainApp, Then::WaitForParent),
    (ParentFailed, Unsafe, false, MainApp, Then::WaitForParent),
    (Unsure, Safe, true, OldVersion, Then::TestAgain),
    (Unsure, Safe, false, OldVersion, Then::TestAgain),
    (Unsure, Unsafe, true, MainApp, Then::TestAgain),
    (Unsure, Unsafe, false, MainApp, Then::TestAgain),
];

#[test]
fn every_row_of_the_table() {
    for (result, old, has_tries_left, goes_to, then) in TABLE {
        let decision = decide(result, old, has_tries_left);
        let row = format!("{result:?}, {old:?}, tries left: {has_tries_left}");
        assert_eq!(decision, Decision { goes_to, then }, "{row}");
    }
}

/// The table has 5 results, 2 kinds of old version, and tries or none. A new kind of result does not
/// compile here until it has its rows.
#[test]
fn no_combination_is_missing() {
    let count = |result| match result {
        Passed | Failed | NeedsPerson | ParentFailed | Unsure => 4,
    };
    let rows: BTreeSet<_> = TABLE.iter().map(|row| (row.0, row.1, row.2)).collect();
    assert_eq!(rows.len(), TABLE.len(), "a row is there twice");
    let results: BTreeSet<_> = rows.iter().map(|row| row.0).collect();
    assert_eq!(results.len(), 5);
    for result in results {
        let its = rows.iter().filter(|row| row.0 == result).count();
        assert_eq!(its, count(result), "{result:?}");
    }
    // Without a new version, nobody goes to one.
    for (result, old, has_tries_left) in rows {
        let goes_to = decide(result, old, has_tries_left).goes_to;
        assert_eq!(goes_to == NewVersion, result == Passed, "{result:?}");
        assert!(goes_to != OldVersion || old == Safe, "{result:?}");
    }
}
