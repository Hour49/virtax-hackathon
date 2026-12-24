//! Who is awake and who sleeps, and the numbers.

use crate::browser::MANAGE;
use crate::room::{
    MapRoom, OWNER, Says, counts, fork, main_machine, marks, number, row, says, server, shared,
    test_world, wish_says,
};
use crate::stage::play;
use std::collections::BTreeSet;
use std::time::Duration;
use yours_core::machine::{MachineState, Purpose};
use yours_core::serves::World;
use yours_testkit::build::{built, point};
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const STATES: [(MachineState, Option<&str>); 8] = [
    (MachineState::Starting, Some("moving")),
    (MachineState::Running, Some("awake")),
    (MachineState::Draining, Some("moving")),
    (MachineState::Sleeping, Some("asleep")),
    (MachineState::Waking, Some("moving")),
    (MachineState::Retiring, Some("moving")),
    (MachineState::Gone, None),
    (MachineState::Unknown, Some("no-answer")),
];

#[test]
fn each_state_of_a_machine_is_shown_and_counted() {
    play(async {
        let mut texts = BTreeSet::new();
        for (state, shown) in STATES {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.adds_machine(&fork("m-1", "a", state)).await;
            let page = room.page().await;
            let expected: Vec<&str> = shown.into_iter().collect();
            assert_eq!(marks(&page, "now")[&1].machines, expected, "{state:?}");
            let names = ["awake", "asleep", "moving", "no-answer"];
            let count = names.map(|name| u32::from(shown == Some(name)));
            assert_eq!(counts(&page), count, "{state:?}");
            assert!(texts.insert(wish_says(&page, 1)), "{state:?} has no words");
        }
    });
}

/// Every machine once, wherever it belongs: databases, tests, workshops, and one of a version that the
/// ledger does not have (yet).
#[test]
fn the_numbers_are_all_machines_of_the_ledger() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let workshop = Purpose::Workspace {
            from: point("point-of-a"),
        };
        let rows = [
            main_machine("m-1", "release-1", MachineState::Running),
            row("m-2", World::Live, Purpose::Database, MachineState::Running),
            fork("m-3", "a", MachineState::Sleeping),
            shared("m-4", "a", MachineState::Running),
            fork("m-5", "not-in-the-ledger", MachineState::Waking),
            row("m-6", World::Live, workshop, MachineState::Running),
            row(
                "m-7",
                test_world(),
                Purpose::Database,
                MachineState::Starting,
            ),
            row(
                "m-8",
                test_world(),
                Purpose::Database,
                MachineState::Unknown,
            ),
            fork("m-9", "a", MachineState::Gone),
        ];
        for one in &rows {
            room.adds_machine(one).await;
        }
        let page = room.page().await;
        assert_eq!(counts(&page), [4, 1, 2, 1]);
        assert_eq!(number(&page, "tests").unwrap(), "3");
        assert_eq!(marks(&page, "now")[&1].machines, ["asleep", "awake"]);
        assert!(says(&page, "#others").is_some(), "m-5 has no words");
    });
}

#[test]
fn the_words_say_how_the_main_app_and_its_database_are() {
    play(async {
        let mut texts = BTreeSet::new();
        for main in [MachineState::Running, MachineState::Unknown] {
            for database in [MachineState::Running, MachineState::Unknown] {
                let room = MapRoom::new().await;
                room.adds_machine(&main_machine("m-1", "release-1", main))
                    .await;
                let database = row("m-2", World::Live, Purpose::Database, database);
                room.adds_machine(&database).await;
                texts.insert(says(&room.page().await, "#main-app").unwrap());
            }
        }
        assert_eq!(texts.len(), 4, "{texts:?}");
    });
}

