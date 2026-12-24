//! A level grows while an update is going on.

use crate::room::{MapRoom, fork, number, says, stands, wish_says};
use crate::stage::play;
use crate::wood::{TREE, branches, by_itself, by_the_ai, failed, levels};
use yours_core::machine::MachineState;
use yours_core::version::{UpdateState, VersionResult as R};
use yours_testkit::build::built;

/// Seven wishes, each with another result.
async fn growing() -> MapRoom {
    let room = MapRoom::new().await;
    let results = [
        ("a", Some(R::Passed), 1),
        ("b", Some(R::Passed), 2),
        ("c", Some(R::Failed), 3),
        ("d", Some(R::NeedsPerson), 1),
        ("e", Some(R::Unsure), 1),
        ("f", None, 1),
        ("g", None, 0),
    ];
    let mut all = vec![];
    for (id, result, tries) in results {
        room.adds(&built(id)).await;
        all.push(stands(id, result, tries));
    }
    room.updates(UpdateState::Migrated, all).await;
    let rows = vec![
        ("a", by_itself().row("a", "a-2")),
        ("b", by_the_ai(2).row("b", "b-2")),
        ("c", failed(true).row("c", "c-2")),
    ];
    // The same update as in `updates`, now with its rows.
    let first = room.ledger_update().await;
    room.keeps(first, rows).await;
    room
}

impl MapRoom {
    async fn ledger_update(&self) -> yours_core::version::UpdateRecord {
        use yours_core::ports::ledger::Ledger;
        self.ledger.updates().await.unwrap().pop().unwrap()
    }

    async fn keeps(
        &self,
        mut update: yours_core::version::UpdateRecord,
        rows: Vec<(&str, yours_core::version::TestedVersion)>,
    ) {
        use yours_core::ports::ledger::Ledger;
        let rows = rows.into_iter();
        update.versions = rows
            .map(|(id, row)| (yours_testkit::build::version(id), row))
            .collect();
        self.ledger.save_update(&update).await.unwrap();
    }
}

#[test]
fn the_new_level_says_how_each_wish_stands() {
    play(async {
        let page = growing().await.tree().await;
        assert_eq!(levels(&page), ["release-1 live", "release-2 next"]);
        let found = branches(&page);
        let ways = [
            "self", "ai 2", "failed", "differs", "unsure", "tested", "waits",
        ];
        for (branch, way) in found.values().zip(ways) {
            assert_eq!(branch.past(), format!("release-1 made, release-2 {way}"));
        }
        assert!(wish_says(&page, 1).contains("release-2: works by itself."));
        assert!(wish_says(&page, 2).contains("release-2: works, rebuilt by the AI, 2nd try."));
    });
}

/// It is a test on a copy. Everybody is where they were.
#[test]
fn it_never_says_that_somebody_has_moved() {
    play(async {
        let page = growing().await.tree().await;
        for name in ["self", "ai", "old", "main"] {
            assert_eq!(number(&page, name).unwrap(), "0", "{name}");
        }
        for one in 1..=7 {
            let words = wish_says(&page, one);
            for no in ["came along", "kept the old", "normal app for now"] {
                assert!(!words.contains(no), "{words}");
            }
        }
    });
}

/// The run says what it knows only later. Until then all that people can use waits.
#[test]
fn before_the_new_app_is_tested_every_wish_waits() {
    play(async {
        for state in [UpdateState::Planned, UpdateState::Copied] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.updates(state, vec![]).await;
            let past = "release-1 made, release-2 waits";
            assert_eq!(branches(&room.tree().await)[&1].past(), past, "{state:?}");
        }
    });
}

/// The live database switches first, and the ledger hears of it a moment later.
#[test]
fn what_is_live_already_is_not_called_a_test() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let passed = vec![stands("a", Some(R::Passed), 1)];
        room.updates(UpdateState::Switching, passed).await;
        room.is_live("release-2");
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 past", "release-2 live"]);
        assert!(
            says(&page, "#main-app")
                .unwrap()
                .contains("release-2 is live")
        );
        assert!(!page.text().contains("on a copy"));
    });
}

/// From the switch on it is a level like the others, also before it is cleared up.
#[test]
fn with_the_switch_it_becomes_the_live_level() {
    play(async {
        let room = growing().await;
        let mut done = room.ledger_update().await;
        done.state = UpdateState::Done;
        let rows = vec![
            ("a", by_itself().row("a", "a-2")),
            ("c", failed(true).row("c", "c-2")),
        ];
        room.keeps(done, rows).await;
        room.is_live("release-2");
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 past", "release-2 live"]);
        let found = branches(&page);
        assert_eq!(found[&1].past(), "release-1 made, release-2 self");
        assert_eq!(found[&3].past(), "release-1 made, release-2 old");
        assert_eq!(number(&page, "self").unwrap(), "1");
    });
}

/// The machines of the tests are on the map. A leaf is a machine that somebody can use.
#[test]
fn leaves_are_the_machines_that_serve_people() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.adds_machine(&fork("m-1", "a", MachineState::Sleeping))
            .await;
        room.adds_machine(&fork("m-2", "a", MachineState::Gone))
            .await;
        let test = yours_core::machine::MachineRecord {
            world: crate::room::test_world(),
            ..fork("m-3", "a", MachineState::Running)
        };
        room.adds_machine(&test).await;
        assert_eq!(branches(&room.tree().await)[&1].machines, ["asleep"]);
    });
}

#[test]
fn it_loads_again_often_only_while_something_is_going_on() {
    play(async {
        let room = MapRoom::new().await;
        let seconds = async |path: &str| room.again(path).await.1;
        assert_eq!(seconds(TREE).await, "30");
        room.updates(UpdateState::Migrated, vec![]).await;
        assert_eq!(seconds(TREE).await, "3");
        assert_eq!(seconds("/map/tree?words").await, "3");
        for still in ["/map/tree?still", "/map/tree?still&words", "/map/tree?grow"] {
            assert_eq!(seconds(still).await, "", "{still}");
        }
        // Done, and the old machines are not gone yet.
        room.updates(UpdateState::Done, vec![]).await;
        assert_eq!(seconds(TREE).await, "3");
    });
}

#[test]
fn a_result_that_has_just_come_in_is_marked_for_3_seconds() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.updates(UpdateState::Migrated, vec![stands("a", None, 1)])
            .await;
        let marked = async || {
            let found = branches(&room.tree().await);
            let signs = found[&1].signs.iter();
            signs.map(|sign| sign.is_new).collect::<Vec<_>>()
        };
        assert_eq!(marked().await, [false, false]);
        let passed = vec![stands("a", Some(R::Passed), 1)];
        room.updates(UpdateState::Migrated, passed).await;
        assert_eq!(marked().await, [false, true]);
        room.ours.stage.clock.pass(3);
        assert_eq!(marked().await, [false, false]);
    });
}

#[test]
fn the_page_says_what_is_tested_and_what_is_live() {
    play(async {
        let page = growing().await.tree().await;
        let words = says(&page, "#main-app").unwrap();
        assert!(words.contains("release-1 is live"), "{words}");
        assert!(
            words.contains("release-2 is being tested on a copy"),
            "{words}"
        );
    });
}
