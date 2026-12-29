//! What the test can't tell: each file as a place, and each part by its number.

use control::manage::wishes::places::unsure;
use yours_core::formats::change::{Block, Change, FilePath};
use yours_core::text::{Few, Text};
use yours_testkit::build::{school_time, version};
use yours_wishes::accept::Trying;
use yours_wishes::build::NotNoticed;

fn path(file: &str) -> FilePath {
    FilePath::new(file).unwrap()
}

/// A part that makes this file.
fn new(file: &str) -> Block {
    Block::New {
        file: path(file),
        content: "One\n".to_owned(),
    }
}

/// A part that changes this file.
fn edit(file: &str) -> Block {
    Block::Edit {
        file: path(file),
        find: Text::new("One\n").unwrap(),
        replace: "Two\n".to_owned(),
    }
}

fn change(parts: &[Block]) -> Change {
    Few::new(parts.to_vec()).unwrap()
}

/// The test passed without each of these parts. `with` are the ones that don't fit without it.
fn passed_without(parts: &[(u8, &str, &[u8])], not_looked_at: &[u8]) -> Trying {
    let parts = parts.iter().map(|(block, file, with)| NotNoticed {
        block: *block,
        file: path(file),
        with: with.to_vec(),
    });
    Trying {
        wish: version("steps"),
        until: school_time(),
        says: "It ticks two steps.".to_owned(),
        not_noticed: parts.collect(),
        not_looked_at: not_looked_at.to_vec(),
        cards: vec![],
        owner_checks: yours_wishes::build::OwnerChecks::Passed,
    }
}

/// The only list of these words.
#[test]
fn each_file_has_its_words() {
    let shared = "something that every page shares";
    let looks = "how it looks: colours, sizes and spaces";
    for (part, words) in [
        (new("pages/week.php"), "the new page"),
        (edit("pages/home.php"), "the start page"),
        (edit("pages/assignment.php"), "the page of an assignment"),
        (edit("pages/assignments.php"), "the page \"Assignments\""),
        (
            edit("pages/new-assignment.php"),
            "the page \"New assignment\"",
        ),
        (edit("pages/submissions.php"), "the page \"Submissions\""),
        (edit("pages/messages.php"), "the page \"Messages\""),
        // A page of an earlier wish. We know no other name of it.
        (edit("pages/week.php"), "the page \"week\""),
        (edit("pages/plans/next-week.php"), "the page \"next-week\""),
        (edit("public/app.css"), looks),
        (new("public/week.css"), looks),
        (edit("lib/html.php"), shared),
        (new("lib/week.php"), shared),
        (edit("public/index.php"), shared),
    ] {
        let (Block::New { file, .. } | Block::Edit { file, .. }) = &part;
        let trying = passed_without(&[(1, file.as_str(), &[])], &[]);
        assert_eq!(
            unsure(&change(std::slice::from_ref(&part)), &trying).places,
            [words],
            "{part:?}"
        );
    }
}

#[test]
fn nothing_that_the_test_missed_is_left_out() {
    let parts = change(&[
        new("pages/week.php"),
        edit("pages/home.php"),
        edit("public/app.css"),
        // It changes the page that the first part made, so it is still a new one.
        edit("pages/week.php"),
        new("lib/dates.php"),
        edit("lib/dates.php"),
        edit("pages/messages.php"),
    ]);
    // Without part 5, the last two don't fit. Nobody tried it without part 2.
    let found = unsure(
        &parts,
        &passed_without(
            &[
                (3, "public/app.css", &[]),
                (4, "pages/week.php", &[]),
                (5, "lib/dates.php", &[6, 7]),
            ],
            &[2],
        ),
    );
    // In the order of the parts.
    let places = [
        "the start page",
        "how it looks: colours, sizes and spaces",
        "the new page",
        "something that every page shares",
        "the page \"Messages\"",
    ];
    assert_eq!(found.places, places);
    let sentences = [
        "It still passed without part 3 (public/app.css).",
        "It still passed without part 4 (pages/week.php).",
        "It still passed without parts 5, 6 and 7 (lib/dates.php, pages/messages.php).",
        "We didn't try it without part 2 (pages/home.php).",
    ];
    assert_eq!(found.parts, sentences);
}

#[test]
fn each_place_is_named_once() {
    let two_styles = change(&[
        edit("public/app.css"),
        edit("lib/html.php"),
        edit("public/app.css"),
    ]);
    let trying = passed_without(
        &[(1, "public/app.css", &[]), (3, "public/app.css", &[])],
        &[],
    );
    let looks = "how it looks: colours, sizes and spaces";
    assert_eq!(unsure(&two_styles, &trying).places, [looks]);
    // With only "the new page", a person looks at one of them.
    let two_pages = change(&[
        edit("pages/home.php"),
        new("pages/week.php"),
        new("pages/day.php"),
    ]);
    let trying = passed_without(&[], &[1, 2, 3]);
    let found = unsure(&two_pages, &trying);
    assert_eq!(found.places, ["the start page", "the new pages"]);
    let sentence = "We didn't try it without parts 1, 2 and 3 (pages/home.php, pages/week.php, pages/day.php).";
    assert_eq!(found.parts, [sentence]);
}

/// The two come from different places, so they could differ after damage. Then we say too much, not too little.
#[test]
fn a_part_that_is_not_in_the_change_is_told_too() {
    let one = change(&[new("pages/week.php")]);
    let found = unsure(&one, &passed_without(&[], &[7]));
    assert_eq!(found.places, ["something that every page shares"]);
    assert_eq!(found.parts, ["We didn't try it without part 7."]);
}

#[test]
fn if_the_test_noticed_every_part_there_is_nothing_to_name() {
    let found = unsure(&change(&[new("pages/week.php")]), &passed_without(&[], &[]));
    assert!(
        found.places.is_empty() && found.parts.is_empty(),
        "{found:?}"
    );
    // The same change, so that this doesn't pass because nothing is ever found.
    let trying = passed_without(&[(1, "pages/week.php", &[])], &[]);
    assert_eq!(
        unsure(&change(&[new("pages/week.php")]), &trying)
            .places
            .len(),
        1
    );
}
