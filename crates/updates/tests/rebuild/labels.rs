//! The release has given a label of the app another text. What was frozen stays as it is then, and the order has the
//! check of the new build. All texts are invented.

use crate::stage::{Stage, Story};
use serde_json::json;
use yours_core::ports::updates::{How, TryOrder};
use yours_core::ports::versions::RebuildOrder;
use yours_testkit::build::renamed;

/// Whoever runs the check of a version takes it from its build: the next update, the factory, and a wish on top of it.
/// With the old text it would fail in its own app.
#[test]
fn a_new_build_has_the_check_of_the_order() {
    for (story, number, how) in [
        (Story::fits(), 1, How::CarriedOver),
        (Story::fits().on_a_wish(), 1, How::CarriedOver),
        (Story::does_not_fit(), 1, How::Rebuilt),
        (Story::fits(), 2, How::Rebuilt),
    ] {
        let stage = Stage::new(&story);
        let mut order = stage.order(number);
        order.check = renamed(&order.check, "Colour", "Shade");
        // It holds the check and the hash of the build against this order.
        assert_eq!(stage.good(&order).how, how, "try {number}");
    }
}

/// What the AI hears in this try.
fn asked(story: &Story, number: u8, change: impl FnOnce(&mut TryOrder)) -> RebuildOrder {
    let stage = Stage::new(story);
    let mut order = stage.order(number);
    change(&mut order);
    stage.tries(&order).unwrap();
    let mut asked = stage.asked();
    assert_eq!(asked.len(), 1);
    asked.remove(0)
}

/// It has the names as they were frozen. A new one would tell the AI what the check looks for, and the reply cache
/// would not know the question again.
#[test]
fn a_new_text_changes_nothing_in_the_question() {
    let names =
        json!({ "links": ["My notes"], "headings": ["Notes"], "labels": [], "records": [] });
    for (story, number) in [
        (Story::does_not_fit(), 1),
        (Story::fits(), 2),
        (Story::fits().on_a_wish(), 3),
    ] {
        let without = asked(&story, number, |_| {});
        assert_eq!(json!(without.names), names, "try {number}");
        let with = asked(&story, number, |order| {
            order.check = renamed(&order.check, "Colour", "Shade");
        });
        assert_eq!(with, without, "try {number}");
        let one_update_later = asked(&story, number, |order| {
            let old = order.old.build.as_mut().unwrap();
            old.check = renamed(&old.check, "Colour", "Shade");
            order.check = renamed(&old.check, "Shade", "Tone");
        });
        assert_eq!(one_update_later, without, "try {number}");
    }
}
