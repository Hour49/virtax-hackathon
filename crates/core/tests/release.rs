//! Reading a release: its renames, against the operations that both contracts have.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use serde_json::{Value, json};
use yours_core::formats::release::{
    Catalog, ContractName, FieldName, OperationName, Release, ReleaseError, RenameError,
};

fn contract(name: &str) -> ContractName {
    ContractName::new(name).unwrap()
}

const OPERATIONS_1: &str = include_str!("../../../contracts/class-app-v1/operations.json");
const SCHEMA_1: &str = include_str!("../../../contracts/class-app-v1/schema.json");

/// A schema with these requests, and the fields of each: in its address, its query and its body.
fn schema(requests: &[(&str, [&[&str]; 3])]) -> String {
    let fields = |names: &[&str]| {
        let all = names
            .iter()
            .map(|name| ((*name).to_owned(), json!({ "type": "string" })));
        json!({ "type": "object", "properties": all.collect::<serde_json::Map<_, _>>() })
    };
    let all = requests.iter().map(|(name, [parameters, query, body])| {
        let request = json!({ "type": "object", "properties": {
            "operation": { "const": name },
            "parameters": fields(parameters),
            "query": fields(query),
            "headers": fields(&["x-app-pass"]),
            "body": fields(body),
        }});
        (format!("{name}.request"), request)
    });
    json!({ "$defs": all.collect::<serde_json::Map<_, _>>() }).to_string()
}

/// The real operations of contract 1, and a made-up contract 2.
fn catalogs() -> [Catalog; 2] {
    let second = json!([
        { "operation": "homework.list", "kind": "read" },
        { "operation": "journal.list", "kind": "read" },
        { "operation": "messages.create", "kind": "write" },
    ]);
    let fields = schema(&[
        ("homework.list", [&[], &["class", "week"], &[]]),
        ("journal.list", [&["person"], &[], &[]]),
        (
            "messages.create",
            [&[], &[], &["about_pupil", "to", "urgent", "words"]],
        ),
    ]);
    [
        Catalog::parse(contract("class-app-v1"), OPERATIONS_1, SCHEMA_1).unwrap(),
        Catalog::parse(contract("class-app-v2"), &second.to_string(), &fields).unwrap(),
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

/// The fields of a request as the comparison sees them: no header is one, because the pass and the step say
/// nothing about the content.
#[test]
fn a_catalog_has_the_fields_of_each_request() {
    let operations_2 = include_str!("../../../guests/class-app-v2/stub/operations-v2.json");
    let schema_2 = include_str!("../../../guests/class-app-v2/stub/schema-v2.json");
    let first = Catalog::parse(contract("class-app-v1"), OPERATIONS_1, SCHEMA_1).unwrap();
    let second = Catalog::parse(contract("class-app-v2"), operations_2, schema_2).unwrap();
    let fields = |catalog: &Catalog, name: &str| {
        let fields = catalog.fields(&OperationName::new(name).unwrap());
        fields.map(|fields| fields.iter().map(ToString::to_string).collect::<Vec<_>>())
    };
    let expected: [(&str, &[&str]); 10] = [
        ("me.get", &[]),
        ("assignments.list", &["class"]),
        (
            "assignments.create",
            &["class", "deadline", "instructions", "title"],
        ),
        ("submissions.list", &["assignment", "pupil"]),
        ("submissions.create", &["assignment", "work"]),
        ("messages.list", &["about_pupil"]),
        ("messages.create", &["about_pupil", "text", "to"]),
        ("extras.get", &["family", "key"]),
        ("extras.put", &["family", "key", "value"]),
        ("extras.delete", &["family", "key"]),
    ];
    for (name, expected) in expected {
        let found = fields(&first, name).unwrap();
        assert_eq!(found, expected, "{name}");
        // Contract 2 differs in two operations.
        let (name, expected): (_, &[&str]) = match name {
            "assignments.create" => (
                "assignments.schedule",
                &["class", "due_at", "instructions", "title"],
            ),
            "messages.create" => (name, &["about_pupil", "teacher_only", "text", "to"]),
            _ => (name, expected),
        };
        assert_eq!(fields(&second, name).unwrap(), expected, "{name} in 2");
    }
    assert_eq!(fields(&first, "homework.list"), None);
}

#[test]
fn an_operation_without_a_request_is_no_contract() {
    let one = schema(&[("me.get", [&[], &[], &[]])]);
    for schema in [one.as_str(), "{}", "no JSON"] {
        let read = Catalog::parse(contract("class-app-v1"), OPERATIONS_1, schema);
        assert!(read.is_err(), "{schema}");
    }
}

/// With a wrong name, the comparison would find a difference where there is none, or worse, none where there
/// is one.
#[test]
fn a_rename_names_only_fields_that_are_there() {
    let field = |name| FieldName::new(name).unwrap();
    let unknown = |name| RenameError::UnknownField(field(name));
    let messages = |mut change: Value| {
        let names = json!({ "from": "messages.create", "to": "messages.create", "kind": "write" });
        let all = change.as_object_mut().unwrap();
        all.extend(names.as_object().unwrap().clone());
        change
    };
    for (change, why) in [
        (
            json!({ "renamed_fields": { "txt": "words" } }),
            unknown("txt"),
        ),
        (
            json!({ "renamed_fields": { "text": "word" } }),
            unknown("word"),
        ),
        // It is there, but only in the new contract.
        (
            json!({ "renamed_fields": { "words": "words" } }),
            unknown("words"),
        ),
        (
            json!({ "new_fields": { "urgnt": false } }),
            unknown("urgnt"),
        ),
        (
            json!({ "renamed_fields": { "text": "words" }, "new_fields": { "to": "ana" } }),
            RenameError::NotNew(field("to")),
        ),
        // A header is no field.
        (
            json!({ "new_fields": { "x_app_pass": "" } }),
            unknown("x_app_pass"),
        ),
    ] {
        assert_eq!(refused(messages(change)), why);
    }
    let query = json!({ "renamed_fields": { "class": "class" }, "new_fields": { "week": null } });
    assert!(with(query).is_ok(), "a field of the query is one, too");
}
