//! Reads every example in `contracts/` with core's types.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use yours_core::formats::check::{Check, Failure};
use yours_core::formats::journey::Journey;
use yours_core::formats::pass::Pass;
use yours_core::formats::release::Release;
use yours_core::formats::save::Save;

/// These rules look at more than one field. The package that reads the document checks them.
const LEFT_TO_OTHERS: [&str; 11] = [
    "check.name_unknown",
    "check.person_unknown",
    "check.no_expectation",
    "check.record_unknown",
    "check.record_duplicate",
    "check.record_parameters",
    "journey.person_mismatch",
    "journey.seed_clock",
    "release.duplicate_migration",
    "release.self_upgrade",
    "release.rename_kind",
];

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")
}

/// Reads the text and writes it again. Nothing may be lost or added.
fn read<T: DeserializeOwned + Serialize>(text: &str) -> Result<(), String> {
    let value: T = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let before: Value = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_value(value).unwrap(), before);
    Ok(())
}

#[test]
fn the_examples_are_read_or_refused_as_they_say() {
    let list = fs::read_to_string(contracts().join("examples.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&list).unwrap();
    let mut seen = BTreeSet::new();
    for case in cases {
        let (format, file) = (
            case["format"].as_str().unwrap(),
            case["file"].as_str().unwrap(),
        );
        let text = fs::read_to_string(contracts().join(file)).unwrap();
        let result = match format {
            "check" => read::<Check>(&text),
            "failure" => read::<Failure>(&text),
            "journey" => read::<Journey>(&text),
            "pass" => read::<Pass>(&text),
            "release" => read::<Release>(&text),
            "save" => read::<Save>(&text),
            // The code change is not JSON, and core reads no app requests or test data.
            "change" | "class-app-v1" | "seed" => continue,
            other => panic!("a new format: {other}"),
        };
        seen.insert(format.to_owned());
        match case["error"].as_str() {
            None => assert_eq!(result, Ok(()), "{file}"),
            Some(error) if LEFT_TO_OTHERS.contains(&error) => assert_eq!(result, Ok(()), "{file}"),
            Some(error) => assert!(result.is_err(), "{file} should fail: {error}"),
        }
    }
    assert_eq!(seen.len(), 6);
}
