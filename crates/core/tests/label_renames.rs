//! A release can say that a label has another text now, such as the name of a field. This is about the list. What
//! it does to a locked check is another matter.
//!
//! All texts here are invented. A real entry has the name of the person who has read it, and no test writes one.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use serde_json::{Value, json};
use std::collections::BTreeSet;
use yours_core::formats::Label;
use yours_core::formats::check::Check;
use yours_core::formats::release::{LabelError, LabelRename, Release, ReleaseError};

type Entry = (&'static str, &'static str);

/// The labels of the app before.
fn app() -> BTreeSet<Label> {
    let all = ["Colour", "Size", "Send"].map(|text| Label::new(text).unwrap());
    all.into()
}

fn upgrade() -> Value {
    let text = include_str!("../../../contracts/release/examples/valid-upgrade.json");
    serde_json::from_str(text).unwrap()
}

fn reviewed((from, to): Entry) -> Value {
    json!({ "from": from, "to": to, "reviewed_by": "owner-1", "reviewed_at": "2026-12-23T12:00:00Z" })
}

fn release(entries: &[Entry]) -> Release {
    let mut release = upgrade();
    let entries: Vec<_> = entries.iter().copied().map(reviewed).collect();
    if !entries.is_empty() {
        release["label_renames"] = json!(entries);
    }
    serde_json::from_value(release).unwrap()
}

/// A check of the owner with this step.
fn with_step(step: Value) -> Check {
    let names = json!({ "links": [], "headings": [], "labels": [], "records": [] });
    let scene = json!({ "as": "ana", "steps": [{ "open": "/" }, step] });
    serde_json::from_value(json!({ "version": 1, "names": names, "scenes": [scene] })).unwrap()
}

fn field(label: &str) -> Check {
    with_step(json!({ "expect_field": { "label": label, "value": "" } }))
}

/// The owner looks for every new text, so only the list itself can be wrong.
fn read(entries: &[Entry]) -> Result<Vec<LabelRename>, ReleaseError> {
    let checks: Vec<_> = entries.iter().map(|(_, to)| field(to)).collect();
    let release = release(entries);
    release.label_renames(&app(), &checks).map(<[_]>::to_vec)
}

#[test]
fn a_list_that_can_be_used_comes_out_as_it_is() {
    let entries = [("Send", "Hand over"), ("Colour", "Shade")];
    let found = read(&entries).unwrap();
    assert_eq!(json!(found), json!(entries.map(reviewed)));
    assert_eq!(read(&[]).unwrap(), []);
}

#[test]
fn a_list_that_contradicts_itself_or_the_app_is_refused() {
    let cases: [(&[Entry], LabelError); 6] = [
        (
            &[("Colour", "Shade"), ("Colour", "Tone")],
            LabelError::TextTwice,
        ),
        (
            &[("Colour", "Shade"), ("Size", "Shade")],
            LabelError::TextTwice,
        ),
        (&[("Shape", "Form")], LabelError::UnknownLabel),
        (&[("colour", "Shade")], LabelError::UnknownLabel),
        (&[("Colour", "Size")], LabelError::NotNew),
        (&[("Colour", "Shade"), ("Size", "Send")], LabelError::NotNew),
    ];
    for (entries, expected) in cases {
        let error = read(entries).unwrap_err();
        let said = error.to_string();
        let ReleaseError::Label { from, to, why } = error else {
            panic!("{entries:?}: {said}");
        };
        assert_eq!(why, expected, "{entries:?}");
        // The owner has to find the line.
        let named = (from.as_str(), to.as_str());
        assert!(entries.contains(&named), "{entries:?}: {said}");
        assert!(said.contains(named.0) && said.contains(named.1), "{said}");
    }
    // A text on both sides: a chain, a circle, and no change at all. Which rule says so does not matter.
    for entries in [
        &[("Colour", "Shade"), ("Shade", "Tone")][..],
        &[("Colour", "Size"), ("Size", "Colour")],
        &[("Colour", "Colour")],
    ] {
        let read = read(entries);
        assert!(
            matches!(read, Err(ReleaseError::Label { .. })),
            "{entries:?}: {read:?}"
        );
    }
}

