//! Try 1, when the change still fits: nobody asks the AI.

use crate::apply::Files;
use crate::stage::{HOME, NEW_STYLE, NOTES, STYLE, Stage, Story, files};
use yours_core::ports::updates::How;

/// Try 1 without a question. Returns the app that the people of the new version get.
fn carried_over(stage: &Stage) -> Files {
    let order = stage.order(1);
    let made = stage.good(&order);
    assert_eq!(made.how, How::CarriedOver);
    assert_eq!(stage.asked(), []);
    let old = stage.old.build.as_ref().unwrap();
    assert_eq!(made.build.made_by, old.made_by);
    // A new hash for each file of the wish, and for no other one.
    assert!(made.build.files.keys().eq(old.files.keys()));
    stage.app_of(&order.version).unwrap()
}

/// The page with both changes, the page of the wish, and what only the release changed.
fn both() -> Files {
    files(&[
        (HOME, "Welcome\nHello\nTasks\nMy notes\nHelp\nBye\n"),
        (NOTES, "The notes\n"),
        (STYLE, NEW_STYLE),
    ])
}

#[test]
fn both_sides_are_kept() {
    assert_eq!(carried_over(&Stage::new(&Story::fits())), both());
}

/// The main apps have no page here, so the pages can only come from the builds of the parent.
#[test]
fn a_wish_on_a_wish_comes_along_too() {
    let stage = Stage::new(&Story::fits().on_a_wish());
    assert_eq!(carried_over(&stage), both());
}

/// The most common case. The page has blank lines, tabs and blanks at the end of a line.
#[test]
fn a_page_that_the_release_left_alone_stays_as_it_was_checked() {
    let page = "\tHome \n\n\nTasks\n\n\n\nBye\u{306}\n";
    let with_wish = "\tHome \n\n\nTasks\n\tMy notes \n\n\n\nBye\u{306}\n";
    let stage = Stage::new(&Story {
        old: files(&[(HOME, page)]),
        wish: files(&[(HOME, with_wish)]),
        new: files(&[(HOME, page)]),
        ..Story::fits()
    });
    let app = files(&[(HOME, with_wish), (STYLE, NEW_STYLE)]);
    assert_eq!(carried_over(&stage), app);
}

/// The machine with the wish was used by people since then, and what runs in it is AI-written.
#[test]
fn only_what_was_built_and_checked_comes_along() {
    // More than was built, and something else in the place of a page that was built.
    let more = files(&[
        ("pages/extra.php", "hostile\n"),
        (STYLE, "h1 { display: none }\n"),
    ]);
    for hidden in [more, files(&[(NOTES, "hostile\n")])] {
        let stage = Stage::new(&Story {
            hidden,
            ..Story::fits()
        });
        assert_eq!(carried_over(&stage), both());
    }
}

/// A release that names only an image can have such a file.
#[test]
fn other_line_ends_in_a_file_that_the_wish_never_touched_do_not_matter() {
    let mut story = Story::fits();
    let other = files(&[("pages/other.php", "one\r\ntwo\r\n")]);
    story.new.extend(other.clone());
    let mut app = both();
    app.extend(other);
    assert_eq!(carried_over(&Stage::new(&story)), app);
}
