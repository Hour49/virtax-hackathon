//! Rules of the run that its first tests (`tests/run`) leave open. They use the same school.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod doors;
mod failures;
#[path = "../run/held.rs"]
mod held;
#[path = "../run/held_fleet.rs"]
mod held_fleet;
mod itself;
mod nobody_there;
#[path = "../run/outside.rs"]
mod outside;
mod page_text;
mod proves;
mod results;
mod returns;
mod silent;
mod since;
#[path = "../run/stage.rs"]
mod stage;
#[path = "../run/turnstile.rs"]
mod turnstile;
mod versions;

use stage::{BROKEN, GOOD, LOOKS_NEW, NEW, Now, Stage, Wish, a_wish, answer};
use yours_core::formats::release::Release;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::UpdateState;
use yours_testkit::build::{person, release};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;
use yours_updates::plan::{MOST_ROUNDS, Refused};
use yours_updates::run::{NotBegun, NotDone};

/// Such a check can't be used, and waiting does not change that. So it has the same limit as everything
/// that says nothing.
#[test]
fn a_check_about_somebody_who_is_not_there_does_not_hold_up_the_update() {
    let wishes = [
        a_wish("steps", &["pupil-1"], &[GOOD], Some(Safe)),
        a_wish("good", &["pupil-2"], &[GOOD], None),
    ];
    let stage = Stage::new(&wishes);
    stage.change_version("steps", |record| {
        let build = record.build.as_mut().unwrap();
        let mut check = serde_json::to_value(&build.check).unwrap();
        check["scenes"][0]["as"] = "nobody-we-know".into();
        build.check = serde_json::from_value(check).unwrap();
    });
    let program = stage.program();
    stage.begins(&program);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.rounds("steps"), MOST_ROUNDS);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.uses("pupil-2"), "good, new");
}

/// Then nothing would show that the new app works.
#[test]
fn a_release_without_an_owners_check_is_refused() {
    let stage = Stage::new(&[]);
    let empty = NewRelease {
        id: release("release-3"),
        owner_checks: vec![],
        ..run(stage.releases.release(&release(NEW))).unwrap()
    };
    stage.releases.add(empty);
    let program = stage.program();
    let refused = run(program.updates.begin(&release("release-3")));
    let is_damaged = matches!(
        refused,
        Err(NotBegun::Release(ReleaseError::Damaged { .. }))
    );
    assert!(is_damaged, "{refused:?}");
    assert_eq!(run(stage.ledger.updates()), Ok(vec![]));
}

/// The comparison needs the names that the new release gives to old operations.
#[test]
fn the_comparison_gets_the_release_that_is_tested() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let example = "../../contracts/release/examples/valid-renamed-fields.json";
    let example = std::fs::read(example).unwrap();
    let example: Release = serde_json::from_slice(&example).unwrap();
    let new = NewRelease {
        renames: Vec::from(example.operation_renames.clone())
            .into_iter()
            .map(Into::into)
            .collect(),
        ..run(stage.releases.release(&release(NEW))).unwrap()
    };
    assert!(!new.renames.is_empty());
    stage.releases.add(new.clone());
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.four_way.releases(), [new]);
}

/// The plan alone would let the update go on as soon as each version has a result, also when a try is left.
#[test]
fn the_owner_cannot_cut_the_tests_short() {
    let asks = a_wish("asks", &["pupil-1"], &[LOOKS_NEW], Some(Safe));
    let fails = a_wish("fails", &["pupil-2"], &[BROKEN, GOOD], Some(Safe));
    let stage = Stage::new(&[asks, fails]);
    let program = stage.program();
    stage.begins(&program);
    let mut refused = 0;
    while stage.builds.orders().len() < 3 || stage.rounds("fails") == 0 {
        if stage.record().state == UpdateState::Migrated {
            let early = run(program.updates.go_without_the_owner());
            let is_early = matches!(early, Err(NotDone::Refused(Refused::StillTesting(_))));
            assert!(is_early, "{early:?}");
            refused += 1;
        }
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert!(refused > 3, "{refused}");
    let questions = program.questions();
    assert_eq!(questions.len(), 1);
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    // Everybody's place is fixed now.
    let late = run(program.updates.owner_says(&answer(&questions[0], true)));
    let state = UpdateState::VersionsTested;
    assert_eq!(late, Err(Refused::WrongState(state).into()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "asks, old");
    assert_eq!(stage.uses("pupil-2"), "fails, new");
}

/// The old version was tested while the owner was asked, so after a "no" the plan knows everything that it
/// needs to go on. The next try could still help.
#[test]
fn after_a_no_the_next_try_comes_before_the_end() {
    let asks = a_wish("asks", &["pupil-1"], &[LOOKS_NEW, GOOD], Some(Safe));
    let stage = Stage::new(&[asks]);
    let program = stage.program();
    stage.begins(&program);
    let question = program.questions().remove(0);
    let no = answer(&question, false);
    assert_eq!(run(program.updates.owner_says(&no)), Ok(()));
    let early = run(program.updates.go_without_the_owner());
    let is_early = matches!(early, Err(NotDone::Refused(Refused::StillTesting(_))));
    assert!(is_early, "{early:?}");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "asks, new");
}

/// Somebody takes up another version after the tests, before the switch. The router compares with the
/// last right that they had, so an older look would tell them nothing, or the wrong person.
#[test]
fn who_uses_what_is_looked_up_just_before_the_switch() {
    let steps = a_wish("steps", &["pupil-1"], &[BROKEN; 3], Some(Unsafe));
    let stage = Stage::new(&[steps]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.change(
        "pupil-1",
        AccessChange::MoveTo(yours_core::serves::AppVersion::Main),
    );
    stage.moves("pupil-2", "steps");
    let who = person("pupil-2");
    let access = run(stage.live.access(&World::Live, &who)).unwrap().unwrap();
    assert_eq!(program.goes_on(), Now::NoUpdate);
    let used = stage.record().used_before;
    assert_eq!(used.keys().collect::<Vec<_>>(), [&who]);
    assert_eq!(used[&who].last_epoch, access.last_epoch());
}

/// A child is never left behind in the ledger without what it is built on: the next update could not even
/// begin to sort its versions.
#[test]
fn an_end_while_old_versions_go_leaves_no_child_without_its_parent() {
    let child = Wish {
        // Its name comes before that of its parent, so the order of the names is the wrong one.
        parent: "top",
        ..a_wish("child", &["pupil-2"], &[GOOD], None)
    };
    let grandchild = Wish {
        parent: "child",
        ..a_wish("zoe", &["pupil-3"], &[GOOD], None)
    };
    for retired in 0..12 {
        let top = a_wish("top", &["pupil-1"], &[GOOD], None);
        let stage = Stage::new(&[top, child, grandchild]);
        let program = stage.program();
        stage.begins(&program);
        while stage.record().state != UpdateState::Done {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        let faults = &stage.fleet.faults;
        // Each one that fails ends the clearing up. The first ones are for the test worlds.
        for _ in 0..retired {
            faults.next(FleetCall::Retire, FleetFault::LostButDone);
        }
        while stage.fleet.faults.left() > 0 {
            run(program.updates.go_on());
            for (id, parent) in [("child", "top"), ("zoe", "child")] {
                let has_build = |id: &str| stage.version(id).build.is_some();
                assert!(!has_build(id) || has_build(parent), "{id} without {parent}");
            }
        }
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-3"), "zoe, new");
    }
}
