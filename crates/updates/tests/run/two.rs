//! Two updates never run at once.

use crate::stage::{GOOD, NEW, Now, OLD, Stage, Wish, a_wish};
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_core::version::UpdateState;
use yours_testkit::build::release;
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::run::{NotBegun, NotDone};

const SCHOOL: [Wish; 1] = [a_wish("steps", &["pupil-1"], &[GOOD], None)];

/// Like the new one, but it follows `previous`.
fn add(stage: &Stage, id: &str, previous: Option<&str>) {
    stage.releases.add(NewRelease {
        id: release(id),
        previous: previous.map(release),
        ..run(stage.releases.release(&release(NEW))).unwrap()
    });
}

/// Also not by a program that was started again, and not before the last bit is cleared up.
#[test]
fn no_update_begins_before_the_last_one_is_cleared_up() {
    let stage = Stage::new(&SCHOOL);
    add(&stage, "release-3", Some(NEW));
    let program = stage.program();
    let first = stage.begins(&program);
    let mut states = Vec::new();
    while !stage.record().cleared_up {
        states.push(stage.record().state);
        for program in [&program, &stage.program()] {
            for to in [NEW, "release-3"] {
                let refused = run(program.updates.begin(&release(to)));
                assert_eq!(refused, Err(NotBegun::OtherUpdate(first.clone())));
            }
        }
        run(program.updates.go_on());
    }
    states.dedup();
    assert_eq!(states.first(), Some(&UpdateState::Planned));
    assert_eq!(states.last(), Some(&UpdateState::Done), "{states:?}");
    assert_eq!(stage.record().id, first);
    add(&stage, "release-4", Some(OLD));
    let (previous, live) = (release(OLD), release(NEW));
    let refused = run(program.updates.begin(&release("release-4")));
    assert_eq!(refused, Err(NotBegun::Follows { previous, live }));
    assert!(run(program.updates.begin(&release("release-3"))).is_ok());
}

#[test]
fn only_a_release_that_is_there_and_not_live_can_be_the_next_one() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    let begin = |to| run(program.updates.begin(&release(to)));
    assert_eq!(begin(OLD), Err(NotBegun::AlreadyLive));
    let missing = Err(ReleaseError::Missing.into());
    assert_eq!(begin("release-7"), missing);
    let all = run(yours_core::ports::ledger::Ledger::updates(&*stage.ledger));
    assert_eq!(all, Ok(vec![]));
    assert_eq!(run(program.updates.go_on()), Now::NoUpdate);
}

/// Its database changes lead from the release before it, and they would run on other data. Nothing is
/// written down, so the right one can begin at once.
#[test]
fn a_release_replaces_only_the_one_that_it_follows() {
    let live = || release(OLD);
    let skips = NotBegun::Follows {
        previous: release(NEW),
        live: live(),
    };
    let first = NotBegun::FollowsNone { live: live() };
    for (previous, refusal) in [(Some(NEW), skips), (None, first)] {
        let stage = Stage::new(&SCHOOL);
        add(&stage, "release-3", previous);
        let program = stage.program();
        let refused = run(program.updates.begin(&release("release-3")));
        assert_eq!(refused, Err(refusal));
        let all = run(yours_core::ports::ledger::Ledger::updates(&*stage.ledger));
        assert_eq!(all, Ok(vec![]));
        stage.begins(&program);
    }
}

/// One call is in the middle of a piece, and others come in the same program.
#[test]
fn one_call_works_at_a_time() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.start(Places::hanging_at("one_try", Hangs::Before));
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    while stage.record().state != UpdateState::Migrated {
        run(program.updates.go_on());
    }
    let mut works = pin!(program.updates.go_on());
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(works.as_mut().poll(&mut context), Poll::Pending);
    let before = stage.record();

    let updates = &program.updates;
    assert!(matches!(run(updates.go_on()), Now::NotNow { .. }));
    assert!(run(updates.recover()).is_err());
    assert_eq!(run(updates.begin(&release(NEW))), Err(NotBegun::Busy));
    assert_eq!(run(updates.stop("now")), Err(NotDone::Busy));
    assert_eq!(run(updates.go_without_the_owner()), Err(NotDone::Busy));
    assert_eq!(stage.record(), before);
}