/// The owner's checks pass on the new app before any wish is tested. So a step that needs the new text shows that
/// the app has it.
#[test]
fn a_step_of_an_owners_check_has_to_need_the_new_text() {
    let release = release(&[("Colour", "Shade")]);
    let is_needed = |check: Check| match release.label_renames(&app(), &[field("Size"), check]) {
        Ok(list) => {
            assert_eq!(list.len(), 1);
            true
        }
        Err(ReleaseError::Label { why, .. }) => {
            assert_eq!(why, LabelError::NotLookedFor);
            false
        }
        Err(other) => panic!("{other}"),
    };
    let form = json!({ "label": "Send" });
    for step in [
        json!({ "submit": { "form": { "label": "Shade" }, "fields": [] } }),
        json!({ "submit": { "form": form, "fields": [{ "label": "Shade", "value": "red" }] } }),
        json!({ "submit": { "form": form, "fields": [], "button": "Shade" } }),
        json!({ "expect_field": { "label": "Shade", "value": "" } }),
        json!({ "expect_text": { "target": { "label": "Shade" }, "contains": "red" } }),
        json!({ "expect_absent": { "target": { "label": "Shade" }, "text": "red" } }),
    ] {
        assert!(is_needed(with_step(step.clone())), "{step}");
    }

    // The same text is no label here, or nobody looks whether it is there.
    let within = json!({ "item": "Shade" });
    for step in [
        json!({ "open": "/Shade" }),
        json!({ "follow": { "link": "Shade" } }),
        json!({ "submit": { "form": { "heading": "Shade" }, "fields": [] } }),
        json!({ "submit": { "form": form, "fields": [{ "label": "Size", "value": "Shade" }] } }),
        json!({ "submit": { "form": { "label": "Send", "within": within }, "fields": [] } }),
        json!({ "expect_field": { "label": "Size", "within": within, "value": "Shade" } }),
        json!({ "expect_text": { "target": { "heading": "Shade" }, "contains": "Shade" } }),
        json!({ "expect_text": { "target": { "link": "Shade" }, "contains": "Shade" } }),
        json!({ "expect_absent": { "target": { "page": true }, "text": "Shade" } }),
        json!({ "expect_count": { "in": { "heading": "Shade" }, "exactly": 1 } }),
        json!({ "expect_order": { "in": { "page": true }, "texts": ["Shade"] } }),
        json!({ "expect_field": { "label": "Shades", "value": "" } }),
    ] {
        assert!(!is_needed(with_step(step.clone())), "{step}");
    }
    let mut only_declared = json!(field("Size"));
    only_declared["names"]["labels"] = json!(["Shade"]);
    assert!(!is_needed(serde_json::from_value(only_declared).unwrap()));
}

/// The entry that nobody looks for is the one that the owner hears about.
#[test]
fn one_entry_does_not_speak_for_another() {
    let release = release(&[("Colour", "Shade"), ("Size", "Length")]);
    let read = |checks: &[Check]| release.label_renames(&app(), checks).map(<[_]>::len);
    let missing = |checks: &[Check]| match read(checks) {
        Err(ReleaseError::Label {
            to,
            why: LabelError::NotLookedFor,
            ..
        }) => to,
        other => panic!("{other:?}"),
    };
    assert_eq!(missing(&[field("Shade")]).as_str(), "Length");
    assert_eq!(missing(&[field("Length")]).as_str(), "Shade");
    // Each of them can be in another check, and a check with more than one scene has them all.
    assert_eq!(read(&[field("Length"), field("Shade")]).unwrap(), 2);
    let mut both = json!(field("Length"));
    let other = json!(field("Shade"))["scenes"][0].clone();
    both["scenes"].as_array_mut().unwrap().push(other);
    assert_eq!(read(&[serde_json::from_value(both).unwrap()]).unwrap(), 2);
}

