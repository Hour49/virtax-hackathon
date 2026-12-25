//! The program ends at every place, and again during the repair.

use crate::outside::until_it_ends;
use crate::stage::{
    BREAKS_APP, BROKEN, GOOD, NEW, NOT_NOW, Now, Program, Stage, UNANSWERED, Wish, a_wish, id,
};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::Places;
use yours_testkit::run;

const SCHOOL: [Wish; 3] = [
    a_wish("top", &["pupil-1"], &[BROKEN, GOOD], Some(Unsafe)),
    Wish {
        parent: "top",
        ..a_wish("child", &["pupil-2"], &[GOOD], None)
    },
    // Its last try makes another build than the first one: each build has only three rounds of tests, and an end can use
    // one up.
    a_wish(
        "lost",
        &["pupil-3"],
        &[BROKEN, UNANSWERED, BREAKS_APP],
        Some(Unsafe),
    ),
];
const THREADS: usize = 6;

/// `None`: the program ended before the update was in the ledger. Otherwise, was it switched?
fn is_as_it_should_be(stage: &Stage, program: &Program) -> Option<bool> {
    let updates = run(yours_core::ports::ledger::Ledger::updates(&*stage.ledger)).unwrap();
    if updates.is_empty() {
        stage.nothing_is_left();
        return None;
    }
    let switched = stage.check(program);
    let now = ["pupil-1", "pupil-2", "pupil-3"].map(|name| stage.uses(name));
    let expected = if switched {
        ["top, new", "child, new", "main"]
    } else {
        ["top, old", "child, old", "lost, old"]
    };
    assert_eq!(now, expected);
    for wish in SCHOOL {
        assert!(stage.has(wish.people[0], wish.id, "kept"), "a save is lost");
    }
    if switched {
        // A try whose order came again counts once, and each of them has its reason. The second one got no answer.
        let row = &stage.record().versions[&id("lost")];
        let tries: Vec<_> = row.failures.keys().collect();
        assert_eq!(tries, [&1, &2, &3], "{row:?}");
    }
    Some(switched)
}

/// A program that begins the update and ends at this place. `false`: it came to the end before.
pub fn first(stage: &Stage, place: usize) -> bool {
    let program = stage.start(Places::ending_at(place));
    until_it_ends(async {
        if program.updates.recover().await.is_ok() {
            let _ = program.updates.begin(&release(NEW)).await;
        }
    });
    program.goes_as_far_as_it_can();
    program.places.passed() >= place
}

/// Every place in one thread or another. Each answers for its own ones.
pub fn at_every_place(check: impl Fn(usize) -> bool + Sync) {
    std::thread::scope(|threads| {
        for start in 1..=THREADS {
            let check = &check;
            threads.spawn(move || {
                let mut places = (start..).step_by(THREADS);
                while places.next().is_some_and(check) {}
            });
        }
    });
}

#[test]
fn an_end_at_any_place_leaves_the_old_state_or_the_new_one() {
    let ends = std::sync::Mutex::new([0, 0, 0]);
    at_every_place(|place| {
        let stage = Stage::new(&SCHOOL);
        let is_there = first(&stage, place);
        if is_there {
            let program = stage.repair();
            let which = match is_as_it_should_be(&stage, &program) {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            ends.lock().unwrap()[which] += 1;
        }
        is_there
    });
    let [none, old, new] = *ends.lock().unwrap();
    eprintln!("{none} times no update, {old} times the old release, {new} times the new one");
    assert!(none > 0 && old > 0 && new > old, "{none}, {old}, {new}");
}

/// The first end is at every seventh place, and the second one at a few places of the repair after it.
#[test]
fn a_second_end_during_the_repair_changes_nothing_about_that() {
    let ends = std::sync::atomic::AtomicUsize::new(0);
    at_every_place(|number| {
        let place = number * 7;
        for second in [1, 2, 3, 5, 8, 13, 40] {
            let stage = Stage::new(&SCHOOL);
            if !first(&stage, place) {
                return false;
            }
            let program = stage.start(Places::ending_at(second));
            until_it_ends(program.updates.recover());
            program.goes_as_far_as_it_can();
            let program = stage.repair();
            is_as_it_should_be(&stage, &program);
            ends.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        true
    });
    assert!(ends.into_inner() > 100, "the update ended too early");
}

/// The machines of half a test world are there, and nobody could write their names down.
#[test]
fn half_a_test_world_is_removed_after_a_restart() {
    for number in 0..12 {
        let stage = Stage::new(&SCHOOL[..1]);
        let program = stage.program();
        stage.begins(&program);
        let mut made = 0;
        // Let some pieces go by, so that the crash hits worlds of different kinds.
        while made < number && run(program.updates.go_on()) == Now::GoOn {
            made += 1;
        }
        stage
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::Crash);
        program.goes_as_far_as_it_can();
        drop(program);
        if stage.fleet.faults.left() > 0 {
            // No world was made any more.
            return;
        }
        let program = stage.repair();
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "top, new");
    }
    panic!("the update has no end");
}

/// One of the versions can never be built, so the plain new app is built and tested between its goes. The
/// program ends at every place of that too.
#[test]
fn an_end_during_the_look_at_the_new_app_leaves_nothing() {
    let ends = std::sync::atomic::AtomicUsize::new(0);
    at_every_place(|place| {
        let stage = Stage::new(&[
            a_wish("hides", &["pupil-1"], &[NOT_NOW], Some(Safe)),
            a_wish("good", &["pupil-2"], &[GOOD], None),
        ]);
        let program = stage.start(Places::ending_at(place));
        until_it_ends(async {
            if program.updates.recover().await.is_ok() {
                let _ = program.updates.begin(&release(NEW)).await;
            }
        });
        let mut pieces = 0..50;
        while let Some(Now::GoOn | Now::NotNow { .. }) = until_it_ends(program.updates.go_on()) {
            if program.places.passed() >= place {
                break;
            }
            assert!(pieces.next().is_some(), "it never comes to an end");
        }
        if program.places.passed() < place {
            return false;
        }
        drop(program);
        let updates = run(yours_core::ports::ledger::Ledger::updates(&*stage.ledger)).unwrap();
        let program = stage.program_after_a_crash();
        program.goes_on_after_each_pause();
        if updates.is_empty() {
            stage.nothing_is_left();
            return true;
        }
        let expected = if stage.check(&program) {
            ["hides, old", "good, new"]
        } else {
            ["hides, old", "good, old"]
        };
        let now = ["pupil-1", "pupil-2"].map(|name| stage.uses(name));
        assert_eq!(now, expected, "place {place}");
        ends.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        true
    });
    assert!(ends.into_inner() > 100, "the update ended too early");
}
