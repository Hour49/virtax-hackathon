//! Into the factory and out of it, with nobody pressing a button the first time.

use crate::stage::{Going, OWNER, Stage, hash, test_worlds};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::sharing::FactoryNotNow;
use yours_core::sharing::{FactoryPart, Outcome};
use yours_core::version::{Sharing, UpdateRecord, UpdateState};
use yours_sharing::factory::NotNow;
use yours_sharing::shares::Problem;
use yours_testkit::build::{family, person, release, update, version};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

fn candidate() -> Stage {
    let stage = Stage::new();
    stage.compare(&["steps", "plan", "list"]).unwrap();
    stage
}

#[test]
fn a_candidate_goes_in_by_itself_and_waits_for_the_owner() {
    let stage = candidate();
    let program = stage.start();
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(program.factory.seen(), [version("steps")]);
    assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner);
    let report = stage.wish("steps").unwrap().factory.unwrap();
    assert_eq!(report.build, hash("steps"));
    let all = FactoryPart::ALL.map(|part| (part, Outcome::Passed));
    assert_eq!(report.found, all.into());
    // Nothing goes in a second time by itself.
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(program.factory.seen().len(), 1);
}

#[test]
fn a_version_that_did_not_pass_goes_in_again_only_when_the_owner_wants_it() {
    for finds in [Some(Outcome::Failed), Some(Outcome::Unsure), None] {
        let stage = candidate();
        let marker = FactoryPart::Marker;
        stage.factory.lock().unwrap().insert(marker, finds);
        let program = stage.start();
        run(program.shares.tidy()).unwrap();
        run(program.shares.tidy()).unwrap();
        assert_eq!(stage.sharing("steps"), Sharing::FactoryFailed, "{finds:?}");
        assert_eq!(program.factory.seen().len(), 1);
        let report = stage.wish("steps").unwrap().factory.unwrap();
        assert_eq!(report.found.get(&marker).copied(), finds);

        let steps = family("steps");
        let pupil = run(program.shares.inspect(&person("pupil-1"), &steps));
        assert_eq!(pupil, Err(Problem::NotAnOwner));
        let owner = person(OWNER);
        let again = run(program.shares.inspect(&owner, &steps));
        assert_eq!(again, Ok(Sharing::FactoryFailed));
        stage.factory.lock().unwrap().clear();
        let again = run(program.shares.inspect(&owner, &steps));
        assert_eq!(again, Ok(Sharing::WaitingForOwner));
        let waits = NotNow::WrongState(Sharing::WaitingForOwner);
        let again = run(program.shares.inspect(&owner, &steps));
        assert_eq!(again, Err(waits.into()));
        let strange = run(program.shares.inspect(&owner, &family("plan")));
        assert_eq!(strange, Err(Problem::NoSuchWish));
        assert_eq!(program.factory.seen().len(), 3);
    }
}

/// It says nothing about the version, so nothing is found and nothing is over.
#[test]
fn our_own_trouble_in_the_factory_waits_for_the_next_time() {
    let stage = candidate();
    let program = stage.start();
    let why = "no room".to_owned();
    program.factory.faults.next((), FactoryNotNow { why });
    let later = run(program.shares.tidy());
    assert!(matches!(later, Err(Problem::Later { .. })), "{later:?}");
    assert_eq!(stage.sharing("steps"), Sharing::InFactory);
    assert_eq!(stage.wish("steps").unwrap().factory, None);
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner);
}

/// The report of another build would let this one through.
#[test]
fn a_report_about_another_build_passes_nothing() {
    let stage = candidate();
    let program = stage.start();
    program.factory.mixes_up.next((), hash("another build"));
    let _ = run(program.shares.tidy());
    stage
        .factory
        .lock()
        .unwrap()
        .insert(FactoryPart::Attacks, None);
    assert_ne!(stage.sharing("steps"), Sharing::WaitingForOwner);
    let stored = stage.wish("steps").unwrap().factory;
    assert!(stored.is_none_or(|report| report.build == hash("steps")));
    stage.repair();
    assert_ne!(stage.sharing("steps"), Sharing::WaitingForOwner);
}

#[test]
fn nothing_goes_in_during_an_update() {
    let stage = candidate();
    let mut open = UpdateRecord {
        id: update("to-2"),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Migrated,
        switch: None,
        versions: [].into(),
        used_before: [].into(),
        why_stopped: None,
        cleared_up: false,
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
    };
    run(stage.ledger.save_update(&open)).unwrap();
    let program = stage.start();
    assert_eq!(run(program.shares.tidy()), Ok(()));
    let by_hand = run(program.shares.inspect(&person(OWNER), &family("steps")));
    assert_eq!(by_hand, Err(Problem::Updating));
    assert_eq!(program.factory.seen(), []);
    assert_eq!(stage.sharing("steps"), Sharing::Candidate);
    open.cleared_up = true;
    run(stage.ledger.save_update(&open)).unwrap();
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner);
}

/// The factory and a comparison both take the room of whole machines.
#[test]
fn the_factory_and_a_comparison_wait_for_each_other() {
    let stage = candidate();
    let program = stage.program(Places::hanging_at("inspect", Hangs::Before), None);
    let mut going = Going::new(program.shares.tidy());
    assert!(going.go_on().is_none() && program.places.is_hanging());
    let owner = person(OWNER);
    let named = [version("plan"), version("list")];
    let busy = run(program.shares.compare(&owner, &named));
    assert_eq!(busy, Err(Problem::Busy));
    let busy = run(program.shares.inspect(&owner, &family("steps")));
    assert_eq!(busy, Err(Problem::Busy));
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(going.go_on(), None);
    drop(going);
    stage.repair();
    assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner);
}

#[test]
fn an_end_at_any_place_ends_in_front_of_the_owner() {
    for place in 1.. {
        let stage = candidate();
        let program = stage.program(Places::ending_at(place), None);
        let _ = Going::new(program.shares.tidy()).go_on();
        if program.places.passed() < place {
            break;
        }
        assert_eq!(test_worlds(&stage.ledger), []);
        stage.repair();
        assert_eq!(stage.sharing("steps"), Sharing::WaitingForOwner, "{place}");
        let report = stage.wish("steps").unwrap().factory.unwrap();
        assert_eq!(report.build, hash("steps"));
        assert_eq!(run(stage.ledger.open_operations()), Ok(vec![]));
    }
}
