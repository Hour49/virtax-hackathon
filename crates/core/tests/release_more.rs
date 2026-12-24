//! What whoever built the fields of a rename found on the way. The tests that came first are in
//! `release.rs`.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};
use yours_core::formats::release::{Catalog, ContractName, Release, ReleaseError, RenameError};

/// Our two real contracts, and a rename of the fields of `messages.create`: `to`, `about_pupil` and `text`.
fn with(renamed_fields: &Value) -> Result<Release, ReleaseError> {
    let catalog = |name, operations, schema| {
        Catalog::parse(ContractName::new(name).unwrap(), operations, schema).unwrap()
    };
    let known = [
        catalog(
            "class-app-v1",
            include_str!("../../../contracts/class-app-v1/operations.json"),
            include_str!("../../../contracts/class-app-v1/schema.json"),
        ),
        catalog(
            "class-app-v2",
            include_str!("../../../guests/class-app-v2/stub/operations-v2.json"),
            include_str!("../../../guests/class-app-v2/stub/schema-v2.json"),
        ),
    ];
    let text = include_str!("../../../contracts/release/examples/valid-upgrade.json");
    let mut release: Value = serde_json::from_str(text).unwrap();
    let rename = release.pointer_mut("/operation_renames/0").unwrap();
    let change = json!({
        "from": "messages.create", "to": "messages.create", "kind": "write",
        "renamed_fields": renamed_fields,
    });
    let rename = rename.as_object_mut().unwrap();
    rename.extend(change.as_object().unwrap().clone());
    Release::read(&release.to_string(), &known)
}

/// The old request has both, so two values would go into one field, and the comparison would lose one.
#[test]
fn a_field_cannot_get_the_name_of_one_that_keeps_it() {
    for fields in [
        json!({ "text": "to" }),
        json!({ "text": "to", "about_pupil": "text" }),
    ] {
        let read = with(&fields);
        let why = RenameError::FieldTwice;
        assert!(
            matches!(&read, Err(ReleaseError::Rename { why: is, .. }) if *is == why),
            "{fields}: {read:?}"
        );
    }
    // Here the other one gets a new name too, so nothing is lost.
    for fields in [
        json!({ "text": "to", "to": "text" }),
        json!({ "text": "text" }),
    ] {
        assert!(with(&fields).is_ok(), "{fields}");
    }
}
