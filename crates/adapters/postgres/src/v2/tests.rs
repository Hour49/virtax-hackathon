//! The list of new names, against the two catalogs of operations.

use super::proposed_renames;
use serde_json::Value;
use std::collections::BTreeMap;

/// Name to kind.
type Catalog = BTreeMap<String, String>;

fn catalog(text: &str) -> Catalog {
    let all: Vec<Value> = serde_json::from_str(text).unwrap();
    let field = |one: &Value, name: &str| one[name].as_str().unwrap().to_owned();
    let all = all.iter();
    all.map(|one| (field(one, "operation"), field(one, "kind")))
        .collect()
}

/// With the list, release 1 has exactly the operations of release 2. Without one of its lines, or with one
/// too many, it has not.
#[test]
fn the_new_names_lead_from_one_catalog_to_the_other() {
    let mut old = catalog(include_str!(
        "../../../../../contracts/class-app-v1/operations.json"
    ));
    let new = catalog(include_str!(
        "../../../../../guests/class-app-v2/stub/operations-v2.json"
    ));
    assert_ne!(old, new);
    for rename in proposed_renames().unwrap() {
        assert_eq!(rename.from_contract.as_str(), "class-app-v1");
        assert_eq!(rename.to_contract.as_str(), "class-app-v2");
        assert_ne!(rename.from, rename.to);
        assert!(!rename.why.is_empty());
        let kind = old.remove(rename.from.as_str()).unwrap();
        assert_eq!(serde_json::to_value(rename.kind).unwrap(), kind);
        let twice = old.insert(rename.to.as_str().to_owned(), kind);
        assert_eq!(twice, None, "{} is there already", rename.to);
    }
    assert_eq!(old, new);
}
