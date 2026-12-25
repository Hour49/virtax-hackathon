//! Wishes on top of each other: their files are those of the main app and then the change of each build. The machines
//! are honest here. `lies.rs` has the others.

use crate::apply::Files;
use crate::outside::App;
use crate::stage::{HOME, MORE, NEW_STYLE, NOTES, NOTHING, STYLE, Stage, Story, files, sources};
use crate::wrong::{SECRET, WRONG, on_the_old_side};
use std::collections::BTreeSet;
use yours_core::files::files_of;
use yours_core::formats::change::{Block, FilePath};
use yours_core::ports::updates::{How, NoBuild};
use yours_core::ports::versions::Rebuilt;
use yours_core::text::{Few, Text};

/// The first and the third one have changed the same page. It is neither in the build of the second one nor in the
/// main app, so whoever looks only there would take it for a lie. Whose wishes they are is in no build.
#[test]
fn the_third_wish_on_top_of_each_other_comes_along() {
    let stage = Stage::new(&Story::fits().on_two_wishes());
    let order = stage.order(1);
    assert_eq!(stage.good(&order).how, How::CarriedOver);
    assert_eq!(stage.asked(), []);
    let expected = files(&[
        ("pages/below-2.php", "A page of its own\n"),
        (HOME, "Welcome\nHello\nTasks\nMy notes\nHelp\nBye\n"),
        (NOTES, "The notes\n"),
        (STYLE, NEW_STYLE),
    ]);
    assert_eq!(stage.app_of(&order.version), Ok(expected));
}

/// The machine of another wish has more than its files: whatever its code has left in the memory before the clean point was
/// taken. So the new version starts from the main app. The fleet gets all files that a build on the way or the change
/// makes, each once and as it is at the end, and no other one of the main app. The build names only those of its own
/// change (`Stage::good`), or the next update could not make them again.
#[test]
fn a_new_version_starts_from_the_main_app_with_the_files_of_all_on_the_way() {
    let fits = Story::fits;
    for (what, story) in [
        ("on the main app", fits()),
        ("on a wish", fits().on_a_wish()),
        ("on two wishes", fits().on_two_wishes()),
        ("not fitting", Story::does_not_fit().on_two_wishes()),
        ("on a busy wish", Story::on_a_busy_wish()),
    ] {
        for number in 1..=3 {
            let what = format!("{what}, try {number}");
            let stage = Stage::new(&story);
            let order = stage.order(number);
            let build = stage.good(&order).build;
            let on_the_way = order.parent.made_of.builds.iter().chain([&build]);
            let named: BTreeSet<_> = on_the_way.flat_map(|build| build.files.keys()).collect();
            let mut expected = stage.app_of(&order.version).unwrap();
            expected.retain(|path, _| named.contains(path));

            let mut published = stage.published();
            let new = published.pop().unwrap();
            assert_eq!(published, [], "{what}: one publish");
            assert_eq!(new.parent, stage.point_of(App::NewMain), "{what}");
            assert_eq!(new.files, sources(expected), "{what}");
        }
    }
}

/// The second wish has taken a line of the first one away, changed another and made a page, and the third one changes both
/// pages. Whoever takes the files of the builds one after the other has three home pages, and only the last one is right.
#[test]
fn what_a_wish_in_the_middle_took_away_stays_away() {
    let stage = Stage::new(&Story::on_a_busy_wish());
    let order = stage.order(1);
    assert_eq!(stage.good(&order).how, How::CarriedOver);
    assert_eq!(stage.asked(), []);
    let mut expected = files(&[
        (HOME, "Welcome\nHello\nTasks\nMy notes\nGood night\n"),
        (MORE, "More\nMine\n"),
    ]);
    let published = stage.published().pop().unwrap().files;
    assert_eq!(published, sources(expected.clone()));
    expected.extend(files(&[(STYLE, NEW_STYLE)]));
    assert_eq!(stage.app_of(&order.version), Ok(expected));
}

/// Nobody can merge without the true old files, and the AI does not need them.
#[test]
fn an_old_side_that_is_not_as_built_asks_the_ai_in_the_same_try() {
    for (what, breaks) in WRONG {
        for place in 0..3 {
            let stage = Stage::new(&Story::fits().on_two_wishes());
            let mut order = stage.order(1);
            breaks(on_the_old_side(&mut order, place));
            let made = stage.good(&order);
            assert_eq!(made.how, How::Rebuilt, "{what}, build {place}");
            assert_eq!(stage.asked().len(), 1, "{what}, build {place}");
        }
    }
}

/// Nothing can be built on it, and the ledger says the same tomorrow. So it does not wait, and no question is paid.
#[test]
fn a_new_side_that_is_not_as_built_costs_a_try_and_asks_nobody() {
    let why = "The files of the version that this one is built on can't be made again.";
    for (what, breaks) in WRONG {
        for (place, number) in [(0, 1), (0, 2), (0, 3), (1, 1), (1, 2), (1, 3)] {
            let stage = Stage::new(&Story::fits().on_two_wishes());
            let mut order = stage.order(number);
            breaks(&mut order.parent.made_of.builds[place]);
            let why = why.to_owned();
            let answer = stage.tries(&order);
            let what = format!("{what}, build {place}, try {number}");
            assert_eq!(answer, Err(NoBuild::NotUsable { why }), "{what}");
            assert_eq!(stage.asked(), [], "{what}");
            assert_eq!(stage.left(), NOTHING, "{what}");
        }
    }
}

/// The ledger keeps the change and the hashes, and no file. The next update makes the files again from that, and so do
/// the first build of a wish on this one and "Try it".
#[test]
fn what_is_stored_can_be_made_again() {
    let fits = Story::fits;
    for story in [fits(), fits().on_a_wish(), fits().on_two_wishes()] {
        for number in 1..=2 {
            let stage = Stage::new(&story);
            let order = stage.order(number);
            let made = stage.good(&order);
            let main = sources(stage.files_of(&stage.point_of(App::NewMain)));
            let mut builds = order.parent.made_of.builds.clone();
            builds.push(made.build);
            let again = files_of(main, &builds).unwrap().into_iter();
            let again: Files = again.map(|file| (file.path, file.content)).collect();
            let what = format!("try {number}, {} wishes below", story.below);
            assert_eq!(Ok(again), stage.app_of(&order.version), "{what}");
        }
    }
}

/// `Rebuild` says that its change fits. If it has seen other files than we have, nothing of it is published, and the
/// reason repeats nothing of what it has seen.
#[test]
fn an_answer_that_does_not_fit_our_files_costs_a_try() {
    for number in 1..=3 {
        let stage = Stage::new(&Story::does_not_fit().on_a_wish());
        let block = Block::Edit {
            file: FilePath::new(HOME).unwrap(),
            find: Text::new(SECRET).unwrap(),
            replace: String::new(),
        };
        let answer = Rebuilt {
            change: Few::new(vec![block]).unwrap(),
            ..stage.answer(number)
        };
        let (id, rebuild) = (&stage.old.id, &stage.outside.rebuild);
        rebuild.answer(id, number, Ok(answer));
        match stage.tries(&stage.order(number)) {
            Err(NoBuild::NotUsable { why }) => {
                assert!(!why.is_empty() && !why.contains("secret"), "{why}");
            }
            other => panic!("try {number}: {other:?}"),
        }
        assert_eq!(stage.asked().len(), 1);
        assert_eq!(stage.left(), NOTHING);
    }
}
