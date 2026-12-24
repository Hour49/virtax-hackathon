//! Reading a release: its renames, against the operations that both contracts have.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use serde_json::{Value, json};
use yours_core::formats::release::{
    Catalog, ContractName, FieldName, Release, ReleaseError, RenameError,
};

fn contract(name: &str) -> ContractName {
    ContractName::new(name).unwrap()
}

/// The real operations of contract 1, and a made-up contract 2.
fn catalogs() -> [Catalog; 2] {
    let first = include_str!("../../../contracts/class-app-v1/operations.json");
    let second = json!([
        { "operation": "homework.list", "kind": "read" },
        { "operation": "journal.list", "kind": "read" },
        { "operation": "messages.create", "kind": "write" },
    ]);
    [
        Catalog::parse(contract("class-app-v1"), first).unwrap(),
        Catalog::parse(contract("class-app-v2"), &second.to_string()).unwrap(),
    ]
}

fn upgrade() -> Value {
    let text = include_str!("../../../contracts/release/examples/valid-upgrade.json");
    serde_json::from_str(text).unwrap()
}

/// The upgrade with this changed in its rename.
fn with(change: Value) -> Result<Release, ReleaseError> {
    let mut release = upgrade();
    let rename = release["operation_renames"][0].as_object_mut().unwrap();
    rename.extend(change.as_object().unwrap().clone());
    Release::read(&release.to_string(), &catalogs())
}

fn refused(change: Value) -> RenameError {
    match with(change.clone()) {
        Err(ReleaseError::Rename { why, .. }) => why,
        other => panic!("{change}: {other:?}"),
    }
}

#[test]
fn a_rename_without_fields_has_none() {
    let release = Release::read(&upgrade().to_string(), &catalogs()).unwrap();
    let rename = release.operation_renames.as_slice().first().unwrap();
    assert!(rename.renamed_fields.is_empty() && rename.new_fields.is_empty());
}

#[test]
fn a_rename_can_name_fields_and_what_a_new_one_means() {
    let release = with(json!({
        "from": "messages.create", "to": "messages.create", "kind": "write",
        "renamed_fields": { "text": "words" }, "new_fields": { "urgent": false },
    }));
    let release = release.unwrap();
    let rename = release.operation_renames.as_slice().first().unwrap();
    let field = |name| FieldName::new(name).unwrap();
    assert_eq!(rename.renamed_fields[&field("text")], field("words"));
    assert_eq!(rename.new_fields[&field("urgent")], json!(false));
}

#[test]
fn both_names_have_to_be_in_their_contracts() {
    let unknown = || RenameError::UnknownOperation;
    assert_eq!(refused(json!({ "from": "homework.list" })), unknown());
    assert_eq!(refused(json!({ "to": "assignments.list" })), unknown());
    // Without the operations of a contract, nobody can say that a name is right.
    let text = upgrade().to_string();
    let [first, second] = catalogs();
    for known in [vec![first], vec![second], vec![]] {
        let read = Release::read(&text, &known);
        let why = RenameError::UnknownContract;
        assert!(matches!(read, Err(ReleaseError::Rename { why: is, .. }) if is == why));
    }
}

/// Otherwise a new save could pass for an old read.
#[test]
fn both_operations_have_the_kind_of_the_rename() {
    for change in [
        json!({ "kind": "write" }),
        json!({ "to": "messages.create" }),
        json!({ "to": "messages.create", "kind": "write" }),
        json!({ "from": "messages.create" }),
    ] {
        assert_eq!(refused(change), RenameError::OtherKind);
    }
}

#[test]
fn a_rename_leads_from_an_older_contract_to_the_one_of_the_release() {
    for change in [
        json!({ "from_contract": "class-app-v2" }),
        json!({ "to_contract": "class-app-v1" }),
        json!({ "from_contract": "class-app-v2", "to_contract": "class-app-v1" }),
    ] {
        assert_eq!(refused(change), RenameError::OtherContract);
    }
}

#[test]
fn one_name_and_one_field_have_one_partner() {
    for (side, other) in [("to", "journal.list"), ("from", "submissions.list")] {
        let mut release = upgrade();
        let mut second = release["operation_renames"][0].clone();
        second[side] = other.into();
        release["operation_renames"]
            .as_array_mut()
            .unwrap()
            .push(second);
        let read = Release::read(&release.to_string(), &catalogs());
        let why = RenameError::OperationTwice;
        assert!(
            matches!(read, Err(ReleaseError::Rename { why: is, .. }) if is == why),
            "{side}"
        );
    }
    for change in [
        json!({ "renamed_fields": { "a": "c", "b": "c" } }),
        json!({ "renamed_fields": { "a": "c" }, "new_fields": { "c": 1 } }),
    ] {
        assert_eq!(refused(change), RenameError::FieldTwice);
    }
}

#[test]
fn what_is_no_release_is_an_error() {
    for change in [
        json!({ "renamed_fields": { "Text": "words" } }),
        json!({ "renamed_fields": { "text": "" } }),
        json!({ "renamed_fields": ["text"] }),
        json!({ "more": 1 }),
    ] {
        assert!(matches!(with(change), Err(ReleaseError::NotReadable(_))));
    }
}
