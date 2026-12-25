//! What the worlds side by side leave to people, and what they don't do twice.

use crate::stage::{ALL_WORLDS, Ends, OF_A_WORLD, OLD_CHECKS, Stage, Waits, What};
use crate::turnstile::Turnstile;
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::formats::check::FailureReason;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::build::{person, school_time, version};
use yours_testkit::places::Places;
use yours_testkit::run;

/// The world that was made first goes to its end, and then the next one.
fn first_world(stage: &Stage, waiting: &[Waits]) -> usize {
    let worlds = waiting.iter().map(|one| stage.world_of(&one.machine));
    let first = worlds.enumerate().min_by(|(_, a), (_, b)| a.cmp(b));
    first.unwrap().0
}

/// The most worlds at the same time. `looks` is called with their number each time that all of them wait.
fn most_worlds(stage: &Stage, mut looks: impl FnMut(usize)) -> usize {
    let mut most = 0;
    let ended = stage.test_held(Places::default(), |waiting| {
        most = most.max(stage.worlds());
        looks(stage.worlds());
        first_world(stage, waiting)
    });
    assert_eq!(ended.unwrap(), Ok(Some(Safe)));
    assert_eq!(stage.worlds(), 0);
    let did = stage.did();
    let tested: BTreeSet<_> = did.iter().map(|did| &did.world).collect();
    assert_eq!(tested.len(), ALL_WORLDS, "safe, and not all were tested");
    most
}

fn free_apps(stage: &Stage) -> u64 {
    let room = run(stage.fleet.free_room()).unwrap();
    room.bytes / room.app_bytes
}

/// Three worlds would fit beside the one app that is always kept free, but not beside one more.
fn room_for_three_worlds() -> Stage {
    Stage::new(|plan| plan.room = 3 * OF_A_WORLD + 1)
}

#[test]
fn an_app_that_sleeps_keeps_its_room() {
    assert_eq!(most_worlds(&room_for_three_worlds(), |_| {}), 3);
    let stage = room_for_three_worlds();
    stage.moves("pupil-1");
    stage.everybody_sleeps();
    assert_eq!(most_worlds(&stage, |_| {}), 2);
}

/// Somebody who tries a version has not opened it yet. When the time of the trial is over, nobody can open it.
#[test]
fn an_app_that_somebody_tries_keeps_its_room() {
    for (until, worlds) in [(1, 2), (0, 3)] {
        let stage = room_for_three_worlds();
        let trial = AccessChange::StartTrial {
            version: version("steps"),
            until: school_time().plus(until),
            copies: None,
        };
        let id = person("pupil-1");
        let began = yours_core::time::Time::from_seconds(school_time().seconds() - 9).unwrap();
        let live = &stage.live;
        run(live.change_access(&World::Live, &id, &trial, began)).unwrap();
        assert_eq!(most_worlds(&stage, |_| {}), worlds, "until {until}");
    }
}

/// How many worlds were made so far, also those that are gone.
fn made(stage: &Stage) -> usize {
    let rows = run(stage.ledger.open_again().machines()).unwrap();
    let worlds = rows.into_iter().map(|row| row.world);
    let worlds: BTreeSet<_> = worlds.filter(|world| *world != World::Live).collect();
    worlds.len()
}

/// Somebody takes the last free place while the worlds are there. The next world waits until there is a free
/// place again for whoever comes next.
#[test]
fn no_world_follows_that_would_take_the_last_place() {
    let stage = room_for_three_worlds();
    let mut came = false;
    let mut followed = 0;
    most_worlds(&stage, |worlds| {
        if worlds == 3 && !came {
            came = true;
            stage.moves("pupil-1");
        } else if made(&stage) > 3 && worlds > 1 {
            followed += 1;
            assert!(free_apps(&stage) > 0, "{worlds} worlds took the last place");
        }
    });
    assert!(followed > 0, "no world followed beside another one");
}

/// So many people came that no world has room beside a free place any more. The worlds that are missing are
/// still tested, one after the other.
#[test]
fn when_people_took_the_room_the_other_worlds_come_alone() {
    let stage = Stage::new(|plan| plan.room = 2 * OF_A_WORLD + 1);
    let mut came = (false, false);
    let mut later = 0;
    let most = most_worlds(&stage, |worlds| {
        if worlds == 2 && !came.0 {
            came.0 = true;
            stage.moves("pupil-1");
        } else if worlds == 1 && !came.1 {
            came.1 = true;
            for who in ["pupil-2", "pupil-3", "pupil-4"] {
                stage.moves(who);
            }
        } else if came.1 {
            later = later.max(worlds);
        }
    });
    assert_eq!((most, came, later), (2, (true, true), 1));
}

/// A clear answer needs no second round, and what can't change it any more is not done.
#[test]
fn after_a_clear_answer_the_other_worlds_stop() {
    let own = OLD_CHECKS[0];
    let fails = Ends::Fails(FailureReason::ExpectationFailed);
    let stage = Stage::new(|plan| plan.ends = vec![(0, own, fails)]);
    let ended = stage.test_held(Places::default(), |waiting| first_world(&stage, waiting));
    assert_eq!(ended.unwrap(), Ok(Some(Unsafe)));
    assert_eq!(stage.worlds(), 0);
    let made = stage
        .calls()
        .into_iter()
        .filter(|call| call == "copy_world");
    assert_eq!(made.count(), ALL_WORLDS, "nothing is asked again");
    let did = stage.did();
    let checks = did
        .iter()
        .filter(|did| matches!(did.what, What::Check { .. }));
    assert_eq!(checks.count(), 1);
}

/// They all begin with the same data.
#[test]
fn only_one_world_looks_at_what_stood_there_before() {
    let stage = Stage::new(|_| {});
    assert_eq!(stage.answer(), Ok(Some(Safe)));
    let did = stage.did();
    let worlds: BTreeSet<_> = did.iter().map(|did| &did.world).collect();
    let looks_first = worlds.iter().filter(|world| {
        let first = did.iter().find(|did| did.world == ***world).unwrap();
        matches!(first.what, What::Look { .. })
    });
    assert_eq!(looks_first.count(), 1);
}

/// The fleet does not count a world before it is ready. So whoever begins the next one has to count those that are
/// still being made, or the worlds take the room that is kept for people.
#[test]
fn a_world_that_is_still_being_made_has_its_room() {
    let slow = Arc::new(Turnstile::default());
    let mut stage = room_for_three_worlds();
    stage.slow_worlds = Some(slow.clone());
    let (mut most, mut beside) = (0, 0);
    most_worlds(&stage, |ready| {
        let making = slow.waiting().len();
        most = most.max(ready + making);
        beside = beside.max(making);
    });
    assert!(beside > 0, "none was being made beside another one");
    assert_eq!(most, 3);
}
