//! Whoever goes back to an old version gets one that works with the data of today.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(clippy::unwrap_used)]

use serde_json::json;
use std::collections::BTreeMap;
use yours_core::choice::works_with;
use yours_core::ids::{BuildHash, Hash, ReleaseId, UpdateId, VersionId};
use yours_core::version::{
    Build, OldVersionSafety, OldVersionTest, TestedVersion, UpdateRecord, UpdateState,
};

fn steps() -> VersionId {
    VersionId::new("steps").unwrap()
}

fn release(id: &str) -> ReleaseId {
    ReleaseId::new(id).unwrap()
}

/// The build of `steps` for `release-1`.
fn build() -> Build {
    let build = json!({
        "hash": Hash::of(b"the old build"),
        "release": "release-1",
        "change": [{ "kind": "new", "file": "pages/steps.php", "content": "Steps\n" }],
        "files": {},
        "check": {
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "ana", "steps": [{ "open": "/steps" }] }],
        },
        "clean_point": "point-1",
        "made_by": { "model": "a-model", "prompt_version": "1" },
    });
    serde_json::from_value(build).unwrap()
}

/// `release-2` is live. The update to it could not build `steps` again, and found the old build safe.
fn update() -> UpdateRecord {
    let test = OldVersionTest {
        build: build().hash,
        safety: OldVersionSafety::Safe,
    };
    let tested = TestedVersion {
        old_version: Some(test),
        ..TestedVersion::default()
    };
    UpdateRecord {
        id: UpdateId::new("to-2").unwrap(),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Done,
        switch: None,
        versions: [(steps(), tested)].into(),
        used_before: BTreeMap::new(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: true,
    }
}

fn old_version(update: &mut UpdateRecord) -> &mut Option<OldVersionTest> {
    &mut update.versions.get_mut(&steps()).unwrap().old_version
}

#[test]
fn a_build_works_with_its_own_release() {
    let one = release("release-1");
    assert!(works_with(&steps(), &build(), &one, &[]));
    assert!(works_with(&steps(), &build(), &one, &[update()]));
    let two = release("release-2");
    assert!(!works_with(&steps(), &build(), &two, &[]));
}

/// Each case changes one thing about an update that found it safe.
#[test]
fn with_another_one_only_if_the_update_to_it_found_exactly_this_build_safe() {
    type Change = fn(&mut UpdateRecord);
    let cases: [(&str, Change); 8] = [
        ("nobody has tested it", |update| *old_version(update) = None),
        ("it is not safe", |update| {
            let test = old_version(update).as_mut().unwrap();
            test.safety = OldVersionSafety::Unsafe;
        }),
        ("another build of it is safe", |update| {
            let test = old_version(update).as_mut().unwrap();
            test.build = BuildHash(Hash::of(b"another build"));
        }),
        ("another version is safe", |update| {
            let tested = update.versions.remove(&steps()).unwrap();
            let another = VersionId::new("plans").unwrap();
            update.versions.insert(another, tested);
        }),
        ("safe with the data of another release", |update| {
            update.to = release("release-3");
        }),
        ("the update is still tested", |update| {
            update.state = UpdateState::Ready;
        }),
        ("nobody knows yet if it switched", |update| {
            update.state = UpdateState::Switching;
        }),
        ("the update was stopped", |update| {
            update.state = UpdateState::Stopped;
        }),
    ];
    let works = |updates: &[UpdateRecord]| {
        let live = release("release-2");
        works_with(&steps(), &build(), &live, updates)
    };
    for (why, change) in cases {
        let mut changed = update();
        change(&mut changed);
        assert!(!works(std::slice::from_ref(&changed)), "{why}");
        // The other updates of the ledger don't get in the way of the one that counts.
        assert!(works(&[changed, update()]), "{why}, and one says safe");
    }
}
