//! Somebody saves while the versions are tested, or while the owner thinks (spec 05, "Whoever saves during
//! the tests").

use crate::outside::until_it_ends;
use crate::stage::{
    BROKEN, GOOD, How, LATE, LOOKS_NEW, LOSES_LATE, Now, OLD, Program, Stage, Wish, a_wish, answer,
};
use std::sync::atomic::Ordering;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::platform::{Points, Which};
use yours_core::ports::versions::LastFailure;
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{OldVersionSafety, UpdateState};
use yours_testkit::build::{Visitor, person, put, school_time, step, version};
use yours_testkit::places::Places;
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::plan::MOST_ROUNDS;

/// Starting value.
const MOST_COPIES: usize = 3;

const fn steps(tries: &'static [&'static str], old: Option<OldVersionSafety>) -> Wish {
    a_wish("steps", &["pupil-1"], tries, old)
}

/// An update whose versions all have an answer to every test, and nothing else has happened.
fn tested(wishes: &[Wish]) -> (Stage, Program) {
    let stage = Stage::new(wishes);
    let program = stage.program();
    stage.begins(&program);
    while !wishes.iter().all(|wish| is_tested(&stage, wish)) {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert_eq!(stage.record().state, UpdateState::Migrated);
    (stage, program)
}

fn is_tested(stage: &Stage, wish: &Wish) -> bool {
    let mut people = wish.people.iter().map(|name| person(name));
    let new = stage.candidate(wish.id);
    new.is_some_and(|new| people.all(|who| new.records_of.contains_key(&who)))
}

/// How often saves were held for a copy. The switch holds the pages too, and not only the saves.
fn copies(program: &Program) -> usize {
    let calls = program.places.calls().into_iter();
    calls.filter(|call| call == "hold saves").count()
}

fn points(stage: &Stage) -> usize {
    run(Points::list(&*stage.platform, &Which::AllOurs))
        .unwrap()
        .len()
}

fn keys(all: &[&str]) -> Vec<String> {
    all.iter().map(|key| (*key).to_owned()).collect()
}

/// Only the one who saved, and only their records. The rest was found out already.
#[test]
fn whoever_saved_since_the_copy_is_looked_for_again_in_a_new_one() {
    let (stage, program) = tested(&[
        steps(&[GOOD], None),
        a_wish("other", &["pupil-2"], &[GOOD], None),
    ]);
    let asked = stage.asked().len();
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));

    let seen = [keys(&["kept"]), keys(&["kept", LATE])];
    assert_eq!(stage.in_the_copies("pupil-1"), seen);
    let since = stage.asked().split_off(asked);
    assert_eq!(since, ["records of pupil-1 in steps"]);
    assert_eq!(copies(&program), 2);
    assert_eq!(stage.builds.orders().len(), 2, "nothing is built again");
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "other, new");
    assert!(stage.has("pupil-1", "steps", LATE));
}

/// Each copy holds the saves of everybody for a moment.
#[test]
fn without_such_a_save_no_second_copy_is_taken() {
    let wishes = [steps(&[GOOD], None)];
    let (stage, program) = tested(&wishes);
    assert_eq!(program.ends(), How::Switched);
    assert_eq!(copies(&program), 1);
    assert_eq!(stage.in_the_copies("pupil-1").len(), 1);

    // The same update, with one.
    let (stage, program) = tested(&wishes);
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(program.ends(), How::Switched);
    assert_eq!(copies(&program), 2);
}

/// The next try hears why, and nothing about the person or the record. It is tested in the new copy.
#[test]
fn a_new_version_that_cannot_read_such_a_save_is_built_again() {
    let (stage, program) = tested(&[steps(&[LOSES_LATE, GOOD], None)]);
    let key = format!("{LATE}-7x7");
    assert!(stage.saves("pupil-1", "steps", &key));
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 2);
    let why = orders[1].last_failure.as_ref().unwrap();
    assert!(matches!(why, LastFailure::OtherTest { .. }), "{why:?}");
    let why = format!("{why:?}");
    for private in ["pupil-1", &key, "kept"] {
        assert!(!why.contains(private), "{why}");
    }
    let seen = stage.in_the_copies("pupil-1");
    assert_eq!(seen.last(), Some(&keys(&["kept", &key])));
}

