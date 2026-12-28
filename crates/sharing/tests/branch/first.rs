//! **The first rule: a pupil's change is for pupils only.** If a teacher used a pupil's hostile version, it could send that
//! pupil the work of others as a message, and the doorman would let it through, because a teacher may do that.
//!
//! Each test has somebody beside them for whom the same thing works. So a refusal that comes from something else is noticed.

use crate::stage::Stage;
use crate::town::{
    ANA, NICO, PARENT, TEACHER, gets_the_role, has_a_trial, is_offered, joins, no, opened, start,
    uses_steps, yes,
};
use yours_core::access::Role;
use yours_sharing::joins::Stands;
use yours_sharing::opening::NotOffered;
use yours_sharing::openings::Problem;
use yours_testkit::live::{LiveCall, LiveFault};

const NOT_FOR_THEM: Problem = Problem::NotOffered(NotOffered::NotForThem);

/// "teacher-1" even owns the app and has said yes to it for others.
#[test]
fn a_pupils_change_is_never_offered_to_a_teacher_or_a_parent() {
    let stage = opened();
    assert!(is_offered(&stage, NICO), "or nobody would get it at all");
    for name in [TEACHER, "teacher-2", PARENT, "parent-2"] {
        assert!(!is_offered(&stage, name), "{name}");
    }
}

#[test]
fn a_made_up_start_gets_no_trial() {
    let stage = opened();
    for name in [TEACHER, PARENT] {
        let before = stage.access(name);
        assert_eq!(start(&stage, name), Err(NOT_FOR_THEM), "{name}");
        assert_eq!(stage.access(name), before, "{name}");
    }
    assert!(start(&stage, NICO).is_ok());
}

/// Somebody has a trial that they should never have had. The yes asks once more.
#[test]
fn a_made_up_yes_gets_nothing() {
    let stage = opened();
    for name in [TEACHER, PARENT] {
        let epoch = has_a_trial(&stage, name);
        assert_eq!(yes(&stage, name, epoch), Err(NOT_FOR_THEM), "{name}");
        assert!(!uses_steps(&stage, name), "{name}");
        assert_eq!(no(&stage, name, epoch), Ok(Stands::Ended), "{name}");
        assert_eq!(stage.access(name).stored_trial(), None, "{name}");
    }
    let epoch = has_a_trial(&stage, NICO);
    assert_eq!(yes(&stage, NICO, epoch), Ok(Stands::Joined));
}

/// The role of now counts, at each click, and that of the author too.
#[test]
fn a_role_that_changes_during_the_trial_ends_it() {
    for changes in [NICO, ANA] {
        let stage = opened();
        let trying = start(&stage, NICO).unwrap();
        gets_the_role(&stage, changes, Role::Teacher);
        assert!(!is_offered(&stage, NICO), "{changes}");
        let answer = yes(&stage, NICO, trying.epoch);
        assert_eq!(answer, Err(NOT_FOR_THEM), "{changes}");
        assert!(!uses_steps(&stage, NICO), "{changes}");
        gets_the_role(&stage, changes, Role::Pupil);
        assert_eq!(yes(&stage, NICO, trying.epoch), Ok(Stands::Joined));
    }
}

/// An error is no role, and no role is a no.
#[test]
fn without_a_role_nobody_gets_it() {
    let fails = |stage: &Stage| stage.live.faults.next(LiveCall::Role, LiveFault::Fails);
    let stage = opened();
    fails(&stage);
    let answer = start(&stage, NICO);
    assert!(matches!(answer, Err(Problem::Later { .. })), "{answer:?}");
    assert_eq!(stage.access(NICO).stored_trial(), None);

    let trying = start(&stage, NICO).unwrap();
    fails(&stage);
    let answer = yes(&stage, NICO, trying.epoch);
    assert!(matches!(answer, Err(Problem::Later { .. })), "{answer:?}");
    assert!(!uses_steps(&stage, NICO));
    joins(&stage, NICO);
}
