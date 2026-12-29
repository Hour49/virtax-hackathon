//! A release can give a label another text. The frozen check of a wish stays as it is then, and `SavedCheck` says
//! what runs in its place. Which lists a release can have is tested in `label_renames.rs`.
//!
//! All texts here are invented. A real entry has the name of the person who has read it, and no test writes one.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use yours_core::formats::Label;
use yours_core::formats::change::FilePath;
use yours_core::formats::check::{Check, NotForRelease, SavedCheck};
use yours_core::formats::release::LabelRename;
use yours_core::ids::{BuildHash, Hash, ReleaseId};
use yours_core::version::BuiltOn;

/// The old text stands wherever a check can have a text. `<Colour>` is where a step looks for a label.
const EVERYWHERE: &str = r#"{
  "version": 1,
  "names": {
    "links": ["Colour"],
    "headings": ["Colour"],
    "labels": ["Done"],
    "records": [{
      "name": "mark",
      "key_pattern": "Colour-{n}",
      "meaning": "Colour",
      "example": { "label": "Colour", "button": "Colour" }
    }]
  },
  "scenes": [
    {
      "as": "ana",
      "steps": [
        { "open": "/Colour" },
        { "follow": { "link": "Colour", "within": { "item": "Colour" } } },
        { "submit": {
          "form": { "label": "<Colour>", "within": { "item": "Colour" } },
          "fields": [
            { "label": "Done", "value": "Colour" },
            { "label": "<Colour>", "within": { "item": "Colour" }, "value": "Colour" }
          ],
          "button": "<Colour>"
        } },
        { "submit": { "form": { "heading": "Colour" }, "fields": [{ "label": "colour", "value": "Colour" }] } },
        { "expect_text": { "target": { "label": "<Colour>", "within": { "item": "Colour" } }, "contains": "Colour" } },
        { "expect_text": { "target": { "heading": "Colour" }, "contains": "Colour" } },
        { "expect_text": { "target": { "link": "Colour" }, "contains": "Colour" } }
      ]
    },
    {
      "as": "ben",
      "steps": [
        { "open": "/?show=Colour" },
        { "expect_field": { "label": "<Colour>", "within": { "item": "Colour" }, "value": "Colour" } },
        { "expect_field": { "label": "Colours", "value": "Colour" } },
        { "expect_absent": { "target": { "label": "<Colour>", "within": { "item": "Colour" } }, "text": "Colour" } },
        { "expect_absent": { "target": { "page": true }, "text": "Colour" } },
        { "expect_count": { "in": { "heading": "Colour" }, "exactly": 1 } },
        { "expect_order": { "in": { "heading": "Colour" }, "texts": ["Colour"] } },
        { "expect_record": {
          "record": "mark",
          "parameters": { "n": "Colour" },
          "equals": { "label": "Colour", "button": "Colour" }
        } }
      ]
    }
  ]
}"#;

fn everywhere() -> Check {
    serde_json::from_str(&EVERYWHERE.replace("<Colour>", "Colour")).unwrap()
}

/// As a release hands them out.
fn list(entries: &[(&str, &str)]) -> Vec<LabelRename> {
    let entries = entries.iter().map(|(from, to)| {
        json!({ "from": from, "to": to, "reviewed_by": "owner-1", "reviewed_at": "2026-12-23T12:00:00Z" })
    });
    serde_json::from_value(entries.collect()).unwrap()
}

/// One update later, with this one entry.
fn next(saved: &SavedCheck, entry: (&str, &str)) -> SavedCheck {
    saved.for_release(&list(&[entry])).unwrap()
}

/// The check of a wish that brings the first labels itself. Its steps look for the others, in this order.
fn check(own: &[&str], looked_for: &[&str]) -> SavedCheck {
    let names = json!({ "links": [], "headings": [], "labels": own, "records": [] });
    let mut steps = vec![json!({ "open": "/" })];
    steps.extend(looked_for.iter().map(|label| {
        let field = json!({ "label": label, "value": "" });
        json!({ "expect_field": field })
    }));
    let scene = json!({ "as": "ana", "steps": steps });
    let check = json!({ "version": 1, "names": names, "scenes": [scene] });
    serde_json::from_value::<Check>(check).unwrap().into()
}

