//! The owner and the run write into the same row. What one of them has read can be old when it writes.

use crate::held::{HeldProgram, Step, What};
use crate::outside::until_it_ends;
use crate::stage::{BROKEN, GOOD, LOOKS_NEW, Now, Stage, TEACHER, a_wish, answer};
use std::cell::Cell;
use std::sync::atomic::Ordering;
use yours_core::ports::ledger::Ledger;
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{Sharing, UpdateRecord, VersionRecord};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::plan::{MOST_ROUNDS, Refused, rounds};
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

/// The fleet removes the build in steps, and it can be half gone when the program ends. The row of the update still
/// names it then.
#[test]
fn nobody_says_yes_to_a_build_that_is_half_removed() {
    let (stage, held, question) = after_a_no(&[LOOKS_NEW, GOOD]);
    let ended = held.one_call(|waiting| {
        let is_it = waiting[0].is(question.new.as_str(), What::Remove);
        (!is_it).then_some(0)
    });
    assert_eq!(ended, None, "it removes nothing");
    drop(held);
    let program = stage.program();
    let said = run(program.updates.owner_says(&answer(&question, true)));
    assert_eq!(said, Err(NotDone::Refused(Refused::OtherBuild)));
    program.goes_on_after_each_pause();
    assert_eq!(stage.uses("pupil-1"), "asks, new");
    let second = stage.candidate("asks").unwrap();
    assert!(second.build != question.build && second.owner.is_none());
}

/// The build is removed, and then our database can't save the next try. The row of the update still names the build
/// that is gone, for this program and for the next one.
#[test]
fn nobody_says_yes_to_a_build_that_is_gone_when_the_store_fails() {
    let (stage, held, question) = after_a_no(&[LOOKS_NEW, GOOD]);
    stage.trouble.after_a_removal.store(true, Ordering::SeqCst);
    let now = held.one_call(|_| Some(0));
    assert!(matches!(now, Some(Now::NotNow { .. })), "{now:?}");
    assert_eq!(stage.candidate("asks").unwrap().build, question.build);
    let yes = answer(&question, true);
    let too_late = Err(NotDone::Refused(Refused::OtherBuild));
    assert_eq!(run(held.program.updates.owner_says(&yes)), too_late);
    drop(held);
    let program = stage.program();
    assert_eq!(run(program.updates.owner_says(&yes)), too_late);
    program.goes_on_after_each_pause();
    assert_eq!(stage.uses("pupil-1"), "asks, new");
    let second = stage.candidate("asks").unwrap();
    assert!(second.build != question.build && second.owner.is_none());
}

/// The program ends at every place of the call that begins the next try, and then the owner changes the no. A yes
/// that is taken is always about a build that is there.
#[test]
fn a_yes_after_an_end_is_never_about_a_build_that_is_gone() {
    let mut said = [0, 0];
    for place in 1.. {
        let (stage, held, question) = after_a_no(&[LOOKS_NEW, GOOD]);
        drop(held);
        stage.trouble.removals_wait.store(false, Ordering::SeqCst);
        let program = stage.start(Places::ending_at(place));
        until_it_ends(program.updates.go_on());
        if program.places.passed() < place {
            break;
        }
        let program = stage.program();
        let yes = run(program.updates.owner_says(&answer(&question, true)));
        said[usize::from(yes.is_ok())] += 1;
        assert_eq!(yes.is_ok(), has_a_build(&stage, &question), "at {place}");
        program.goes_on_after_each_pause();
        assert_eq!(stage.uses("pupil-1"), "asks, new", "at {place}");
        let last = stage.candidate("asks").unwrap();
        assert_eq!(last.build == question.build, yes.is_ok(), "at {place}");
    }
    assert!(said.iter().all(|times| *times > 0), "{said:?}");
}

/// Somebody else changes the row of the version, twice, before it is written down that its build is gone. Both
/// changes stay, and nobody says yes to the build.
#[test]
fn a_change_of_the_row_stays_when_its_build_goes() {
    let (stage, held, question) = after_a_no(&[LOOKS_NEW, GOOD]);
    drop(held);
    stage.trouble.removals_wait.store(false, Ordering::SeqCst);
    let (ledger, new) = (stage.ledger.clone(), question.new.clone());
    let changes: [fn(&mut VersionRecord); 2] = [
        |row| row.sharing = Sharing::OwnerRefused,
        |row| row.cannot_start = true,
    ];
    let mut left = changes.into_iter();
    let program = stage.start(Places::meanwhile(
        "replace_version",
        changes.len(),
        move || {
            let mut row = run(ledger.version(&new)).unwrap().unwrap();
            left.next().unwrap()(&mut row);
            run(ledger.save_version(&row)).unwrap();
        },
    ));
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    let row = run(stage.ledger.version(&question.new)).unwrap().unwrap();
    assert_eq!(
        (row.sharing, row.cannot_start, row.build),
        (Sharing::OwnerRefused, true, None)
    );
    let said = run(program.updates.owner_says(&answer(&question, true)));
    assert_eq!(said, Err(NotDone::Refused(Refused::OtherBuild)));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "asks, new");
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

/// The test of the old version does not know, so we look whether our server is quick enough. After a yes nobody
/// needs to know that, and the round does not count.
#[test]
fn a_yes_ends_the_look_at_the_speed_too() {
    let stage = Stage::new(&[a_wish("asks", &["pupil-1"], &[LOOKS_NEW], None)]);
    let held = HeldProgram::of(&stage);
    while stage
        .candidate("asks")
        .is_none_or(|new| new.found.is_empty())
    {
        assert_eq!(held.one_call(|_| Some(0)), Some(Now::GoOn));
    }
    let new = stage.candidate("asks").unwrap();
    let question = Question {
        version: yours_testkit::build::version("asks"),
        new: new.version,
        build: new.build,
    };
    drop(held);
    stage.trouble.removals_wait.store(true, Ordering::SeqCst);
    let held = HeldProgram::starts(&stage, Places::default());
    let is_tested = Cell::new(false);
    let the_look_begins = |waiting: &[Step]| {
        let is_test = waiting.iter().any(|step| step.is("asks", What::OldVersion));
        is_tested.set(is_tested.get() || is_test);
        is_tested.get() && waiting.iter().any(|step| step.is("worlds", What::Remove))
    };
    let yes = answer(&question, true);
    let ended = held.one_call_with_an_answer(&yes, the_look_begins, |_, _| Some(0));
    assert_eq!(ended, (Some(Now::GoOn), Some(Ok(()))));
    assert_eq!(stage.speed_looks(TEACHER), 0, "it looks all the same");
    let old = stage.version("asks").build.unwrap().hash;
    assert_eq!(rounds(&stage.record(), &question.version, &old), 0);
    held.to_the_end(|_| 0);
    assert!(stage.check(&held.program));
    assert_eq!(stage.uses("pupil-1"), "asks, new");
}