/// While a machine is awake, the ledger's time is that of an old lease (`Coordinator::last_used`).
#[test]
fn only_a_sleeping_machine_says_when_it_was_last_used() {
    play(async {
        for (state, is_said) in [
            (MachineState::Sleeping, true),
            (MachineState::Running, false),
        ] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.adds_machine(&fork("m-1", "a", state)).await;
            room.ours.stage.clock.pass(14 * 60);
            let text = wish_says(&room.page().await, 1);
            assert_eq!(text.contains("14 minutes"), is_said, "{state:?}: {text}");
        }
    });
}

#[test]
fn memory_is_what_the_server_says() {
    play(async {
        let room = MapRoom::new().await;
        let page = room.page().await;
        let memory = number(&page, "memory").unwrap();
        assert!(
            memory.contains("3.0") && memory.contains("8.0 GiB"),
            "{memory}"
        );
    });
}

/// A 0 would say that nothing runs there.
#[test]
fn memory_without_an_answer_is_unknown_and_the_rest_is_there() {
    play(async {
        for says in [Says::Fails, Says::Hangs] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            *room.script.room.lock().unwrap() = says;
            let page = room.page().await;
            let memory = number(&page, "memory").unwrap();
            assert!(memory.contains("unknown"), "{memory}");
            assert!(!memory.contains(|c: char| c.is_ascii_digit()), "{memory}");
            assert_eq!(marks(&page, "now").len(), 1);
            assert!(!page.text().contains("the reason is"), "it is for the log");
        }
        // The number comes back by itself.
        let room = MapRoom::new().await;
        *room.script.room.lock().unwrap() = Says::Hangs;
        room.page().await;
        *room.script.room.lock().unwrap() = Says::This(server());
        assert!(
            number(&room.page().await, "memory")
                .unwrap()
                .contains("3.0")
        );
    });
}

/// Tokio's clock stands still here and jumps to the next wait, so this is exact and takes no time. Both are
/// asked side by side: a wall that needs 4 seconds would never show anything new.
#[test]
fn it_waits_2_seconds_at_most_for_all_answers_together() {
    play(async {
        let room = MapRoom::new().await;
        *room.script.room.lock().unwrap() = Says::Hangs;
        *room.script.live.lock().unwrap() = Says::Hangs;
        let mut owner = room.person(OWNER).await;
        let begin = tokio::time::Instant::now();
        assert_eq!(owner.open(MANAGE, "/map").await.status, 200);
        let waited = begin.elapsed();
        assert!(waited <= Duration::from_millis(2010), "{waited:?}");
    });
}

#[test]
fn it_says_when_it_looked() {
    play(async {
        let room = MapRoom::new().await;
        assert_eq!(
            room.page().await.all("time", "datetime"),
            ["2026-12-23T12:00:00Z"]
        );
        room.ours.stage.clock.pass(65);
        assert_eq!(
            room.page().await.all("time", "datetime"),
            ["2026-12-23T12:01:05Z"]
        );
    });
}

/// Nobody presses a button on a wall, so it has to look again after a failure too.
#[test]
fn without_the_ledger_there_are_no_numbers_and_it_looks_again() {
    play(async {
        let room = MapRoom::new().await;
        let mut owner = room.person(OWNER).await;
        owner.open(MANAGE, "/map").await;
        let faults = &room.ledger.faults;
        for _ in 0..2 {
            faults.next(LedgerCall::Read, LedgerFault::Fails);
        }
        let page = owner.open(MANAGE, "/map").await;
        assert_eq!(page.status, 502);
        assert!(page.all("[data-number]", "data-number").is_empty());
        assert!(page.all("svg", "data-map").is_empty());
        while faults.left() > 0 {
            owner.open(MANAGE, "/map").await;
        }
        faults.next(LedgerCall::Read, LedgerFault::Damaged);
        let answer = control::shell::site::Site::answer(&*room.pages, owner.get(MANAGE, "/map"));
        let answer = answer.await;
        assert_eq!(answer.status(), 502);
        assert_eq!(crate::browser::header(&answer, "refresh"), "3");
        assert_eq!(room.page().await.status, 200);
    });
}