/// The order of several new names is open, so they are sorted.
fn sorted(check: &Check) -> Value {
    let mut check = json!(check);
    let labels = check["names"]["labels"].as_array_mut().unwrap();
    labels.sort_by_key(ToString::to_string);
    check
}

/// What was put in, and what runs. `own` and `looked_for` are those of the check that has to come out.
fn assert_changed(now: &SavedCheck, labels: Value, own: &[&str], looked_for: &[&str]) {
    assert_eq!(json!(now.labels()), labels);
    let wanted = check(own, looked_for);
    assert_eq!(sorted(now.to_run()), sorted(wanted.to_run()));
}

/// Otherwise a release could change what a check expects, or make it weaker, and a broken version would pass.
#[test]
fn a_label_gets_its_new_text_where_a_step_looks_for_it_and_nowhere_else() {
    let saved = SavedCheck::from(everywhere());
    let now = saved.for_release(&list(&[("Size", "Length"), ("Colour", "Shade")]));
    let now = now.unwrap();
    let wanted = EVERYWHERE.replace("<Colour>", "Shade");
    // The runner refuses a label that stands in no list.
    let wanted = wanted.replace(r#""labels": ["Done"]"#, r#""labels": ["Done", "Shade"]"#);
    let wanted: Value = serde_json::from_str(&wanted).unwrap();
    assert_eq!(json!(now.to_run()), wanted);
    assert_eq!(json!(now.labels()), json!({ "Colour": "Shade" }));
    assert_eq!(*now.names(), everywhere().names, "the AI sees no change");
}

/// Whoever proves that the new app has the old text nowhere has to know at which steps that counts.
#[test]
fn each_step_says_which_of_its_labels_has_another_text_now() {
    let saved = SavedCheck::from(everywhere());
    let once = next(&saved, ("Colour", "Shade"));
    let twice = next(&once, ("Shade", "Tone"));
    for (before, now, text) in [(&saved, &once, "Colour"), (&once, &twice, "Shade")] {
        let steps = before.renamed_in(now);
        let numbers: Vec<_> = steps.iter().map(Vec::len).collect();
        assert_eq!(numbers, [0, 0, 3, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0]);
        let mut labels = steps.iter().flatten();
        assert!(labels.all(|label| label.as_str() == text), "{steps:?}");
    }
    assert!(saved.renamed_in(&saved).iter().all(Vec::is_empty));
}

/// `renamed.py` changed the checks of first test 2 by hand, and the numbers from that are published. Its new text
/// is that of a real release, so an invented one stands for it here.
#[test]
fn the_checks_of_first_test_2_come_out_as_they_were_changed_by_hand() {
    let run = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evidence/first-test-2/run");
    let new = "Hand in until";
    let mut changed = Vec::new();
    // The AI wrote no check for wish 6.
    for wish in (1..=10).filter(|wish| *wish != 6) {
        let frozen = run.join(format!("wish-{wish:02}/build-1/check.json"));
        let frozen: Check = serde_json::from_slice(&fs::read(frozen).unwrap()).unwrap();
        let saved = SavedCheck::from(frozen);
        let now = saved.for_release(&list(&[("Deadline", new)])).unwrap();
        let by_hand = run.join(format!("renamed/wish-{wish:02}/check.json"));
        if !by_hand.exists() {
            assert_eq!(now, saved, "wish {wish} has no such label");
            continue;
        }
        let by_hand = fs::read_to_string(by_hand).unwrap();
        let by_hand = by_hand.replace("Due date and time", new);
        let mut by_hand: Value = serde_json::from_str(&by_hand).unwrap();
        let names = by_hand["names"]["labels"].as_array_mut().unwrap();
        names.push(json!(new));
        assert_eq!(json!(now.to_run()), by_hand, "wish {wish}");
        changed.push(wish);
    }
    assert_eq!(changed, [2, 3, 4, 5, 7, 10]);
}

/// Its label and the one of the app are two things, also if they have the same text.
#[test]
fn a_label_that_the_wish_brought_keeps_its_text() {
    let renames = list(&[("Colour", "Shade"), ("Size", "Length")]);
    for saved in [
        check(&["Colour"], &["Colour"]),
        // It brought the new text too, or no step needs the old one.
        check(&["Colour", "Shade"], &["Colour", "Shade"]),
        check(&["Shade"], &["Shade", "Weight"]),
        check(&[], &["Weight"]),
    ] {
        assert_eq!(saved.for_release(&renames).unwrap(), saved);
    }
    let one_of_two = check(&["Colour"], &["Colour", "Size"]);
    let now = one_of_two.for_release(&renames).unwrap();
    let own = ["Colour", "Length"];
    assert_changed(&now, json!({ "Size": "Length" }), &own, &own);
}

/// Its page would have the label twice then, and nobody could say which one a step means.
#[test]
fn a_new_text_that_the_wish_brought_itself_is_refused() {
    let own = |text| Err(NotForRelease::OwnLabel(Label::new(text).unwrap()));
    let renames = list(&[("Size", "Length"), ("Colour", "Shade")]);
    let saved = check(&["Done", "Shade"], &["Done", "Colour"]);
    assert_eq!(saved.for_release(&renames), own("Shade"));
    // In the update after that, too.
    let saved = check(&["Done"], &["Colour"]);
    let now = saved.for_release(&renames).unwrap();
    assert_eq!(now.for_release(&list(&[("Shade", "Done")])), own("Done"));

    // A link and a heading with that text are no labels.
    let mut other = json!(saved);
    other["names"]["links"] = json!(["Shade"]);
    other["names"]["headings"] = json!(["Shade"]);
    let other: SavedCheck = serde_json::from_value(other).unwrap();
    let now = other.for_release(&renames).unwrap();
    assert_eq!(json!(now.labels()), json!({ "Colour": "Shade" }));
}

/// What an update put in belongs to the app, and never counts as a label that the wish brought.
#[test]
fn a_second_update_goes_on_from_the_first() {
    let saved = check(&["Done"], &["Colour", "Done", "Size"]);
    let first = next(&saved, ("Colour", "Shade"));
    let labels = json!({ "Colour": "Shade" });
    let looked_for = ["Shade", "Done", "Size"];
    assert_changed(&first, labels, &["Done", "Shade"], &looked_for);

    let second = next(&first, ("Shade", "Tone"));
    let labels = json!({ "Colour": "Tone" });
    let looked_for = ["Tone", "Done", "Size"];
    assert_changed(&second, labels, &["Done", "Tone"], &looked_for);
    assert_eq!(second.names(), saved.names());
    assert_eq!(first.for_release(&[]).unwrap(), first);
    assert_eq!(next(&first, ("Weight", "Mass")), first);
}

/// For its own label, or for another one. Then the same word is what one step looked for in the beginning, and what
/// another one looks for now.
#[test]
fn an_old_text_can_come_back() {
    let saved = check(&["Done"], &["Colour", "Done", "Size"]);
    let first = next(&saved, ("Colour", "Shade"));
    assert_eq!(next(&first, ("Shade", "Colour")), saved);

    let second = next(&first, ("Size", "Colour"));
    let third = next(&second, ("Shade", "Tone"));
    // The other way round. Whoever puts in one text after the other gets one of the two wrong.
    let around = next(&next(&saved, ("Size", "Length")), ("Colour", "Size"));
    for (now, colour, size) in [
        (second, "Shade", "Colour"),
        (third, "Tone", "Colour"),
        (around, "Size", "Length"),
    ] {
        let labels = json!({ "Colour": colour, "Size": size });
        let looked_for = [colour, "Done", size];
        assert_changed(&now, labels, &["Done", colour, size], &looked_for);
    }
}

#[test]
fn a_check_never_gets_more_names_than_it_can_have() {
    let own: Vec<_> = (1..=32).map(|number| format!("Own {number}")).collect();
    let own: Vec<_> = own.iter().map(String::as_str).collect();
    let renames = list(&[("Colour", "Shade"), ("Size", "Length")]);
    let too_many = Err(NotForRelease::TooManyNames);
    assert_eq!(check(&own, &["Colour"]).for_release(&renames), too_many);
    let two = check(&own[1..], &["Colour", "Size"]);
    assert_eq!(two.for_release(&renames), too_many);
    // Nobody needs room if nothing is put in.
    let unchanged = check(&own, &["Own 1", "Weight"]);
    assert_eq!(unchanged.for_release(&renames).unwrap(), unchanged);

    let last = check(&own[1..], &["Colour"]).for_release(&renames);
    let last = last.unwrap();
    let count = |saved: &SavedCheck| saved.to_run().names.labels.as_slice().len();
    assert_eq!(count(&last), 32);
    // The next text takes the place of this one.
    assert_eq!(count(&next(&last, ("Shade", "Tone"))), 32);
}

/// Of the build with this check.
fn hash(check: &SavedCheck) -> Hash {
    let (on, files) = build();
    BuildHash::of(&on, &files, check).unwrap().0
}

fn build() -> (BuiltOn, BTreeMap<FilePath, Hash>) {
    let on = BuiltOn::Release(ReleaseId::new("release-2").unwrap());
    let page = FilePath::new("pages/steps.php").unwrap();
    (on, BTreeMap::from([(page, Hash::of(b"one"))]))
}

/// All versions from before stay as they are, and so does every yes that was given to one. It guards what the types
/// do already.
#[test]
fn without_a_new_text_a_build_keeps_its_row_and_its_hash() {
    let (check, saved) = (everywhere(), SavedCheck::from(everywhere()));
    let row = serde_json::to_string(&check).unwrap();
    assert_eq!(serde_json::to_string(&saved).unwrap(), row);
    let read: SavedCheck = serde_json::from_str(&row).unwrap();
    assert_eq!(read, saved);
    assert_eq!(*read.to_run(), check);
    // As it was counted while a build had only the frozen check.
    let (on, files) = build();
    let as_before = serde_json::to_vec(&(on, files, check)).unwrap();
    assert_eq!(hash(&saved), Hash::of(&as_before));
}

/// The value was counted by another program (Python's `json` and `hashlib`). If it changes, every yes to a build
/// with a new text stops counting.
#[test]
fn the_new_texts_are_in_the_row_and_in_the_hash() {
    let saved = check(&["Done"], &["Colour", "Done", "Size"]);
    let with = |entries| saved.for_release(&list(entries)).unwrap();
    let shade = with(&[("Colour", "Shade")]);
    let row = serde_json::to_string(&shade).unwrap();
    let frozen = serde_json::to_string(&saved).unwrap();
    let frozen = frozen.strip_suffix('}').unwrap();
    let wanted = format!(r#"{frozen},"labels":{{"Colour":"Shade"}}}}"#);
    assert_eq!(row, wanted);
    let read: SavedCheck = serde_json::from_str(&row).unwrap();
    assert_eq!(read, shade, "after a restart");

    let tone = with(&[("Colour", "Tone")]);
    let both = with(&[("Colour", "Shade"), ("Size", "Length")]);
    let hashes = [&saved, &shade, &tone, &both].map(hash);
    for (place, one) in hashes.iter().enumerate() {
        assert!(!hashes[..place].contains(one), "build {place}");
    }
    let counted = "855f70bf2b6cec802bf6b23aff0a8115f938a68e4c94a293a9e3d0026dac8ccc";
    assert_eq!(hashes[1].as_str(), counted);
}

/// Then somebody has changed the row, and nobody knows which check was approved.
#[test]
fn a_row_with_a_text_that_was_never_put_in_is_an_error() {
    let saved = check(&["Done"], &["Colour", "Done"]);
    let with = |labels: Value| {
        let mut row = json!(saved);
        row["labels"] = labels;
        serde_json::from_value::<SavedCheck>(row)
    };
    let now = saved.for_release(&list(&[("Colour", "Shade")])).unwrap();
    assert_eq!(with(json!({ "Colour": "Shade" })).unwrap(), now);
    for labels in [
        // No step looks for it, or the wish brought it.
        json!({ "Size": "Length" }),
        json!({ "Colour": "Shade", "Size": "Length" }),
        json!({ "Done": "Ready" }),
        json!({ "Colour": "Done" }),
        json!({ "Colour": "Colour" }),
    ] {
        assert!(with(labels.clone()).is_err(), "{labels}");
    }
    let mut row = json!(saved);
    row["label"] = json!({ "Colour": "Shade" });
    let read = serde_json::from_value::<SavedCheck>(row);
    assert!(read.is_err(), "the key has another name");
}
