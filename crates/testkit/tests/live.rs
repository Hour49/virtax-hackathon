//! The fake live database: the suite for its ports, and the failures it can play.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use yours_core::access::PersonAccess;
use yours_core::formats::release::Migration;
use yours_core::ids::{Hash, TestWorldId};
use yours_core::ports::live::{
    AccessChange, DataError, Gate, LiveStore, ReleaseState, Saved, StoreError, Switch, SwitchError,
};
use yours_core::serves::World;
use yours_testkit::build::{
    Visitor, operation, person, put, release, school_time, step, version, wish,
};
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::school::School;
use yours_testkit::{run, suite};

fn fake() -> FakeLive {
    FakeLive::new(School::invented(), release("release-1"))
}

fn setup() -> suite::live::Setup {
    let test_world = World::Test(TestWorldId::new("test-1").unwrap());
    let fake = fake();
    fake.add_world(test_world.clone(), School::invented(), release("release-1"));
    let fake = Arc::new(fake);
    suite::live::Setup {
        store: fake.clone(),
        state: fake,
        test_world,
    }
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::live::run(async || setup()));
    run(suite::contracts::run(async || setup()));
}

// Tests of their own, so that they run side by side: they make thousands of saves.
#[test]
fn the_fake_keeps_the_limits_on_lists_and_senders() {
    run(suite::lists::run_before_the_change(async || setup()));
}

#[test]
fn the_fake_keeps_the_same_limits_after_the_change() {
    run(suite::lists::run_after_the_change(async || setup()));
}

async fn plan(fake: &FakeLive) -> Switch {
    let everyone = fake.everyone(&World::Live).await.unwrap().into_iter();
    Switch {
        operation: operation("the-switch"),
        from: release("release-1"),
        to: release("release-2"),
        people: everyone.map(|(id, _)| (id, wish("new"))).collect(),
    }
}

fn is_unknown<T>(answer: &Result<T, SwitchError>) -> bool {
    matches!(answer, Err(SwitchError::Store(StoreError::Unknown { .. })))
}

/// The three ways to lose the answer of a switch. Asking `live` tells them apart.
#[test]
fn a_lost_switch_is_found_out_by_asking() {
    let cases = [
        (LiveFault::Lost, "release-1"),
        (LiveFault::LostButDone, "release-2"),
        (LiveFault::Late, "release-2"),
    ];
    for (fault, expected) in cases {
        run(async {
            let (fake, live) = (fake(), World::Live);
            fake.close_gate(&live).await.unwrap();
            let plan = plan(&fake).await;
            fake.faults.next(LiveCall::Switch, fault);
            assert!(is_unknown(&fake.switch(&live, &plan).await));

            // Reading without the lock too early shows the old rows.
            let ana = person("pupil-1");
            let access = fake.access(&live, &ana).await.unwrap().unwrap();
            let moved = access != PersonAccess::new_person();
            assert_eq!(moved, fault == LiveFault::LostButDone, "{fault:?}");

            // `live` may also have no answer yet.
            fake.faults.next(LiveCall::Live, LiveFault::Fails);
            fake.live(&live).await.unwrap_err();

            let now = fake.live(&live).await.unwrap();
            assert_eq!(now.release, release(expected), "{fault:?}");
            assert_eq!(fake.faults.left(), 0);
        });
    }
}

#[test]
fn a_lost_save_can_be_sent_again() {
    let write = put("family-steps", "a", serde_json::json!(1));
    for (fault, happened) in [
        (LiveFault::Fails, false),
        (LiveFault::Lost, false),
        (LiveFault::LostButDone, true),
        (LiveFault::Late, true),
    ] {
        run(async {
            let (fake, live, now) = (fake(), World::Live, school_time());
            let change = AccessChange::MoveTo(wish("steps"));
            let ana = person("pupil-1");
            let access = fake.change_access(&live, &ana, &change, now).await.unwrap();
            let from = Visitor::new("pupil-1").on("steps", "family-steps", access.epoch());
            let from = from.arrive();
            fake.faults.next(LiveCall::Save, fault);
            let lost = fake.save(&from, step(1), &write, now).await;
            assert!(matches!(lost, Err(DataError::Store(_))), "{fault:?}");
            let again = fake.save(&from, step(1), &write, now).await.unwrap();
            assert_eq!(matches!(again, Saved::Before(_)), happened, "{fault:?}");
        });
    }
}

#[test]
fn a_point_keeps_the_rows_and_the_gate() {
    run(async {
        let (fake, live) = (fake(), World::Live);
        let copy = World::Test(TestWorldId::new("copy").unwrap());
        fake.close_gate(&live).await.unwrap();
        let point = fake.point(&live).unwrap();
        fake.open_gate(&live).await.unwrap();
        fake.start_from(&point, copy.clone());
        assert_eq!(fake.gate(&copy).await, Ok(Gate::Closed));

        // The way back of an update.
        fake.close_gate(&live).await.unwrap();
        let plan = plan(&fake).await;
        fake.switch(&live, &plan).await.unwrap();
        fake.start_from(&point, live.clone());
        assert_eq!(
            fake.live(&live).await.unwrap().release,
            release("release-1")
        );
    });
}

#[test]
fn a_failed_migration_can_leave_a_part_behind() {
    let migration = |id: &str| -> Migration {
        serde_json::from_value(serde_json::json!({
            "id": id, "path": "migrations/001.sql", "sha256": Hash::of(b""),
        }))
        .unwrap()
    };
    run(async {
        let (fake, live) = (fake(), World::Live);
        let two = [migration("one"), migration("two")];
        fake.faults.next(LiveCall::Migrate, LiveFault::Fails);
        fake.migrate(&live, &two).await.unwrap_err();
        assert_eq!(fake.migrations(&live).unwrap().len(), 1);
        fake.migrate(&live, &two[1..]).await.unwrap();
        assert_eq!(fake.migrations(&live).unwrap().len(), 2);
    });
}

#[test]
fn a_world_without_a_database_is_an_error_and_not_an_empty_list() {
    run(async {
        let nowhere = World::Test(TestWorldId::new("nowhere").unwrap());
        fake().everyone(&nowhere).await.unwrap_err();
        fake().live(&nowhere).await.unwrap_err();
        let until = school_time();
        let version = version("steps");
        let change = AccessChange::StartTrial {
            version,
            until,
            copies: None,
        };
        let ana = person("pupil-1");
        let changed = fake().change_access(&nowhere, &ana, &change, until).await;
        changed.unwrap_err();
    });
}
