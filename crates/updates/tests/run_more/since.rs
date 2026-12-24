//! More about somebody who saves during the tests (`tests/run/saves_since.rs`).

use crate::outside::until_it_ends;
use crate::stage::{GOOD, How, LATE, LOOKS_NEW, LOSES_LATE, Now, Program, Stage, Wish, a_wish};
use std::collections::BTreeSet;
use std::pin::pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{Gate, LiveStore};
use yours_core::serves::{AppVersion, World};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Try, UpdateState};
use yours_testkit::build::{Visitor, person, put, step, version};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::places::Places;
use yours_testkit::run;

/// Everything of these wishes was tested once.
fn tested(stage: &Stage, wishes: &[Wish]) -> Program {
    let program = stage.program();
    stage.begins(&program);
    let is_tested = |wish: &Wish| {
        let new = stage.candidate(wish.id);
        new.is_some_and(|new| new.records_of.len() == wish.people.len())
    };
    while !wishes.iter().all(is_tested) {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

/// A program from before this was written down has tested them. Nobody knows what they had in the copy.
#[test]
fn whoever_was_tested_by_an_older_program_is_tested_again() {
    let wishes = [a_wish("steps", &["pupil-1"], &[GOOD], None)];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    let was = stage.record();
    let mut older = was.clone();
    let row = older.versions.get_mut(&version("steps")).unwrap();
    let Some(Try::Built(new)) = row.tries.as_mut().map(|tries| &mut tries.last) else {
        panic!("it is built");
    };
    assert_eq!(new.had_in_the_copy.len(), 1);
    new.had_in_the_copy.clear();
    run(stage.ledger.replace_update(Some(&was), &older)).unwrap();
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.in_the_copies("pupil-1").len(), 2);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The first copy is gone by then, and the test of the old version needs worlds too.
#[test]
fn an_old_version_is_tested_in_the_newest_copy() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let wishes = [a_wish("steps", &["pupil-1"], &[LOSES_LATE; 3], Some(old))];
        let stage = Stage::new(&wishes);
        stage.old_tests_have_worlds.store(true, Ordering::SeqCst);
        let program = tested(&stage, &wishes);
        assert!(stage.saves("pupil-1", "steps", LATE));
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
    }
}

/// They said "go on without an answer". What comes of the next try waits for nobody then.
#[test]
fn after_go_on_without_an_answer_nobody_is_asked_about_a_later_try() {
    let wishes = [
        a_wish("asks", &["pupil-2"], &[LOOKS_NEW], Some(Safe)),
        a_wish("steps", &["pupil-1"], &[LOSES_LATE, LOOKS_NEW], Some(Safe)),
    ];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    assert_eq!(program.questions().len(), 1);
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    while stage.record().state == UpdateState::Migrated {
        let all = run(program.updates.results(&stage.record())).unwrap();
        assert!(all.iter().all(|one| one.asks.is_none()), "{all:?}");
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.uses("pupil-2"), "asks, old");
}

/// The answer is kept, but the tests are not over: what nobody could look for may be a save.
#[test]
fn go_on_without_an_answer_skips_no_look_that_failed() {
    let wishes = [
        a_wish("asks", &["pupil-2"], &[LOOKS_NEW], Some(Safe)),
        a_wish("steps", &["pupil-1"], &[LOSES_LATE, GOOD], None),
    ];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    program.questions();
    assert!(stage.saves("pupil-1", "steps", LATE));
    stage.live.faults.next(LiveCall::Record, LiveFault::Fails);
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    assert_eq!(stage.live.faults.left(), 0);
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.in_the_copies("pupil-1").len(), 3);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "asks, old");
}

/// A page of `steps` saves something for `pupil-1` in every copy that is there.
fn a_page_saves(live: &FakeLive, ledger: &FakeLedger) {
    let rows = run(ledger.machines()).unwrap().into_iter();
    let worlds: BTreeSet<_> = rows.map(|row| row.world).collect();
    for world in worlds.iter().filter(|world| **world != World::Live) {
        let Ok(rows) = live.point(world) else {
            continue;
        };
        let access = run(live.access(world, &person("pupil-1"))).unwrap();
        let access = access.unwrap();
        // The new version has an ID of its own.
        let AppVersion::Wish(version) = access.version() else {
            panic!("they use the wish in every copy");
        };
        let mut who = Visitor::new("pupil-1").sends("the page").in_world(world);
        who.release = rows.release().clone();
        let who = who.on(version.as_str(), "steps", access.epoch());
        let write = put("steps", "by-the-page", serde_json::json!("seen"));
        run(live.save(&who.arrive(), step(1), &write, who.now)).unwrap();
    }
}

/// What somebody had is asked before a page is opened in the copy. Otherwise this would look like a save of theirs, and
/// everybody's saves would be held once more for nothing.
#[test]
fn what_a_page_saves_in_the_copy_is_no_save_of_theirs() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let (live, ledger) = (stage.live.clone(), stage.ledger.clone());
    let page = move || a_page_saves(&live, &ledger);
    let program = stage.start(Places::meanwhile("are_found", 1, page));
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    let seen = stage.in_the_copies("pupil-1");
    assert_eq!(seen, [["by-the-page", "kept"]], "the page has saved");
    let calls = program.places.calls().into_iter();
    assert_eq!(calls.filter(|call| call == "hold saves").count(), 1);
}

/// `pupil-1` has saved something since the copy that everything was tested in.
fn has_saved_since() -> Stage {
    let wishes = [a_wish("steps", &["pupil-1"], &[GOOD], None)];
    let stage = Stage::new(&wishes);
    drop(tested(&stage, &wishes));
    assert!(stage.saves("pupil-1", "steps", LATE));
    stage
}