#[test]
fn nobody_goes_to_a_version_that_cannot_read_what_they_saved() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let (stage, program) = tested(&[steps(&[LOSES_LATE; 3], Some(old))]);
        assert!(stage.saves("pupil-1", "steps", LATE));
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
        assert!(stage.has("pupil-1", "steps", LATE), "the save is kept");
    }
}

/// The keys alone would not show it.
#[test]
fn a_record_with_another_text_counts_as_a_new_one() {
    let (stage, program) = tested(&[steps(&[GOOD], None)]);
    assert!(stage.saves_as("pupil-1", "steps", "kept", "another text"));
    assert_eq!(program.ends(), How::Switched);
    assert_eq!(stage.in_the_copies("pupil-1").len(), 2);
    assert_eq!(copies(&program), 2);
}

/// The same text under another key, and nothing at all any more.
#[test]
fn a_record_that_is_gone_counts_too() {
    for moves in [true, false] {
        let (stage, program) = tested(&[steps(&[GOOD], None)]);
        let text = "kept";
        assert!(stage.deletes("pupil-1", "steps", "kept"));
        assert!(!moves || stage.saves_as("pupil-1", "steps", "moved", text));
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        let now = keys(if moves { &["moved"] } else { &[] });
        assert_eq!(stage.in_the_copies("pupil-1"), [keys(&["kept"]), now]);
        assert_eq!(copies(&program), 2);
    }
}

/// The stage itself: a copy without a record that nobody took away is no copy of the live database. Without a reason, one
/// person's own record is missing here, and somebody else's reason doesn't count for them.
#[test]
#[should_panic(expected = "no copy of the live database")]
fn a_copy_that_lacks_a_record_for_no_reason_is_noticed() {
    let stage = Stage::new(&[
        steps(&[GOOD], None),
        a_wish("other", &["pupil-2"], &[GOOD], None),
    ]);
    assert!(stage.deletes("pupil-1", "steps", "kept"));
    assert!(stage.deletes("pupil-2", "other", "kept"));
    let nobody_said_so = (person("pupil-1"), "steps".to_owned(), "kept".to_owned());
    assert!(stage.taken_away.lock().unwrap().remove(&nobody_said_so));
    let program = stage.program();
    stage.begins(&program);
    program.ends();
}

/// It was saved in a trial, before the copy, and counts only since the yes. So the time of a save says nothing.
#[test]
fn a_yes_during_the_tests_brings_older_records() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let until = school_time().plus(3600);
    let trial = AccessChange::StartTrial {
        version: version("steps"),
        until,
    };
    stage.change("pupil-5", trial);
    let who = person("pupil-5");
    let access = run(stage.live.access(&World::Live, &who)).unwrap().unwrap();
    let epoch = access.stored_trial().unwrap().epoch;
    let mut tries = Visitor::new("pupil-5").sends("in the trial");
    tries.release = stage.live_release();
    let tries = tries.on("steps", "steps", epoch);
    let write = put("steps", "tried", serde_json::json!("tried"));
    run(stage.live.save(&tries.arrive(), step(1), &write, tries.now)).unwrap();

    let program = stage.program();
    stage.begins(&program);
    while !is_tested(&stage, &steps(&[GOOD], None)) {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.joined_later.lock().unwrap().insert(who);
    let yes = AccessChange::Accept {
        epoch,
        copy_records: None,
    };
    stage.change("pupil-5", yes);
    assert_eq!(program.ends(), How::Switched);
    assert_eq!(stage.uses("pupil-5"), "steps, new");
    let seen = stage.in_the_copies("pupil-5");
    assert_eq!(seen.last(), Some(&keys(&["tried"])));
    assert_eq!(stage.in_the_copies("pupil-1").len(), 1);
}

