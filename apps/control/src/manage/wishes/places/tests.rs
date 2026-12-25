//! What `tests/wishes/places.rs` leaves open.

use super::{Unsure, unsure};
use yours_core::formats::change::{Block, FilePath};
use yours_core::text::{Few, Text};
use yours_testkit::build::{school_time, version};
use yours_wishes::accept::Trying;

fn new(file: &str) -> Block {
    Block::New {
        file: FilePath::new(file).unwrap(),
        content: "One\n".to_owned(),
    }
}

/// Nobody tried it without these parts.
fn not_tried(parts: &[Block], numbers: &[u8]) -> Unsure {
    let trying = Trying {
        wish: version("steps"),
        until: school_time(),
        says: "It ticks two steps.".to_owned(),
        not_noticed: vec![],
        not_looked_at: numbers.to_vec(),
        cards: vec![],
        owner_checks: yours_wishes::build::OwnerChecks::Passed,
    };
    unsure(&Few::new(parts.to_vec()).unwrap(), &trying)
}

/// With "the new page", somebody could look at the other one and think that all is well.
#[test]
fn one_of_two_new_pages_is_not_the_new_page() {
    let two = [new("pages/week.php"), new("pages/day.php")];
    assert_eq!(not_tried(&two, &[2]).places, ["the new pages"]);
    let with_a_style = [new("pages/week.php"), new("pages/week.css")];
    assert_eq!(not_tried(&with_a_style, &[1]).places, ["the new page"]);
    let looks = "how it looks: colours, sizes and spaces";
    assert_eq!(not_tried(&with_a_style, &[2]).places, [looks]);
}

/// Only `pages/home.php` is the start page.
#[test]
fn a_page_in_a_folder_has_its_own_name() {
    let edit = Block::Edit {
        file: FilePath::new("pages/plans/home.php").unwrap(),
        find: Text::new("One\n").unwrap(),
        replace: "Two\n".to_owned(),
    };
    assert_eq!(not_tried(&[edit], &[1]).places, ["the page \"home\""]);
}

/// Parts count from 1. After damage, a number can stand there twice, or be none.
#[test]
fn a_damaged_list_of_parts_is_still_told() {
    let found = not_tried(&[new("lib/week.php")], &[1, 0, 1]);
    assert_eq!(found.places, ["something that every page shares"]);
    let sentence = "We didn't try it without parts 0 and 1 (lib/week.php).";
    assert_eq!(found.parts, [sentence]);
}
