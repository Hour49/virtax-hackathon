//! Whoever made a wish decides what its machine says about its files. So only a fresh machine from the clean point of
//! a main app is asked for them, and a lie changes nothing that is stored or published.

use crate::outside::{App, HOSTILE, Lies};
use crate::stage::{HOME, NEW_STYLE, STYLE, Stage, Story, files, same};
use yours_core::ports::updates::How;

/// On the main app, on another wish, and as the third one on top of each other. The last one asks the AI in try 1.
fn stories() -> [Story; 4] {
    [
        Story::fits(),
        Story::fits().on_a_wish(),
        Story::fits().on_two_wishes(),
        Story::does_not_fit().on_two_wishes(),
    ]
}

/// The machine of the main app that people use would lie too. The old side is only needed for the merge.
#[test]
fn only_the_clean_points_of_the_main_apps_are_asked_for_files() {
    for story in stories() {
        for number in 1..=3 {
            let stage = Stage::new(&story);
            stage.good(&stage.order(number));
            let mut expected = vec![stage.point_of(App::NewMain)];
            if number == 1 {
                expected.push(stage.point_of(App::OldMain));
                expected.sort();
            }
            let what = format!("try {number}, {} wishes below", story.below);
            assert_eq!(stage.asked_for_files(), expected, "{what}");
        }
    }
}

/// Every machine lies that can. The change, the files, their hashes and the questions stay the same.
#[test]
fn a_lie_about_the_files_changes_nothing() {
    for story in stories() {
        for number in 1..=3 {
            let honest = Stage::new(&story);
            let build = same(honest.good(&honest.order(number)));
            let stage = Stage::new(&story);
            stage.lies(Lies::Everybody);
            let what = format!("try {number}, {} wishes below", story.below);
            assert_eq!(same(stage.good(&stage.order(number))), build, "{what}");
            assert_eq!(stage.asked(), honest.asked(), "{what}");
        }
    }
}

/// Its own code runs in our machine anyway. But this line would stand in our wish, for whoever reads or shares it.
#[test]
fn a_new_parent_cannot_put_a_line_into_the_wish_of_somebody_else() {
    let page = |first: &str, notes: &str, last: &str| {
        let lines = format!("{first}\n1\n2\n{notes}3\n4\n5\n6\n7\n8\n9\n{last}");
        files(&[(HOME, &lines)])
    };
    let story = Story {
        old: page("Home", "", ""),
        wish: page("Home", "My notes\n", ""),
        new: page("Welcome", "", ""),
        ..Story::fits()
    };
    let stage = Stage::new(&story.on_a_wish());
    stage.lies(Lies::One(App::NewParent, page("Welcome", "", HOSTILE)));
    let order = stage.order(1);
    assert_eq!(stage.good(&order).how, How::CarriedOver);
    let mut expected = page("Welcome", "My notes\n", "");
    expected.extend(files(&[(STYLE, NEW_STYLE)]));
    assert_eq!(stage.app_of(&order.version), Ok(expected));
}

/// The other wish had a bad line in a page that both have changed. It was built again without it, and the release has
/// repaired another line there. Its old machine says that all this was so before: then our wish would bring both back.
#[test]
fn an_old_parent_cannot_undo_what_the_release_has_repaired() {
    let story = Story {
        old: files(&[(HOME, "Not escaped\nHello\nHOSTILE\nTasks\nHelp\nBye\n")]),
        wish: files(&[(
            HOME,
            "Not escaped\nHello\nHOSTILE\nTasks\nMy notes\nHelp\nBye\n",
        )]),
        new: files(&[(HOME, "Escaped\nHello\nTasks\nHelp\nBye\n")]),
        ..Story::fits()
    };
    let lie = Lies::One(App::OldParent, story.new.clone());
    let stage = Stage::new(&story.on_a_wish());
    stage.lies(lie);
    let order = stage.order(1);
    assert_eq!(stage.good(&order).how, How::CarriedOver);
    let expected = files(&[
        (HOME, "Escaped\nHello\nTasks\nMy notes\nHelp\nBye\n"),
        (STYLE, NEW_STYLE),
    ]);
    assert_eq!(stage.app_of(&order.version), Ok(expected));
}