/// It can take hours, and each copy holds everybody's saves. So nobody looks before the answer, also not for a version
/// that has passed already. The answer stays, and nobody is asked twice.
#[test]
fn what_is_saved_while_the_owner_thinks_is_looked_for_after_the_answer() {
    let (stage, program) = tested(&[
        steps(&[LOOKS_NEW], Some(Safe)),
        a_wish("other", &["pupil-2"], &[GOOD], None),
    ]);
    let question = program.questions().remove(0);
    let copies_before = copies(&program);
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert!(stage.saves("pupil-2", "other", LATE));
    assert_eq!(program.questions(), std::slice::from_ref(&question));
    assert_eq!(copies(&program), copies_before, "not before the answer");
    let yes = answer(&question, true);
    assert_eq!(run(program.updates.owner_says(&yes)), Ok(()));
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(copies(&program), copies_before + 1);
    for name in ["pupil-1", "pupil-2"] {
        let seen = stage.in_the_copies(name);
        assert_eq!(seen, [keys(&["kept"]), keys(&["kept", LATE])]);
    }
    assert_eq!(stage.times_asked("comparison of steps with main"), 1);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The owner does not want to answer now, and that holds for the rest of the update, also after a restart. The
/// others are looked for as always.
#[test]
fn without_an_answer_the_others_are_looked_for_too() {
    let (stage, program) = tested(&[
        a_wish("asks", &["pupil-2"], &[LOOKS_NEW], Some(Safe)),
        steps(&[LOSES_LATE, GOOD], None),
    ]);
    program.questions();
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    let program = stage.program();
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "asks, old");
    let tries = stage.builds.orders().into_iter();
    let tries = tries.filter(|order| order.old.id.as_str() == "steps");
    assert_eq!(tries.count(), 2, "the first one loses what was saved");
}

/// Otherwise one person could hold up the update for everybody.
#[test]
fn somebody_who_never_stops_saving_does_not_hold_up_the_update() {
    let (stage, program) = tested(&[steps(&[GOOD], None)]);
    let points_before = points(&stage);
    let mut pieces = 0;
    while stage.record().state == UpdateState::Migrated {
        assert!(pieces < 50, "it never comes to the switch");
        pieces += 1;
        let key = format!("{LATE}-{pieces}");
        assert!(stage.saves("pupil-1", "steps", &key));
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
        assert!(points(&stage) <= points_before, "an old copy takes up room");
    }
    assert_eq!(copies(&program), MOST_COPIES);
    assert_eq!(stage.in_the_copies("pupil-1").len(), MOST_COPIES);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    for piece in 1..=pieces {
        let key = format!("{LATE}-{piece}");
        assert!(stage.has("pupil-1", "steps", &key), "{key}");
    }
}

/// It passed in its last round. Whoever saves then must not lose it only because no round is left.
#[test]
fn a_version_that_needed_all_its_rounds_gets_new_ones() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let unsure = usize::from(MOST_ROUNDS) - 1;
    stage.trouble.records_unsure.store(unsure, Ordering::SeqCst);
    let program = stage.program();
    stage.begins(&program);
    while stage.candidate("steps").is_none() || stage.rounds("steps") < MOST_ROUNDS {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(program.ends(), How::Switched);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let seen = stage.in_the_copies("pupil-1");
    assert_eq!(seen.last(), Some(&keys(&["kept", LATE])));
}

/// "We don't know" is no pass here either, and it has the same limit.
#[test]
fn a_version_that_says_nothing_about_them_stays_behind() {
    let (stage, program) = tested(&[steps(&[GOOD], Some(Safe))]);
    assert!(stage.saves("pupil-1", "steps", LATE));
    stage.trouble.records_unsure.store(1000, Ordering::SeqCst);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    let rounds = stage.in_the_copies("pupil-1").len() - 1;
    assert_eq!(rounds, usize::from(MOST_ROUNDS));
}

