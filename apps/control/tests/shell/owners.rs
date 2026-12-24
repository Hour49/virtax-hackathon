//! The setting `owners`: who may see the owner's pages.

use control::shell::settings::{
    DATABASE_PASSWORD, DOORMAN_KEY, Problem, Settings, SettingsError, VIRTAX_KEY,
};
use serde_json::{Map, Value, json};
use std::ffi::OsString;
use yours_core::ids::PersonId;

const PROFILES: [&str; 2] = [
    include_str!("../../profiles/offline.json"),
    include_str!("../../profiles/live.json"),
];

fn secrets(name: &str) -> Option<OsString> {
    let is_ours = [DOORMAN_KEY, DATABASE_PASSWORD, VIRTAX_KEY].contains(&name);
    is_ours.then(|| "synthetic-key-for-tests-of-the-owners".into())
}

fn read(profile: &str, owners: Value) -> Result<Vec<PersonId>, SettingsError> {
    let mut fields: Map<String, Value> = serde_json::from_str(profile).unwrap();
    fields.insert("owners".into(), owners);
    let settings = Settings::read(&Value::Object(fields).to_string(), &secrets)?;
    Ok(settings.owners)
}

/// The class app has no passwords, so nobody becomes the owner by an oversight.
#[test]
fn if_it_is_missing_nobody_is_the_owner() {
    for profile in PROFILES {
        let mut fields: Map<String, Value> = serde_json::from_str(profile).unwrap();
        fields.remove("owners");
        let settings = Settings::read(&Value::Object(fields).to_string(), &secrets).unwrap();
        assert!(settings.owners.is_empty());
        assert_eq!(read(profile, json!([])), Ok(vec![]));
    }
}

/// Everybody in the offline profile is invented, so one of them can show the owner's pages. In `live` it is a
/// decision of whoever runs it.
#[test]
fn only_the_offline_profile_comes_with_an_owner() {
    let owners = PROFILES.map(|profile| Settings::read(profile, &secrets).unwrap().owners);
    assert_eq!(owners, [vec![PersonId::new("teacher-1").unwrap()], vec![]]);
}

#[test]
fn it_names_every_owner() {
    let expected = ["teacher-1", "teacher-2"].map(|id| PersonId::new(id).unwrap());
    for profile in PROFILES {
        let owners = read(profile, json!(["teacher-1", "teacher-2"]));
        assert_eq!(owners, Ok(expected.to_vec()));
    }
}

#[test]
fn anything_else_ends_the_start() {
    let wrong = [
        json!(null),
        json!("teacher-1"),
        json!({ "teacher-1": true }),
        json!([1]),
        json!([""]),
        json!(["Teacher 1"]),
        json!(["teacher-1", null]),
        json!(["teacher-1", "teacher-1"]),
    ];
    for profile in PROFILES {
        for owners in &wrong {
            let expected = SettingsError::Field {
                field: "owners".into(),
                problem: Problem::Wrong,
            };
            assert_eq!(read(profile, owners.clone()), Err(expected), "{owners}");
        }
    }
}
