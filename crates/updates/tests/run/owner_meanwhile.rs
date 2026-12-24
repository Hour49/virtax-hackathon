//! The owner and the run write into the same row. What one of them has read can be old when it writes.

use crate::held::{HeldProgram, What};
use crate::stage::{BROKEN, GOOD, LOOKS_NEW, Now, Stage, a_wish, answer};
use std::sync::atomic::Ordering;
use yours_core::ports::ledger::Ledger;
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::UpdateRecord;
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::plan::{MOST_ROUNDS, Refused};
use yours_updates::run::{Asks, NotDone, OldVersionCan, Question};

/// The owner said no, and the program that builds it again has not begun yet. Whatever it removes waits.
fn after_a_no(tries: &'static [&'static str]) -> (Stage, HeldProgram, Question) {
    let stage = Stage::new(&[a_wish("asks", &["pupil-1"], tries, Some(Safe))]);
    let held = HeldProgram::of(&stage);
    let Some(Now::WaitsForOwner(questions)) = held.goes_on(|_| Some(0)) else {
        panic!("the owner is never asked");
    };
    let question = questions[0].clone();
    let says = answer(&question, false);
    run(held.program.updates.owner_says(&says)).unwrap();
    drop(held);
    stage.trouble.removals_wait.store(true, Ordering::SeqCst);
    let held = HeldProgram::starts(&stage, Places::default());
    (stage, held, question)
}

fn has_a_build(stage: &Stage, question: &Question) -> bool {
    let row = run(stage.ledger.version(&question.new)).unwrap();
    row.unwrap().build.is_some()
}

/// The run has read the no, and the owner changes it before the next try begins. The build that is fine now is
/// not removed.
#[test]
fn a_no_that_becomes_a_yes_keeps_its_build() {
    let (stage, held, question) = after_a_no(&[LOOKS_NEW, BROKEN, BROKEN]);
    let yes = answer(&question, true);
    // The call waits before it removes what an earlier one left in test worlds.
    let both = held.one_call_beside(held.program.updates.owner_says(&yes));
    let (now, said) = both.unwrap();
    assert_eq!(said, Ok(()));
    assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
    assert!(has_a_build(&stage, &question), "it is removed");
    held.to_the_end(|_| 0);
    assert_eq!(stage.uses("pupil-1"), "asks, new");
}

/// The next try has begun to remove the build. A yes to it comes too late, and is not taken.
#[test]
fn nobody_says_yes_to_a_build_that_is_being_removed() {
    let (stage, held, question) = after_a_no(&[LOOKS_NEW, GOOD]);
    let yes = answer(&question, true);
    let later = async {
        held.until(|step| step.is(question.new.as_str(), What::Remove))
            .await;
        held.program.updates.owner_says(&yes).await
    };
    let (now, said) = held.one_call_beside(later).unwrap();
    assert_eq!(said, Err(NotDone::Refused(Refused::OtherBuild)));
    assert_eq!(now, Now::GoOn);
    assert!(!has_a_build(&stage, &question));
    held.to_the_end(|_| 0);
    assert_eq!(stage.uses("pupil-1"), "asks, new");
    let second = stage.candidate("asks").unwrap();
    assert!(second.build != question.build && second.owner.is_none());
}

/// The page has read the row in the middle of the last round, and asks for the results when it is over. It
/// must not say that the old version can't stay.
#[test]
fn an_old_row_is_no_reason_to_guess() {
    let stage = Stage::new(&[a_wish("asks", &["pupil-1"], &[LOOKS_NEW], Some(Safe))]);
    let held = HeldProgram::of(&stage);
    let now = held.goes_on(|_| Some(0));
    assert!(matches!(now, Some(Now::WaitsForOwner(_))), "{now:?}");
    let asks = |update: &UpdateRecord| {
        let all = run(held.program.updates.results(update)).unwrap();
        all[0].asks.clone()
    };
    let mut seen = stage.record();
    let known = asks(&seen);
    let row = seen.versions.values_mut().next().unwrap();
    let tested = row.old_version.take().unwrap();
    row.rounds.insert(tested.build, MOST_ROUNDS);
    let stays = |asks: &Option<Asks>| asks.as_ref().map(|asks| asks.old_version);
    assert_eq!(stays(&known), Some(OldVersionCan::Stay));
    assert_eq!(asks(&seen), known);
}

/// After "go on without an answer" everybody's place is fixed.
#[test]
fn nothing_is_asked_any_more_when_the_owner_went_on() {
    let stage = Stage::new(&[a_wish("asks", &["pupil-1"], &[LOOKS_NEW], Some(Safe))]);
    let held = HeldProgram::of(&stage);
    held.goes_on(|_| Some(0));
    let asks = || {
        let all = run(held.program.updates.results(&stage.record())).unwrap();
        all[0].asks.is_some()
    };
    assert!(asks());
    run(held.program.updates.go_without_the_owner()).unwrap();
    assert!(!asks());
}