/// What is built on it waits for the answer. It is the same build afterwards, so nothing of the child is lost.
#[test]
fn a_child_is_built_again_only_if_its_parent_is() {
    for (tries, orders) in [(&[GOOD] as &[_], 2), (&[LOSES_LATE, GOOD], 4)] {
        let child = Wish {
            parent: "steps",
            ..a_wish("child", &["pupil-2"], &[GOOD], None)
        };
        let (stage, program) = tested(&[steps(tries, None), child]);
        assert!(stage.saves("pupil-1", "steps", LATE));
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new");
        assert_eq!(stage.uses("pupil-2"), "child, new");
        assert_eq!(stage.builds.orders().len(), orders, "{tries:?}");
        assert_eq!(copies(&program), 2);
    }
}

/// While pages are held, everybody waits.
#[test]
fn nothing_is_looked_for_during_the_switch() {
    let (stage, program) = tested(&[steps(&[GOOD], None)]);
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(program.ends(), How::Switched);
    let calls = program.places.calls();
    let held = calls.iter().position(|call| call == "hold pages").unwrap();
    for call in ["hold saves", "copy_world", "are_found", "run", "compare"] {
        assert!(!calls[held..].contains(&call.to_owned()), "{call}");
    }
    assert_eq!(calls.iter().filter(|call| *call == "are_found").count(), 2);
}

/// Nobody is moved without the look, and the next call does it.
#[test]
fn a_copy_that_cannot_be_had_now_comes_later() {
    let (stage, program) = tested(&[steps(&[LOSES_LATE, GOOD], None)]);
    assert!(stage.saves("pupil-1", "steps", LATE));
    let faults = &stage.platform.faults;
    faults.next(PlatformCall::Capture, PlatformFault::Refused);
    program.why_not_now();
    assert_eq!(stage.live_release().as_str(), OLD);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert!(stage.saves("pupil-1", "steps", "meanwhile"), "nobody waits");
    // Also by a program that was started again.
    let program = stage.program();
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 2);
    let seen = stage.in_the_copies("pupil-1");
    assert_eq!(seen[1], keys(&["kept", LATE, "meanwhile"]));
}

/// The program ends at every place after the save. Whoever is moved was looked for with it, in a new copy.
#[test]
fn an_end_at_any_place_forgets_no_such_save() {
    let mut ends = [0, 0];
    for place in 1.. {
        let stage = Stage::new(&[
            steps(&[LOSES_LATE, GOOD], None),
            a_wish("lost", &["pupil-2"], &[BROKEN; 3], Some(Safe)),
        ]);
        let program = stage.program();
        stage.begins(&program);
        while !is_tested(&stage, &steps(&[GOOD], None)) {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        drop(program);
        assert!(stage.saves("pupil-1", "steps", LATE));
        let program = stage.start(Places::ending_at(place));
        until_it_ends(program.updates.recover());
        program.goes_as_far_as_it_can();
        if program.places.passed() < place {
            break;
        }
        drop(program);
        let program = stage.repair();
        let is_new = stage.check(&program);
        let expected = if is_new {
            ["steps, new", "lost, old"]
        } else {
            ["steps, old", "lost, old"]
        };
        let now = ["pupil-1", "pupil-2"].map(|name| stage.uses(name));
        assert_eq!(now, expected, "place {place}");
        assert!(stage.has("pupil-1", "steps", LATE), "place {place}");
        if is_new {
            let seen = stage.in_the_copies("pupil-1");
            let all = keys(&["kept", LATE]);
            assert_eq!(seen.last(), Some(&all), "place {place}");
            let made = stage.builds.orders().into_iter();
            let made = made.filter(|order| order.old.id.as_str() == "steps");
            assert!(made.count() >= 2, "place {place}");
        }
        ends[usize::from(is_new)] += 1;
    }
    let [old, new] = ends;
    eprintln!("{old} times the old release, {new} times the new one");
    assert!(old > 0 && new > 50, "{old}, {new}");
}
