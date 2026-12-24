//! Who sees what the other app saved.

use crate::stage::{App, Hides, NEW_TEXT, OLD_TEXT, Plan, Stage, TEACHER};
use yours_core::version::OldVersionSafety::{self, Safe, Unsafe};
use yours_testkit::answers::html;

fn safety(change: impl FnOnce(&mut Plan)) -> OldVersionSafety {
    Stage::new(change).answer().unwrap().unwrap()
}

/// Neither may hide what the other one saved, not even from one person only.
#[test]
fn a_text_that_only_one_app_shows_makes_it_unsafe() {
    for (viewer, text) in [
        (App::New, OLD_TEXT),
        (App::Old, NEW_TEXT),
        // Its own text. The other one shows it to somebody who should not see it, say.
        (App::Old, OLD_TEXT),
        (App::New, NEW_TEXT),
    ] {
        for from in [None, Some(TEACHER)] {
            let hides = Hides { viewer, text, from };
            let found = safety(|plan| plan.hides.push(hides));
            assert_eq!(found, Unsafe, "{viewer:?} hides \"{text}\" from {from:?}");
        }
    }
}

/// Each app would find its own one after the checks of both.
#[test]
fn the_same_text_in_the_checks_of_both_releases_hides_nothing() {
    let same = |plan: &mut Plan| plan.owner_new.types = OLD_TEXT;
    assert_eq!(safety(same), Safe);
    for viewer in [App::Old, App::New] {
        let found = safety(|plan| {
            same(plan);
            plan.sees_only_its_own = Some(viewer);
        });
        assert_eq!(found, Unsafe, "{viewer:?} reads nothing of the other one");
    }
}

/// Then nobody has seen that one app reads what the other one saves.
#[test]
fn without_a_text_that_both_show_nothing_is_proven() {
    let types_nothing = |plan: &mut Plan, app| match app {
        App::Old => plan.owner_old.types = "",
        App::New => plan.owner_new.types = "",
    };
    for app in [App::Old, App::New] {
        assert_eq!(safety(|plan| types_nothing(plan, app)), Unsafe, "{app:?}");
    }
    for (text, viewers) in [(OLD_TEXT, App::Old), (NEW_TEXT, App::New)] {
        let found = safety(|plan| {
            for viewer in [viewers, viewers.other()] {
                let from = None;
                plan.hides.push(Hides { viewer, text, from });
            }
        });
        assert_eq!(found, Unsafe, "neither shows \"{text}\"");
    }
    assert_eq!(safety(|plan| plan.owner_old.types = "7 chars"), Unsafe);
    assert_eq!(safety(|plan| plan.owner_old.types = "8 chars!"), Safe);
}

/// The name of a teacher who was chosen in a list, say.
#[test]
fn a_text_that_stood_there_before_does_not_count() {
    let name = "Mira Lumen";
    for shows in [App::Old, App::New] {
        let found = safety(|plan| {
            plan.owner_old.types = name;
            plan.always.push((shows, name));
        });
        assert_eq!(found, Unsafe, "it proves nothing, although both show it");
        let found = safety(|plan| {
            plan.owner_old.also_types = name;
            plan.always.push((shows, name));
            plan.hides.push(Hides {
                viewer: shows.other(),
                text: name,
                from: None,
            });
        });
        assert_eq!(found, Safe, "and it breaks nothing");
    }
}

#[test]
fn a_text_that_does_not_count_can_be_missing() {
    // The stage shows the texts of the wishes only in the old version.
    assert_eq!(safety(|_| {}), Safe);
    let found = safety(|plan| {
        plan.owner_old.also_types = "7 chars";
        plan.hides.push(Hides {
            viewer: App::New,
            text: "7 chars",
            from: None,
        });
    });
    assert_eq!(found, Safe);
}

/// An error page can repeat what was sent.
#[test]
fn a_text_on_a_page_with_an_error_is_not_shown() {
    let found = safety(|plan| {
        // Both show this one, so only the other one decides.
        plan.owner_old.also_types = "A text that both show";
        plan.hides.push(Hides {
            viewer: App::New,
            text: OLD_TEXT,
            from: None,
        });
        plan.page = Some((0, App::New, Ok(html(500, OLD_TEXT))));
    });
    assert_eq!(found, Unsafe);
}

/// A page shows one space for many.
#[test]
fn spaces_make_no_other_text() {
    let found = safety(|plan| plan.owner_old.types = "Read  page 12,\n  then stop ");
    assert_eq!(found, Safe);
}
