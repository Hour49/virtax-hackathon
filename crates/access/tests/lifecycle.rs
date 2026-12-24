#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod support;

use serde_json::json;
use support::*;
use yours_access::{Access, Error, Operation, Output, PageEnd};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{Read, Write};
use yours_core::ids::{RequestId, TestWorldId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, Saved, Switch};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_testkit::build::*;
use yours_testkit::run;
use yours_testkit::school::School;

#[test]
fn trial_and_current_both_work_before_yes() {
    let trial = Rig::trial();
    let current = Rig::current();
    let current_access = Access::new(
        key(),
        trial.clock.clone(),
        current.ledger.clone(),
        trial.live.clone(),
        current.pages.clone(),
    );
    assert_eq!(
        (trial.result(), current.call(&current_access)),
        (Rig::missing_record(), Rig::missing_record())
    );
}

#[test]
fn trial_pass_is_refused_after_no() {
    let rig = Rig::trial();
    let access = rig.service();
    let before = rig.call(&access);
    run(rig.live.change_access(
        &World::Live,
        &rig.pass.person,
        &AccessChange::EndTrial { epoch: epoch(3) },
        rig.clock.now(),
    ))
    .unwrap();
    let after = rig.call(&access);
    assert_eq!(
        (before, after),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::NotCurrent))
        )
    );
}

#[test]
fn trial_ends_at_its_own_exact_second_before_pass_expiry() {
    let rig = Rig::trial();
    let access = rig.service();
    rig.clock.pass(19);
    let before = rig.call(&access);
    rig.clock.pass(1);
    let at_end = rig.call(&access);
    rig.clock.pass(1);
    let after = rig.call(&access);
    assert_eq!(
        (before, at_end, after),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::NotCurrent)),
            Err(Error::Refused(Refusal::NotCurrent))
        )
    );
}

#[test]
fn another_trial_of_same_version_cannot_reuse_old_pass() {
    let rig = Rig::trial();
    let access = rig.service();
    let before = rig.call(&access);
    run(rig.live.change_access(
        &World::Live,
        &rig.pass.person,
        &AccessChange::EndTrial { epoch: epoch(3) },
        rig.clock.now(),
    ))
    .unwrap();
    run(rig.live.change_access(
        &World::Live,
        &rig.pass.person,
        &AccessChange::StartTrial {
            version: version("version-trial"),
            until: rig.clock.now().plus(20),
        },
        rig.clock.now(),
    ))
    .unwrap();
    let after = rig.call(&access);
    assert_eq!(
        (before, after),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::NotCurrent))
        )
    );
}

#[test]
fn accepted_trial_needs_a_new_epoch_and_pass() {
    let rig = Rig::trial();
    let access = rig.service();
    let before = rig.call(&access);
    run(rig.live.change_access(
        &World::Live,
        &rig.pass.person,
        &AccessChange::Accept {
            epoch: epoch(3),
            copy_records: None,
        },
        rig.clock.now(),
    ))
    .unwrap();
    let after = rig.call(&access);
    assert_eq!(
        (before, after),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::NotCurrent))
        )
    );
}

#[test]
fn trial_saves_its_own_extra_only() {
    let mut trial = Rig::trial();
    trial.op = Operation::Save {
        step: step(1),
        form: form(),
        write: put("version-trial", "tick", json!(true)),
    };
    let own = trial.result();
    trial.op = message("teacher-1");
    let real_data = trial.result();
    assert_eq!(
        (own, real_data),
        (
            Ok(Output::Saved(Saved::Now(json!({"value": true})))),
            Err(Error::Refused(Refusal::TrialMayNotSave))
        )
    );
}

#[test]
fn trial_can_read_but_cannot_write_inherited_extra() {
    let mut rig = Rig::trial();
    let mut trial = built("version-trial");
    trial.parent = wish("version-steps");
    run(rig.ledger.save_version(&trial)).unwrap();
    rig.op = Operation::Read(Read::Extra(extra("version-steps", "tick")));
    let read = rig.result();
    rig.op = Operation::Save {
        step: step(1),
        form: form(),
        write: put("version-steps", "tick", json!(true)),
    };
    let put = rig.result();
    rig.op = Operation::Save {
        step: step(2),
        form: form(),
        write: Write::DeleteExtra(extra("version-steps", "tick")),
    };
    let delete = rig.result();
    assert_eq!(
        (read, put, delete),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::TrialMayNotSave)),
            Err(Error::Refused(Refusal::TrialMayNotSave))
        )
    );
}

