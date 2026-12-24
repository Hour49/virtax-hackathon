//! The list of new names, against the operations and the fields of both contracts.

use super::proposed_renames;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Name to kind and to the fields of the request.
type Catalog = BTreeMap<String, (String, BTreeSet<String>)>;

fn catalog(operations: &str, schema: &str) -> Catalog {
    let all: Vec<Value> = serde_json::from_str(operations).unwrap();
    let schema: Value = serde_json::from_str(schema).unwrap();
    let one = |one: &Value| {
        let text = |field: &str| one[field].as_str().unwrap().to_owned();
        let name = text("operation");
        let request = &schema["$defs"][format!("{name}.request")]["properties"];
        assert!(request.is_object(), "{name}");
        let places = ["parameters", "query", "body"].iter();
        let fields = places.filter_map(|place| request[place]["properties"].as_object());
        let fields = fields.flat_map(|fields| fields.keys().cloned()).collect();
        (name, (text("kind"), fields))
    };
    all.iter().map(one).collect()
}

/// With the list, release 1 has exactly the operations and the fields of release 2. Without one of its lines, or with one
/// too many, it has not.
#[test]
fn the_new_names_lead_from_one_catalog_to_the_other() {
    let mut old = catalog(
        include_str!("../../../../../contracts/class-app-v1/operations.json"),
        include_str!("../../../../../contracts/class-app-v1/schema.json"),
    );
    let new = catalog(
        include_str!("../../../../../guests/class-app-v2/stub/operations-v2.json"),
        include_str!("../../../../../guests/class-app-v2/stub/schema-v2.json"),
    );
    assert_ne!(old, new);
    for rename in proposed_renames().unwrap() {
        assert_eq!(rename.from_contract.as_str(), "class-app-v1");
        assert_eq!(rename.to_contract.as_str(), "class-app-v2");
        assert!(!rename.why.is_empty());
        let (kind, mut fields) = old.remove(rename.from.as_str()).unwrap();
        assert_eq!(serde_json::to_value(rename.kind).unwrap(), kind);
        let is_a_change = rename.from != rename.to
            || !rename.renamed_fields.is_empty()
            || !rename.new_fields.is_empty();
        assert!(is_a_change, "{} changes nothing", rename.from);
        for (from, to) in &rename.renamed_fields {
            assert!(fields.remove(from.as_str()), "{from}");
            assert!(fields.insert(to.to_string()), "{to} is there already");
        }
        for name in rename.new_fields.keys() {
            assert!(fields.insert(name.to_string()), "{name} is there already");
        }
        let twice = old.insert(rename.to.as_str().to_owned(), (kind, fields));
        assert_eq!(twice, None, "{} is there already", rename.to);
    }
    assert_eq!(old, new);
}

/// The school of release 2 writes down that its change was done, with the name that the release gives it. With
/// another one, an update could do the same change to it twice.
#[test]
fn the_release_names_its_change_as_we_do() {
    let release = include_str!("../../../../../releases/release-2/release.json");
    let release: Value = serde_json::from_str(release).unwrap();
    let changes = release["migrations"].as_array().unwrap();
    let [change] = &changes[..] else {
        panic!("release 2 has {} changes", changes.len())
    };
    assert_eq!(change["id"], super::CHANGE_ID);
    let ours = yours_core::ids::Hash::of(super::CHANGE.as_bytes());
    assert_eq!(change["sha256"], ours.as_str());
}