/// The owner's checks pass on the new app. So a label that one of them still looks for is still there, and the entry
/// is wrong, also if the app has the new text too.
#[test]
fn a_label_that_an_owners_check_still_looks_for_was_not_renamed() {
    let release = release(&[("Size", "Length"), ("Colour", "Shade")]);
    let is_still_there = |checks: &[Check]| match release.label_renames(&app(), checks) {
        Ok(list) => {
            assert_eq!(list.len(), 2);
            false
        }
        Err(error) => {
            let said = error.to_string();
            let ReleaseError::Label { from, to, why } = error else {
                panic!("{said}");
            };
            let found = (from.as_str(), to.as_str(), why);
            assert_eq!(found, ("Colour", "Shade", LabelError::StillLookedFor));
            assert!(said.contains("Colour") && said.contains("Shade"), "{said}");
            true
        }
    };
    let new = [field("Length"), field("Shade")];
    let new_and = |check: Check| [&new[..], &[check]].concat();
    assert!(!is_still_there(&new));

    let form = json!({ "label": "Send" });
    for step in [
        json!({ "submit": { "form": form, "fields": [{ "label": "Colour", "value": "red" }] } }),
        json!({ "submit": { "form": form, "fields": [], "button": "Colour" } }),
        json!({ "expect_absent": { "target": { "label": "Colour" }, "text": "red" } }),
    ] {
        assert!(is_still_there(&new_and(with_step(step.clone()))), "{step}");
    }
    // Whichever check it is, and also if nobody looks for the new text.
    let old = || field("Colour");
    assert!(is_still_there(&[old(), field("Length"), field("Shade")]));
    assert!(is_still_there(&[field("Length"), old(), field("Shade")]));
    assert!(is_still_there(&[field("Length"), old()]));

    // The same text is no label here, or nobody looks whether it is there.
    for step in [
        json!({ "follow": { "link": "Colour" } }),
        json!({ "expect_text": { "target": { "heading": "Colour" }, "contains": "Colour" } }),
        json!({ "expect_field": { "label": "Shade", "value": "Colour" } }),
        json!({ "expect_field": { "label": "Colours", "value": "" } }),
    ] {
        assert!(!is_still_there(&new_and(with_step(step.clone()))), "{step}");
    }
    let mut only_declared = json!(field("Shade"));
    only_declared["names"]["labels"] = json!(["Colour"]);
    let only_declared = serde_json::from_value(only_declared).unwrap();
    assert!(!is_still_there(&new_and(only_declared)));
}

/// It guards what the types do already: whoever wrote the entry has said who has read it, and when.
#[test]
fn a_list_that_nobody_has_read_is_no_release() {
    let with = |list: Value| {
        let mut release = upgrade();
        release["label_renames"] = list;
        serde_json::from_value::<Release>(release)
    };
    let good = reviewed(("Colour", "Shade"));
    assert!(with(json!([good])).is_ok());
    for field in ["from", "to", "reviewed_by", "reviewed_at"] {
        let mut entry = good.clone();
        entry.as_object_mut().unwrap().remove(field);
        assert!(with(json!([entry])).is_err(), "without {field}");
        let mut entry = good.clone();
        entry[field] = Value::Null;
        assert!(with(json!([entry])).is_err(), "{field} is null");
    }
    let mut more = good.clone();
    more["why"] = json!("It says more.");
    assert!(with(json!([more])).is_err());
    for list in [json!([]), Value::Null, json!(vec![good; 101])] {
        assert!(with(list).is_err());
    }
}

/// The second release is signed, and its folder has the name of its hash. So whoever reads or writes a release
/// without this list adds nothing to it. It guards what is there already.
#[test]
fn our_two_releases_stay_byte_for_byte() {
    for text in [
        include_str!("../../../releases/release-1/release.json"),
        include_str!("../../../releases/release-2/release.json"),
    ] {
        let release: Release = serde_json::from_str(text).unwrap();
        // As `releases/make` writes it.
        let written = serde_json::to_string_pretty(&release).unwrap() + "\n";
        assert_eq!(written, text);
    }
}