macro_rules! closes {
    ($name:ident, $end:ident) => {
        #[test]
        fn $name() {
            let rig = Rig::current();
            let access = rig.service();
            let before = rig.call(&access);
            let end = access.end(&rig.pass.request, PageEnd::$end);
            let after = rig.call(&access);
            assert_eq!(end, Ok(()));
            assert_eq!(
                (before, after),
                (
                    Rig::missing_record(),
                    Err(Error::Refused(Refusal::PageEnded))
                )
            );
        }
    };
}
closes!(finished_page_revokes_pass, Finished);
closes!(failed_page_revokes_pass, Failed);
closes!(cancelled_page_revokes_pass, Cancelled);

#[test]
fn ending_one_page_does_not_end_another_with_same_action() {
    let mut rig = Rig::current();
    let mut second = rig.pages[0].clone();
    second.pass.request = RequestId::new("request-second").unwrap();
    let second_wire = signed(&claims(&second.pass));
    rig.pages.push(second);
    let access = rig.service();
    let end = access.end(&rig.pass.request, PageEnd::Finished);
    let first = rig.call(&access);
    rig.wire = Some(second_wire);
    let other = rig.call(&access);
    assert_eq!(end, Ok(()));
    assert_eq!(
        (first, other),
        (
            Err(Error::Refused(Refusal::PageEnded)),
            Rig::missing_record()
        )
    );
}

#[test]
fn unknown_page_request_is_not_active() {
    let mut rig = Rig::current();
    rig.pass.request = RequestId::new("not-opened").unwrap();
    rig.wire = Some(signed(&claims(&rig.pass)));
    let denied = rig.result();
    let good = Rig::current().result();
    assert_eq!(
        (denied, good),
        (
            Err(Error::Refused(Refusal::PageEnded)),
            Rig::missing_record()
        )
    );
}

#[test]
fn another_active_page_cannot_supply_a_different_actions_pass() {
    let mut rig = Rig::current();
    let mut second = rig.pages[0].clone();
    second.pass.request = RequestId::new("request-second").unwrap();
    second.pass.action = action("another action");
    rig.pages.push(second.clone());
    rig.pass.request = second.pass.request.clone();
    rig.wire = Some(signed(&claims(&rig.pass)));
    let denied = rig.result();
    rig.wire = Some(signed(&claims(&second.pass)));
    let allowed = rig.result();
    assert_eq!((denied, allowed), (Err(invalid()), Rig::missing_record()));
}

#[test]
fn every_claim_must_match_the_active_router_record() {
    let changes = [
        ("person", json!("pupil-2")),
        ("app_version", json!("other-version")),
        ("epoch", json!(3)),
        ("machine", json!("machine-2")),
        ("release", json!("release-2")),
        ("action", json!("b".repeat(64))),
        ("issued_at", json!(1_798_027_199_u64)),
        ("expires", json!(1_798_027_259_u64)),
    ];
    let results: Vec<_> = changes
        .into_iter()
        .map(|(field, value)| {
            let mut rig = Rig::current();
            let mut pass = claims(&rig.pass);
            pass[field] = value;
            rig.wire = Some(signed(&pass));
            rig.result()
        })
        .collect();
    assert_eq!(results, vec![Err(invalid()); 8]);
    expect_allowed(&Rig::current());
}

#[test]
fn newly_forwarded_page_is_registered_and_signed() {
    let mut rig = Rig::current();
    let page = rig.pages[0].clone();
    rig.pages.clear();
    let access = rig.service();
    let issued = access.open(page);
    assert!(issued.is_ok(), "open must exist: {issued:?}");
    rig.wire = Some(issued.unwrap());
    assert_eq!(rig.call(&access), Rig::missing_record());
}

#[test]
fn duplicate_page_id_cannot_replace_active_claims() {
    let rig = Rig::current();
    let access = rig.service();
    let mut replacement = rig.pages[0].clone();
    replacement.pass.person = person("pupil-2");
    assert_eq!(access.open(replacement).err(), Some(invalid()));
    assert_eq!(rig.call(&access), Rig::missing_record());
}

#[test]
fn restart_with_empty_active_table_refuses_even_a_correctly_signed_old_pass() {
    let mut rig = Rig::current();
    let before = rig.result();
    rig.pages.clear();
    let after = rig.result();
    assert_eq!(
        (before, after),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::PageEnded))
        )
    );
}

fn test_world() -> World {
    World::Test(TestWorldId::new("copy-of-update").unwrap())
}

fn add_world(rig: &Rig) {
    rig.live
        .add_world(test_world(), School::invented(), release("release-1"));
    run(rig.live.change_access(
        &test_world(),
        &rig.pass.person,
        &AccessChange::MoveTo(rig.pass.app_version.clone()),
        rig.clock.now(),
    ))
    .unwrap();
}

