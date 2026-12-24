//! Which wishes are on the map, and what they are built on.

use crate::room::{MapRoom, fork, marks, number, on, says, wish_says, without_build};
use crate::stage::play;
use std::collections::BTreeSet;
use yours_core::machine::MachineState;
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_testkit::build::{built, version};

#[test]
fn an_empty_ledger_gives_the_main_app_alone() {
    play(async {
        let page = MapRoom::new().await.page().await;
        assert!(marks(&page, "now").is_empty());
        assert_eq!(number(&page, "wishes").unwrap(), "0");
        assert!(says(&page, "#main-app").unwrap().contains("release-1"));
        assert!(
            says(&page, "svg[data-map=\"now\"]")
                .unwrap()
                .contains("release-1")
        );
    });
}

#[test]
fn each_wish_hangs_on_what_it_is_built_on() {
    play(async {
        let room = MapRoom::new().await;
        for row in [built("a"), built("b"), on("c", "a"), on("d", "c")] {
            room.adds(&row).await;
        }
        let page = room.page().await;
        let found = marks(&page, "now");
        let parents: Vec<_> = found
            .iter()
            .map(|(number, mark)| (*number, mark.parent.as_str()))
            .collect();
        assert_eq!(parents, [(1, "main"), (2, "main"), (3, "1"), (4, "3")]);
        assert_eq!(number(&page, "wishes").unwrap(), "4");
        // The same in words, for whoever does not see the picture.
        assert!(wish_says(&page, 3).contains("wish 1"));
        assert!(wish_says(&page, 4).contains("wish 3"));
        assert!(wish_says(&page, 1).contains("main app"));
    });
}

/// Otherwise "wish 3" on the wall would be another one tomorrow.
#[test]
fn a_number_stays_when_an_earlier_wish_ends() {
    play(async {
        let room = MapRoom::new().await;
        let ended = VersionRecord {
            state: WishState::Refused,
            ..built("a")
        };
        room.adds(&ended).await;
        room.adds(&built("b")).await;
        let page = room.page().await;
        assert_eq!(marks(&page, "now").into_keys().collect::<Vec<_>>(), [2]);
        assert_eq!(number(&page, "wishes").unwrap(), "1");
    });
}

#[test]
fn each_state_of_a_wish_has_its_place() {
    play(async {
        let states = [
            (WishState::Asked, Some("making")),
            (WishState::Sorted, Some("making")),
            (WishState::Building, Some("making")),
            (WishState::Checking, Some("making")),
            (WishState::Trying, Some("making")),
            (WishState::NotBuilt, None),
            (WishState::Refused, None),
            (WishState::Accepted, Some("ready")),
            (WishState::Live, Some("ready")),
        ];
        for (state, stage) in states {
            let room = MapRoom::new().await;
            room.adds(&VersionRecord {
                state,
                ..built("a")
            })
            .await;
            let found = marks(&room.page().await, "now");
            let found = found.get(&1).map(|mark| mark.stage.as_str());
            assert_eq!(found, stage, "{state:?}");
        }
    });
}

#[test]
fn a_wish_that_has_no_build_yet_is_there_and_one_that_lost_it_is_not() {
    play(async {
        let room = MapRoom::new().await;
        let asked = VersionRecord {
            state: WishState::Building,
            ..without_build(&built("a"))
        };
        room.adds(&asked).await;
        room.adds(&without_build(&built("replaced"))).await;
        let found = marks(&room.page().await, "now");
        assert_eq!(found.into_keys().collect::<Vec<_>>(), [1]);
    });
}

#[test]
fn the_words_tell_the_stages_and_a_shared_wish_apart() {
    play(async {
        let room = MapRoom::new().await;
        let rows = [
            built("a"),
            VersionRecord {
                cannot_start: true,
                ..built("b")
            },
            VersionRecord {
                state: WishState::Building,
                ..built("c")
            },
            VersionRecord {
                sharing: Sharing::Shared,
                ..built("d")
            },
        ];
        for row in &rows {
            room.adds(row).await;
        }
        let page = room.page().await;
        assert_eq!(marks(&page, "now")[&2].stage, "cannot-start");
        let texts: BTreeSet<_> = (1..=4)
            .map(|one| wish_says(&page, one).replace(&format!("Wish {one}"), ""))
            .collect();
        assert_eq!(texts.len(), 4, "{texts:?}");
    });
}

/// It still takes room, so it must not vanish before its machine has.
#[test]
fn a_wish_that_ended_stays_as_long_as_it_has_a_machine() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&VersionRecord {
            state: WishState::Refused,
            ..built("a")
        })
        .await;
        room.adds_machine(&fork("m-1", "a", MachineState::Retiring))
            .await;
        let found = marks(&room.page().await, "now");
        assert_eq!(found[&1].stage, "ended");
        assert_eq!(found[&1].machines, ["moving"]);
        room.adds_machine(&fork("m-1", "a", MachineState::Gone))
            .await;
        assert!(marks(&room.page().await, "now").is_empty());
    });
}

/// The map is for looking what is wrong, so it has to survive a ledger that is.
#[test]
fn a_missing_parent_or_a_circle_loses_no_wish() {
    play(async {
        let room = MapRoom::new().await;
        for row in [on("a", "nowhere"), on("b", "c"), on("c", "b"), on("d", "d")] {
            room.adds(&row).await;
        }
        let page = room.page().await;
        let found = marks(&page, "now");
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!(found[&1].parent, "main");
        assert_eq!(found[&4].parent, "main");
        assert!(
            [2, 3].iter().any(|one| found[one].parent == "main"),
            "the circle is not joined to the tree"
        );
        // The words say that something is wrong with it.
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        assert_ne!(wish_says(&page, 1), wish_says(&room.page().await, 1));
    });
}

/// `version` is only here so that nobody takes a version's ID for the number of a wish.
#[test]
fn the_page_has_no_ids_of_versions_or_machines() {
    play(async {
        let room = MapRoom::new().await;
        let row = VersionRecord {
            id: version("id-of-version"),
            ..built("a")
        };
        room.adds(&row).await;
        room.adds_machine(&fork(
            "id-of-machine",
            "id-of-version",
            MachineState::Running,
        ))
        .await;
        let page = room.page().await;
        assert_eq!(marks(&page, "now")[&1].machines, ["awake"]);
        assert!(!page.html.contains("id-of-"), "{}", page.html);
    });
}
