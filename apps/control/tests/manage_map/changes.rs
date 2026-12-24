//! It looks again by itself, and what has just changed is marked.

use crate::browser::MANAGE;
use crate::room::{MapRoom, Says, fork, is_new, marks, stands};
use crate::stage::play;
use yours_core::machine::MachineState;
use yours_core::version::{UpdateState, VersionResult};
use yours_testkit::build::built;

#[test]
fn it_loads_again_every_3_seconds_until_the_owner_holds_it_still() {
    play(async {
        let room = MapRoom::new().await;
        for (path, again) in [
            ("/map", "3"),
            ("/map?words", "3"),
            ("/map?still", ""),
            ("/map?still&words", ""),
        ] {
            assert_eq!(room.again(path).await, (200, again.to_owned()), "{path}");
        }
    });
}

#[test]
fn from_each_page_the_owner_gets_to_the_others() {
    play(async {
        let room = MapRoom::new().await;
        for (path, links) in [
            ("/map", ["/map?still", "/map?words"]),
            ("/map?words", ["/map?still&words", "/map"]),
            ("/map?still", ["/map", "/map?still&words"]),
            ("/map?still&words", ["/map?words", "/map?still"]),
        ] {
            let page = room.page_at(path).await;
            let found = page.all("a", "href");
            for link in links {
                assert!(found.contains(&link.to_owned()), "{link} on {path}");
            }
            for link in ["/", "https://app.yours.test/"] {
                assert!(found.contains(&link.to_owned()), "{link} on {path}");
            }
        }
    });
}

/// Ana's fork wakes up. Two owners look, and both see it once.
#[test]
fn a_machine_that_changed_is_marked_for_3_seconds() {
    play(async {
        let room = MapRoom::new().await;
        for id in ["a", "b"] {
            room.adds(&built(id)).await;
        }
        room.adds_machine(&fork("m-1", "a", MachineState::Sleeping))
            .await;
        let clock = &room.ours.stage.clock;
        let is_marked = async || {
            let marks = marks(&room.page().await, "now");
            assert!(!marks[&2].is_new, "nothing happened to wish 2");
            marks[&1].is_new
        };
        assert!(!is_marked().await, "nobody knows when that was");
        clock.pass(3);
        assert!(!is_marked().await);
        room.adds_machine(&fork("m-1", "a", MachineState::Waking))
            .await;
        clock.pass(3);
        assert!(is_marked().await);
        clock.pass(2);
        assert!(is_marked().await, "the second owner looks a bit later");
        clock.pass(1);
        assert!(!is_marked().await, "it would move again and again");
    });
}

#[test]
fn after_a_long_time_without_a_look_nothing_is_marked() {
    play(async {
        for (seconds, is_marked) in [(30, true), (31, false)] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.page().await;
            room.adds_machine(&fork("m-1", "a", MachineState::Running))
                .await;
            room.ours.stage.clock.pass(seconds);
            let found = marks(&room.page().await, "now");
            assert_eq!(found[&1].is_new, is_marked, "after {seconds} seconds");
        }
    });
}

#[test]
fn a_new_result_is_marked_in_the_new_tree_only() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let running = vec![stands("a", None, 1)];
        room.updates(UpdateState::Migrated, running).await;
        assert!(!marks(&room.page().await, "next")[&1].is_new);
        let passed = vec![stands("a", Some(VersionResult::Passed), 1)];
        room.updates(UpdateState::Migrated, passed).await;
        let page = room.page().await;
        assert!(marks(&page, "next")[&1].is_new);
        assert!(!marks(&page, "now")[&1].is_new);
    });
}

/// The moment that everybody waits for. A look in between that got no answer does not swallow it.
#[test]
fn the_switch_is_marked_once() {
    play(async {
        let room = MapRoom::new().await;
        room.updates(UpdateState::Switching, vec![]).await;
        assert!(!is_new(&room.page().await, "now"));
        *room.script.live.lock().unwrap() = Says::Fails;
        assert!(!is_new(&room.page().await, "now"));
        room.is_live("release-2");
        room.updates(UpdateState::Done, vec![]).await;
        assert!(is_new(&room.page().await, "now"));
        room.ours.stage.clock.pass(3);
        assert!(!is_new(&room.page().await, "now"));
    });
}

/// Hidden or not, it is the same map.
#[test]
fn to_ask_for_the_words_is_no_change() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.page().await;
        let mut owner = room.person(crate::room::OWNER).await;
        let page = owner.open(MANAGE, "/map?words").await;
        assert!(!marks(&page, "now")[&1].is_new);
    });
}