#[test]
fn active_live_page_cannot_be_used_in_another_world() {
    let mut rig = Rig::current();
    add_world(&rig);
    rig.machine.world = test_world();
    run(rig.ledger.save_machine(&rig.machine)).unwrap();
    let denied = rig.result();
    rig.pages[0].world = test_world();
    let allowed = rig.result();
    assert_eq!((denied, allowed), (Err(invalid()), Rig::missing_record()));
}

#[test]
fn test_world_reads_and_saves_only_its_own_database() {
    let mut rig = Rig::current();
    add_world(&rig);
    let live_arrival = Visitor::new("pupil-1")
        .on("version-steps", "version-steps", epoch(2))
        .arrive();
    run(rig.live.save(
        &live_arrival,
        step(1),
        &put("version-steps", "tick", json!("live-only")),
        rig.clock.now(),
    ))
    .unwrap();
    rig.machine.world = test_world();
    rig.sync();
    let access = rig.service();
    let read = rig.call(&access);
    rig.op = Operation::Save {
        step: step(1),
        form: form(),
        write: put("version-steps", "tick", json!("test-only")),
    };
    let save = rig.call(&access);
    assert_eq!(read, Rig::missing_record());
    assert_eq!(
        save,
        Ok(Output::Saved(Saved::Now(json!({"value": "test-only"}))))
    );
    let record = extra("version-steps", "tick");
    assert_eq!(
        run(rig.live.record(&World::Live, &rig.pass.person, &record)),
        Ok(Some(json!("live-only")))
    );
    assert_eq!(
        run(rig.live.record(&test_world(), &rig.pass.person, &record)),
        Ok(Some(json!("test-only")))
    );
}

#[test]
fn repeated_save_is_refused_after_epoch_changes() {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    let access = rig.service();
    let first = rig.call(&access);
    let repeat = rig.call(&access);
    run(rig.live.change_access(
        &World::Live,
        &rig.pass.person,
        &AccessChange::MoveTo(rig.pass.app_version.clone()),
        rig.clock.now(),
    ))
    .unwrap();
    let stale = rig.call(&access);
    assert_eq!(stale, Err(Error::Refused(Refusal::NotCurrent)));
    assert_repeat(first, repeat);
}

fn assert_repeat(first: Result<Output, Error>, repeat: Result<Output, Error>) {
    let Ok(Output::Saved(Saved::Now(value))) = first else {
        panic!("expected first save, got {first:?}")
    };
    assert_eq!(repeat, Ok(Output::Saved(Saved::Before(value))));
}

#[test]
fn repeated_save_is_refused_after_page_ends() {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    let access = rig.service();
    let first = rig.call(&access);
    let repeat = rig.call(&access);
    let end = access.end(&rig.pass.request, PageEnd::Finished);
    let stale = rig.call(&access);
    assert_eq!(end, Ok(()));
    assert_eq!(stale, Err(Error::Refused(Refusal::PageEnded)));
    assert_repeat(first, repeat);
}

#[test]
fn repeated_save_rechecks_app_rights() {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    let access = rig.service();
    let first = rig.call(&access);
    let repeat = rig.call(&access);
    rig.live
        .change_school(&World::Live, |school| {
            for class in &mut school.classes {
                class.teachers.clear();
            }
        })
        .unwrap();
    let revoked = rig.call(&access);
    assert_eq!(revoked, Err(Error::Refused(Refusal::AppRule)));
    assert_repeat(first, repeat);
}

#[test]
fn repeated_save_rechecks_release_after_switch() {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    let access = rig.service();
    let first = rig.call(&access);
    let repeat = rig.call(&access);
    let people = run(rig.live.everyone(&World::Live))
        .unwrap()
        .into_iter()
        .map(|(person, row)| (person, row.version().clone()))
        .collect();
    run(rig.live.close_gate(&World::Live)).unwrap();
    run(rig.live.switch(
        &World::Live,
        &Switch {
            operation: operation("release-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people,
        },
    ))
    .unwrap();
    run(rig.live.open_gate(&World::Live)).unwrap();
    let stale = rig.call(&access);
    assert_eq!(stale, Err(Error::Refused(Refusal::OldRelease)));
    assert_repeat(first, repeat);
}

#[test]
fn saving_closed_gate_is_not_success() {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    run(rig.live.close_gate(&World::Live)).unwrap();
    assert_eq!(rig.result(), Err(Error::GateClosed));
}