fn keeps_people_waiting(stage: &Stage, program: &Program) -> bool {
    let gate = stage.live.point(&World::Live).unwrap().gate();
    gate == Gate::Closed || program.pages.gate.holds_saves()
}

/// The program goes on until it stands still in the middle of a piece, and `looks` sees it like that. A piece that says
/// "not now" is the last one: the next one could end at the same place for ever.
fn goes_until_it_stands_still(program: &Program, looks: impl FnOnce()) {
    for _ in 0..100 {
        let mut piece = pin!(program.updates.go_on());
        let mut context = Context::from_waker(Waker::noop());
        let now = (0..50).find_map(|_| match piece.as_mut().poll(&mut context) {
            Poll::Ready(now) => Some(now),
            Poll::Pending => None,
        });
        match now {
            Some(Now::GoOn) => {}
            Some(_) => return,
            None => return looks(),
        }
    }
    panic!("the update never ends");
}

/// More places than one update has.
const MOST_PLACES: usize = 5000;

/// Whoever wants to drop a piece asks this before (`OwnersUpdate`).
#[test]
fn a_piece_says_that_it_keeps_people_waiting() {
    let (mut waiting, mut testing) = (0, 0);
    for place in 1..MOST_PLACES {
        let stage = has_saved_since();
        let program = stage.start(Places::ending_at(place));
        if until_it_ends(program.updates.recover()).is_none() {
            continue;
        }
        goes_until_it_stands_still(&program, || {
            if stage.record().state != UpdateState::Migrated {
                return;
            }
            if keeps_people_waiting(&stage, &program) {
                waiting += 1;
                assert!(program.updates.is_pausing(), "place {place}");
            }
            let calls = program.places.calls();
            if calls.last().is_some_and(|call| call == "copy_world") {
                testing += 1;
                assert!(!program.updates.is_pausing(), "place {place}");
            }
        });
        if program.places.passed() < place {
            assert!(waiting > 5 && testing > 0, "{waiting}, {testing}");
            return;
        }
    }
    panic!("it never comes to the end");
}

/// A copy was cut off, and the next piece ends it first. People wait until then.
#[test]
fn a_piece_that_ends_a_copy_says_so_too() {
    let is_cut_off = |place| {
        let stage = has_saved_since();
        let program = stage.start(Places::ending_at(place));
        until_it_ends(program.updates.recover());
        goes_until_it_stands_still(&program, || {});
        let gate = stage.live.point(&World::Live).unwrap().gate();
        let is_meant = stage.record().state == UpdateState::Migrated && gate == Gate::Closed;
        is_meant.then_some(stage)
    };
    let cut_off = (1..MOST_PLACES).find(|place| is_cut_off(*place).is_some());
    let cut_off = cut_off.unwrap();
    let mut waiting = 0;
    for place in 1..50 {
        let stage = is_cut_off(cut_off).unwrap();
        let program = stage.start(Places::ending_at(place));
        goes_until_it_stands_still(&program, || {
            if keeps_people_waiting(&stage, &program) {
                waiting += 1;
                assert!(program.updates.is_pausing(), "place {place}");
            }
        });
    }
    assert!(waiting > 0);
}

/// Somebody saves at this place, if versions are tested then. It says if they got an answer.
fn saves_at(place: usize) -> (Arc<Stage>, Program, Option<bool>) {
    let wishes = [a_wish("steps", &["pupil-1"], &[LOSES_LATE, GOOD], None)];
    let stage = Arc::new(Stage::new(&wishes));
    let answered = Arc::new(Mutex::new(None));
    let (school, says) = (stage.clone(), answered.clone());
    let places = Places::default().watched(Box::new(move |now| {
        let all = run(Ledger::updates(&*school.ledger)).unwrap();
        let is_tested = all.iter().any(|one| one.state == UpdateState::Migrated);
        if now.number == place && is_tested {
            *says.lock().unwrap() = Some(school.saves("pupil-1", "steps", LATE));
        }
    }));
    let program = stage.start(places);
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    assert_eq!(program.ends(), How::Switched, "place {place}");
    assert!(stage.check(&program), "place {place}");
    let answered = *answered.lock().unwrap();
    (stage, program, answered)
}

/// The first new version can't read it. So whoever is moved was tested with it, in the last copy, wherever in the tests
/// they saved it. Only what comes after the last look is in no test, and that is one place.
#[test]
fn a_save_at_each_place_of_the_tests_is_tested_before_anybody_moves() {
    let (mut tested, mut refused, mut too_late) = (vec![], 0, vec![]);
    for place in 1..MOST_PLACES {
        let (stage, program, answered) = saves_at(place);
        if program.places.passed() < place {
            break;
        }
        match answered {
            None => continue,
            Some(false) => refused += 1,
            Some(true) => {
                assert!(stage.has("pupil-1", "steps", LATE), "place {place}");
                let copies = stage.in_the_copies("pupil-1");
                let is_in_the_last = copies.last().unwrap().iter().any(|key| key == LATE);
                if is_in_the_last {
                    tested.push(place);
                } else {
                    too_late.push(place);
                }
            }
        }
        assert_eq!(stage.uses("pupil-1"), "steps, new", "place {place}");
    }
    eprintln!("tested {tested:?}, refused {refused}, too late {too_late:?}");
    assert_eq!(refused, 0, "no copy is taken before somebody saves");
    assert!(tested.len() > 20, "{tested:?}");
    assert_eq!(too_late, [tested.last().unwrap() + 1]);
}
