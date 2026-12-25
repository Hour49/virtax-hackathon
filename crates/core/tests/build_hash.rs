//! An approval counts for one build, so two builds never share a hash, and one build always has the
//! same.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::formats::change::FilePath;
use yours_core::formats::check::SavedCheck;
use yours_core::ids::{BuildHash, Hash, ReleaseId};
use yours_core::version::BuiltOn;

type Files = BTreeMap<FilePath, Hash>;

fn release(name: &str) -> BuiltOn {
    BuiltOn::Release(ReleaseId::new(name).unwrap())
}

fn version(build: &str) -> BuiltOn {
    BuiltOn::Version(BuildHash(Hash::of(build.as_bytes())))
}

fn files(all: &[(&str, &str)]) -> Files {
    let file = |(path, content): &(&str, &str)| {
        let path = FilePath::new(*path).unwrap();
        (path, Hash::of(content.as_bytes()))
    };
    all.iter().map(file).collect()
}

/// A check whose names are these links and headings, and with one scene that opens `page`.
fn check_with(links: Value, headings: Value, page: &str) -> SavedCheck {
    let check = json!({
        "version": 1,
        "names": {
            "links": links,
            "headings": headings,
            "labels": [],
            "records": [{
                "name": "step",
                "key_pattern": "assignment-{assignment}.step-{n}",
                "meaning": "One step of the homework",
                "example": { "text": "Read page 4", "done": false },
            }],
        },
        "scenes": [{ "as": "ana", "steps": [{ "open": page }] }],
    });
    serde_json::from_value(check).unwrap()
}

fn check() -> SavedCheck {
    check_with(json!(["Steps"]), json!([]), "/")
}

fn hash(on: &BuiltOn, files: &Files, check: &SavedCheck) -> BuildHash {
    BuildHash::of(on, files, check).unwrap()
}

const PAGE: (&str, &str) = ("pages/steps.php", "one");
const STYLE: (&str, &str) = ("public/steps.css", "two");

#[test]
fn every_part_of_a_build_changes_its_hash() {
    let (on, both) = (release("release-1"), files(&[PAGE, STYLE]));
    let builds = [
        hash(&on, &both, &check()),
        hash(&release("release-2"), &both, &check()),
        hash(&version("a build"), &both, &check()),
        hash(&version("another build"), &both, &check()),
        // Another path, another content, and one file less.
        hash(&on, &files(&[("pages/step.php", "one"), STYLE]), &check()),
        hash(&on, &files(&[(PAGE.0, "One"), STYLE]), &check()),
        hash(&on, &files(&[PAGE]), &check()),
        // What the scenes test, and only a name.
        hash(&on, &both, &check_with(json!(["Steps"]), json!([]), "/x")),
        hash(&on, &both, &check_with(json!(["Step"]), json!([]), "/")),
    ];
    for (place, build) in builds.iter().enumerate() {
        assert!(!builds[..place].contains(build), "build {place}");
    }
}

#[test]
fn a_release_and_a_version_with_the_same_text_differ() {
    let text = Hash::of(b"a build");
    let named_like_it = release(text.as_str());
    let version = BuiltOn::Version(BuildHash(text));
    assert_ne!(
        hash(&named_like_it, &files(&[PAGE]), &check()),
        hash(&version, &files(&[PAGE]), &check())
    );
}

#[test]
fn builds_that_look_the_same_when_glued_together_differ() {
    let on = release("release-1");
    let swapped = files(&[(PAGE.0, STYLE.1), (STYLE.0, PAGE.1)]);
    assert_ne!(
        hash(&on, &files(&[PAGE, STYLE]), &check()),
        hash(&on, &swapped, &check())
    );

    let named = |links, headings| {
        let check = check_with(links, headings, "/");
        hash(&on, &files(&[PAGE]), &check)
    };
    let first = named(json!(["ab", "c"]), json!([]));
    assert_ne!(first, named(json!(["a", "bc"]), json!([])));
    assert_ne!(first, named(json!(["ab"]), json!(["c"])));
}

#[test]
fn the_order_of_adding_and_a_restart_change_nothing() {
    let on = version("a build");
    let first = hash(&on, &files(&[PAGE, STYLE]), &check());
    assert_eq!(first, hash(&on, &files(&[STYLE, PAGE]), &check()));

    let stored = serde_json::to_string(&(&on, files(&[PAGE, STYLE]), check())).unwrap();
    let (on, files, check): (BuiltOn, Files, SavedCheck) = serde_json::from_str(&stored).unwrap();
    assert_eq!(first, hash(&on, &files, &check));
}

/// The values were counted by another program (Python's `json` and `hashlib`). If this test fails,
/// the format has changed, and every approval that was given before stops counting.
#[test]
fn the_format_stays_as_it_is() {
    let files = files(&[PAGE, STYLE]);
    for (on, expected) in [
        (
            release("release-1"),
            "357eeeb90529d67a8268824fb52e7f9fc120c92825d5be346ac0dce8aa8a0d3c",
        ),
        (
            version("a build"),
            "c1f87779f65cc5c7630b0daadf009e63d54eeda2777a7a6fe9a4005247f9a5b8",
        ),
    ] {
        assert_eq!(hash(&on, &files, &check()).0.as_str(), expected);
    }
}
