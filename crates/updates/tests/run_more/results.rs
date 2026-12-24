//! What the pages are told after a failure (`Stands::after_failure`), with a row that the run itself has written.

use crate::stage::{BROKEN, GOOD, Now, Program, Stage, a_wish};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{Try, VersionResult};
use yours_testkit::build::version;
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::run::AfterFailure;

/// `None`: its result is not `Failed`.
fn told(stage: &Stage, program: &Program) -> Option<AfterFailure> {
    let update = stage.record();
    let all = run(program.updates.results(&update)).unwrap();
    let one = all
        .into_iter()
        .find(|one| one.version == version("steps"))?;
    (one.result == Some(VersionResult::Failed)).then(|| one.after_failure(&update))
}

fn failures(stage: &Stage) -> usize {
    let update = stage.record();
    let row = update.versions.get(&version("steps"));
    row.map_or(0, |row| row.failures.len())
}

/// While the third try is built and tested, the result is still that of the second. Nothing is lost yet.
#[test]
fn no_try_is_left_only_when_the_third_one_has_failed_itself() {
    const LAST_IS_GOOD: &[&str] = &[BROKEN, BROKEN, GOOD];
    const LAST_IS_BROKEN: &[&str] = &[BROKEN, BROKEN, BROKEN];
    for (tries, at_the_end) in [
        (LAST_IS_GOOD, None),
        (LAST_IS_BROKEN, Some(AfterFailure::NoTryLeft)),
    ] {
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, Some(Safe))]);
        let program = stage.program();
        stage.begins(&program);
        while failures(&stage) < 2 {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        assert_eq!(told(&stage, &program), Some(AfterFailure::AnotherTry));

        // It is being built.
        let program = stage.start(Places::hanging_at("one_try", Hangs::Before));
        run(program.updates.recover()).unwrap();
        while !program.places.is_hanging() {
            let mut works = pin!(program.updates.go_on());
            let mut context = Context::from_waker(Waker::noop());
            match works.as_mut().poll(&mut context) {
                Poll::Ready(now) => assert_eq!(now, Now::GoOn),
                Poll::Pending => assert!(program.places.is_hanging()),
            }
        }
        let row = stage.record().versions[&version("steps")].clone();
        let last = row.tries.unwrap();
        assert_eq!((last.number, last.last), (3, Try::Running));
        assert_eq!(told(&stage, &program), Some(AfterFailure::AnotherTry));

        // It is built, and being tested.
        let program = stage.program();
        run(program.updates.recover()).unwrap();
        while stage.candidate("steps").is_none() {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        assert_eq!(told(&stage, &program), Some(AfterFailure::AnotherTry));
        while failures(&stage) < 3 && told(&stage, &program).is_some() {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        assert_eq!(told(&stage, &program), at_the_end);
    }
}
