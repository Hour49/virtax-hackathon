//! "We don't know": it never counts as passed, costs no try, and has a limit.

use crate::outside::until_it_ends;
use crate::stage::{
    GOOD, HANGS_UP, NOT_COMPARED, Now, Program, Stage, Wish, a_wish, id, our_failure,
};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::plan::MOST_ROUNDS;

const fn steps(
    tries: &'static [&'static str],
    old: Option<yours_core::version::OldVersionSafety>,
) -> Wish {
    a_wish("steps", &["pupil-1"], tries, old)
}

/// A hostile version hangs up during a save, on purpose and every time.
#[test]
fn a_version_that_never_answers_does_not_stop_the_update() {
    for (text, asked) in [
        (HANGS_UP, "check of steps on steps"),
        (NOT_COMPARED, "comparison of steps with main"),
    ] {
        for (old, to) in [
            (Some(Safe), "steps, old"),
            (Some(Unsafe), "main"),
            (None, "main"),
        ] {
            let tries: &'static [&'static str] = vec![text].leak();
            let good = a_wish("good", &["pupil-2"], &[GOOD], None);
            let stage = Stage::new(&[steps(tries, old), good]);
            let program = stage.updates();
            assert!(stage.check(&program));
            assert_eq!(stage.uses("pupil-1"), to, "it {text}");
            assert_eq!(stage.uses("pupil-2"), "good, new");
            assert_eq!(stage.times_asked(asked), usize::from(MOST_ROUNDS));
            let orders = stage.builds.orders().into_iter();
            let its = orders.filter(|order| order.old.id == id("steps"));
            assert_eq!(its.count(), 1, "it costs no try");
        }
    }
}

/// What was found once is not asked again, also when another part said nothing.
#[test]
fn only_what_is_unknown_is_tested_again() {
    let stage = Stage::new(&[steps(&[NOT_COMPARED], Some(Safe))]);
    stage.updates();
    assert_eq!(stage.times_asked("check of steps on steps"), 1);
    assert_eq!(stage.times_asked("the owner's check on steps"), 1);
    assert_eq!(stage.times_asked("records of pupil-1 in steps"), 1);
}

/// The answer that comes in the end counts.
#[test]
fn a_test_that_is_cut_off_once_passes_the_next_time() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let hung_up = yours_core::ports::guest::DialError::NoAnswer { why: "once".into() };
    let hung_up = yours_core::ports::versions::VisitError::Dial(hung_up);
    stage.four_way.faults.next((), hung_up.into());
    let program = stage.updates();
    assert_eq!(stage.four_way.faults.left(), 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

fn until_a_candidate(stage: &Stage, program: &Program) {
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
}

/// Our database fails. The call ends, so the program does not spin, and it says why.
#[test]
fn our_own_failure_ends_the_call_and_is_no_verdict() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    stage.checks.faults.next((), our_failure());
    let now = run(program.updates.go_on());
    assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
    let found = stage.candidate("steps").unwrap().found;
    assert_eq!(found, [].into(), "nothing was found out");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 1);
}

/// The same for the test of the old version. After the last round nobody may use it.
#[test]
fn an_old_version_that_stays_unknown_counts_as_unsafe() {
    let stage = Stage::new(&[steps(&[crate::stage::BROKEN; 3], None)]);
    stage.old_with_new.answers(&id("steps"), Err(our_failure()));
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..MOST_ROUNDS {
        program.why_not_now();
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    assert!(stage.version("steps").cannot_start);
}

/// If the program ended each time that a version is tested, a counter in memory would begin again.
#[test]
fn a_restart_gives_no_round_away() {
    let stage = Stage::new(&[steps(&[HANGS_UP], Some(Safe))]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    for round in 1..=MOST_ROUNDS {
        let program = stage.start(Places::hanging_at("run", Hangs::Before));
        run(program.updates.recover()).unwrap();
        assert_eq!(
            until_it_ends(program.updates.go_on()),
            None,
            "round {round}"
        );
    }
    assert_eq!(stage.times_asked("check of steps on steps"), 0);
    let program = stage.repair();
    assert_eq!(stage.times_asked("check of steps on steps"), 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// The plain new app is ours, and nobody can be hostile in it. So this has no limit, and nobody is
/// touched meanwhile.
#[test]
fn an_unsure_new_app_goes_no_further() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    *stage.new_app.lock().unwrap() = HANGS_UP;
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..5 {
        program.why_not_now();
    }
    assert_eq!(stage.builds.orders().len(), 0);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    *stage.new_app.lock().unwrap() = GOOD;
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}
