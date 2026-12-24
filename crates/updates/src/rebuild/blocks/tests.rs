//! The blocks have to make exactly the files that are published.

#[path = "../../../tests/rebuild/apply.rs"]
mod apply;
mod more;

use self::apply::apply;
use super::blocks;
use crate::rebuild::merge::Files;
use yours_core::formats::change::{Block, Change, FilePath};

const PAGE: &str = "pages/home.php";

fn files(all: &[(&str, &str)]) -> Files {
    let all = all.iter();
    all.map(|(path, text)| (FilePath::new(*path).unwrap(), text.as_bytes().to_vec()))
        .collect()
}

/// The change, after a look that it makes these files and nothing else.
fn change(new: &Files, merged: &Files) -> Change {
    let change = blocks(new, merged).unwrap();
    assert_eq!(apply(new, &change).as_ref(), Ok(merged), "{change:?}");
    change
}

/// How many lines each block of one file looks for.
fn finds(new: &str, merged: &str) -> Vec<usize> {
    let change = change(&files(&[(PAGE, new)]), &files(&[(PAGE, merged)]));
    let blocks = change.as_slice().iter();
    blocks
        .map(|block| match block {
            Block::Edit { find, .. } => find.as_str().lines().count(),
            Block::New { .. } => panic!("the file is there already"),
        })
        .collect()
}

/// Every text of up to four lines, out of two kinds of lines and blank ones.
fn short_texts() -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..4 {
        let longer = last.iter();
        let longer = longer.flat_map(|text| ["a", "b", ""].map(|line| format!("{text}{line}\n")));
        last = longer.collect();
        all.extend_from_slice(&last);
    }
    all
}

/// Also where many lines are equal. Only a file without any text can't be changed by a block, and one that
/// stays as it is has no place to change.
#[test]
fn the_change_makes_these_files() {
    let texts = short_texts();
    for new in &texts {
        for merged in &texts {
            let (there, wanted) = (files(&[(PAGE, new)]), files(&[(PAGE, merged)]));
            if new == merged || new.trim().is_empty() {
                let made = blocks(&there, &wanted);
                assert!(made.is_err(), "{new:?} -> {merged:?}: {made:?}");
            } else {
                change(&there, &wanted);
            }
        }
        let made = change(&files(&[]), &files(&[(PAGE, new)]));
        let file = FilePath::new(PAGE).unwrap();
        let content = new.clone();
        assert_eq!(made.as_slice(), [Block::New { file, content }]);
    }
}

/// The numbers from 0, one on each line. The lines at these places are `changed` instead.
fn numbers(lines: usize, changed: &[usize]) -> String {
    let all = (0..lines).map(|number| match changed.contains(&number) {
        true => "changed\n".to_owned(),
        false => format!("{number}\n"),
    });
    all.collect()
}

/// The next question to the AI shows them, so they say what the wish changed and not more.
#[test]
fn each_changed_place_has_a_block_with_a_few_lines_around_it() {
    let old = numbers(200, &[]);
    assert_eq!(finds(&old, &numbers(200, &[100])), [7]);
    assert_eq!(finds(&old, &numbers(200, &[20, 100, 180])), [7, 7, 7]);

    // Twice the same lines around it: three are not enough, then ten are not, then only the whole file is.
    let twice = |around: usize, first: &str| {
        let around = numbers(around, &[]);
        format!("{around}{first}\n{around}middle\n{around}old\n{around}")
    };
    for (around, most) in [(5, 21), (15, 61)] {
        let found = finds(&twice(around, "old"), &twice(around, "changed"));
        assert!(found.len() == 1 && found[0] <= most, "{around}: {found:?}");
    }
    let (new, merged) = ("same\n".repeat(80), "same\n".repeat(81));
    assert_eq!(finds(&new, &merged), [80]);
}

/// Every block changes the file for the next one.
#[test]
fn a_block_finds_its_text_when_its_turn_comes() {
    let part = |line: &str| format!("1\n2\n3\n{line}\n4\n5\n6\n");
    let all = |[first, last]: [&str; 2]| {
        let between = "between\n".repeat(20);
        format!("{}{between}{}", part(first), part(last))
    };
    // The first one makes a second place for the text that the next one looks for.
    let (new, merged) = (all(["one", "two"]), all(["two", "three"]));
    change(&files(&[(PAGE, &new)]), &files(&[(PAGE, &merged)]));
    // Three blank lines around it are no text to find.
    let (new, merged) = ("top\n\n\n\n\n\n\nend\n", "top\n\n\n\nwish\n\n\n\nend\n");
    change(&files(&[(PAGE, new)]), &files(&[(PAGE, merged)]));
}

#[test]
fn a_change_with_too_many_places_has_one_block_for_each_file() {
    let places = |count: usize| (1..=count).map(|place| place * 10).collect::<Vec<_>>();
    let text = |changed: &[usize]| numbers(400, changed);
    assert_eq!(finds(&text(&[]), &text(&places(32))).len(), 32);
    assert_eq!(finds(&text(&[]), &text(&places(33))).len(), 1);

    // Both files together have too many.
    let two = |text: &str| files(&[("lib/menu.php", text), (PAGE, text)]);
    let made = change(&two(&text(&[])), &two(&text(&places(20))));
    assert_eq!(made.as_slice().len(), 2);
}

/// `Build::files` would name a file that the change doesn't make.
#[test]
fn a_file_that_no_block_can_make_is_an_error() {
    let there = files(&[("lib/menu.php", "menu\n"), (PAGE, "home\n")]);
    let wish = files(&[("lib/menu.php", "wish\n"), (PAGE, "wish\n")]);
    assert_eq!(change(&there, &wish).as_slice().len(), 2);

    let nothing_left = files(&[("lib/menu.php", "wish\n"), (PAGE, "home\n")]);
    assert!(blocks(&there, &nothing_left).is_err());
    let is_empty = files(&[("lib/menu.php", "menu\n"), (PAGE, "")]);
    assert!(blocks(&is_empty, &wish).is_err());
    assert!(blocks(&there, &files(&[])).is_err(), "a change has a block");
}
