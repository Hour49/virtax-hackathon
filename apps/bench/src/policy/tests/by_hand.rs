use super::{Bill, Choice, bill, check, clicks, costs, world};
use crate::policy::{ReplayError, Verdict, compare, replay};
use std::time::Duration;

/// Idle for 480 seconds: a little longer than the rule keeps a fork, so it sleeps and is woken at once.
#[test]
fn somebody_who_comes_back_just_after_the_fork_fell_asleep() {
    let clicks = clicks(480, &[(0, 0, "ana"), (480, 480, "ana")]);
    check(
        &clicks,
        &world(9),
        [
            (Choice::AlwaysKeep, bill(480, 0, 0, 1)),
            (Choice::AlwaysDelete, bill(0, 0, 0, 2)),
            (Choice::Guesses, bill(480, 0, 0, 1)),
            // 379 seconds are over at the pass at 420.
            (Choice::Rule, bill(420, 60, 1, 1)),
            // Asleep from the first second: 5.12 x 480 + 6,881.28 is less than 23.28 x 480.
            (Choice::BestPossible, bill(0, 480, 1, 1)),
        ],
    );
    let comparison = compare(&clicks, &world(9)).unwrap();
    let loses = Verdict::DoesNotBeat(vec![Choice::AlwaysKeep]);
    assert_eq!(comparison.verdict, loses);
}

#[test]
fn somebody_who_never_comes_back() {
    let clicks = clicks(3600, &[(0, 0, "ana")]);
    check(
        &clicks,
        &world(9),
        [
            (Choice::AlwaysKeep, bill(3600, 0, 0, 1)),
            (Choice::AlwaysDelete, bill(0, 0, 0, 1)),
            (Choice::Guesses, bill(600, 3000, 0, 1)),
            // 2,184 seconds are over at the pass at 2,220.
            (Choice::Rule, bill(420, 1800, 0, 1)),
            (Choice::BestPossible, bill(0, 0, 0, 1)),
        ],
    );
    let comparison = compare(&clicks, &world(9)).unwrap();
    let loses = Verdict::DoesNotBeat(vec![Choice::AlwaysDelete]);
    assert_eq!(comparison.verdict, loses);
}

/// Many clicks and then a long pause: here a fixed choice is wrong half of the time.
#[test]
fn somebody_who_clicks_often_and_then_leaves() {
    let visits: Vec<_> = (0..=20).map(|n| (n * 30, n * 30, "ana")).collect();
    let clicks = clicks(86_400, &visits);
    check(
        &clicks,
        &world(9),
        [
            (Choice::AlwaysKeep, bill(86_400, 0, 0, 1)),
            (Choice::AlwaysDelete, bill(0, 0, 0, 21)),
            (Choice::Guesses, bill(1200, 85_200, 0, 1)),
            (Choice::Rule, bill(1020, 1800, 0, 1)),
            (Choice::BestPossible, bill(600, 0, 0, 1)),
        ],
    );
    let comparison = compare(&clicks, &world(9)).unwrap();
    assert_eq!(comparison.verdict, Verdict::BeatsBoth);
}

/// The choice is only about idle forks. Not even the one that knows the future may touch another one.
#[test]
fn what_keeps_a_fork_awake_counts_the_same_for_every_choice() {
    let one = clicks(3000, &[(0, 3000, "ana")]);
    let over_each_other = clicks(200, &[(0, 100, "ana"), (50, 50, "ana"), (90, 200, "ana")]);
    for (clicks, seconds) in [(one, 3000), (over_each_other, 200)] {
        check(
            &clicks,
            &world(9),
            Choice::ALL.map(|choice| (choice, bill(seconds, 0, 0, 1))),
        );
        // A draw is no win.
        let nobody = Verdict::DoesNotBeat(vec![Choice::AlwaysKeep, Choice::AlwaysDelete]);
        assert_eq!(compare(&clicks, &world(9)).unwrap().verdict, nobody);
    }
}

/// Ana comes back every 421 seconds, just after her fork fell asleep. After its seventh sleep it is not worth an
/// eighth, so it goes at the next pass and she gets a new one.
///
/// The promise of spec 01 is for one pause. Here all eight pauses are the worst ones and the sleeps add up, so
/// together they cost a little more than twice the best possible: 195,801 against 95,706 MiB x seconds.
#[test]
fn a_fork_that_slept_seven_times_goes_instead_of_sleeping_again() {
    let visits: Vec<_> = (0..=8).map(|n| (n * 421, n * 421, "ana")).collect();
    let clicks = clicks(8 * 421, &visits);
    let rule = replay(&clicks, Choice::Rule, &world(9)).unwrap();
    assert_eq!(rule, bill(3332, 29, 7, 2).with_sleeps(8828));
    let best = replay(&clicks, Choice::BestPossible, &world(9)).unwrap();
    assert_eq!(best, bill(2947, 421, 1, 1).with_sleeps(421));
    assert!(rule.cost(&costs()) > 2 * best.cost(&costs()));
}

/// The same pause of 600 seconds, once before 8,000 seconds of work and once before 10. By itself, asleep is the
/// cheapest: 6,881.28 + 5.12 x 600 = 9,953.28 against 23.28 x 600 = 13,968 awake. But whoever sleeps holds
/// 192/50 MiB more in all the time after it, and in 8,000 seconds that is 30,720.
#[test]
fn the_best_possible_looks_at_the_whole_day() {
    for (works, expected) in [
        (8000, bill(8600, 0, 0, 1)),
        (10, bill(10, 600, 1, 1).with_sleeps(610)),
    ] {
        let ends = 600 + works;
        let clicks = clicks(ends, &[(0, 0, "ana"), (600, ends, "ana")]);
        let best = replay(&clicks, Choice::BestPossible, &world(9));
        assert_eq!(best, Ok(expected), "{works}");
    }
}

/// The time counts from the end of what kept it awake.
#[test]
fn a_fork_is_idle_only_after_the_end() {
    let clicks = clicks(600, &[(0, 100, "ana")]);
    // 100 + 379 seconds are over at the pass at 480.
    let expected = Ok(bill(480, 120, 0, 1));
    assert_eq!(replay(&clicks, Choice::Rule, &world(9)), expected);
}

#[test]
fn two_clicks_in_one_second_need_one_fork() {
    let clicks = clicks(0, &[(0, 0, "ana"), (0, 0, "ana")]);
    check(
        &clicks,
        &world(9),
        Choice::ALL.map(|choice| (choice, bill(0, 0, 0, 1))),
    );
}

/// Ana sleeps for Cleo's place, and Ben for the place that Ana needs again. Ana's fork holds her sleep also after
/// she is back: 10 seconds asleep and 10 awake, and Ben's 10 asleep.
#[test]
fn when_room_is_short_the_fork_that_was_idle_longest_sleeps() {
    let clicks = clicks(
        40,
        &[
            (0, 0, "ana"),
            (10, 10, "ben"),
            (20, 20, "cleo"),
            (30, 30, "ana"),
        ],
    );
    let full = Bill {
        was_full: true,
        ..bill(70, 20, 1, 3).with_sleeps(30)
    };
    check(
        &clicks,
        &world(2),
        [
            (Choice::AlwaysKeep, full),
            (Choice::AlwaysDelete, bill(0, 0, 0, 4)),
            (Choice::Guesses, full),
            (Choice::Rule, full),
            (Choice::BestPossible, bill(30, 0, 0, 3)),
        ],
    );
    assert!(compare(&clicks, &world(2)).unwrap().best_is_out_of_reach);
    assert!(!compare(&clicks, &world(3)).unwrap().best_is_out_of_reach);
}

/// Ana writes a text until second 100. Nobody takes her place, so Ben is turned away, also with a choice that
/// would delete everything that is idle.
#[test]
fn a_fork_with_a_lease_gives_its_place_to_nobody() {
    let clicks = clicks(100, &[(0, 100, "ana"), (50, 50, "ben"), (99, 99, "ben")]);
    let full = Bill {
        turned_away: 2,
        was_full: true,
        ..bill(100, 0, 0, 1)
    };
    for choice in [
        Choice::AlwaysKeep,
        Choice::AlwaysDelete,
        Choice::Guesses,
        Choice::Rule,
    ] {
        assert_eq!(replay(&clicks, choice, &world(1)), Ok(full), "{choice:?}");
    }
}

/// Awake for 10 s and asleep for 100 s, all of it after two sleeps: 22 MiB for 10 s, (64 + 2 x 192)/50 MiB for
/// 110 s, 60 GiB for 112 ms and twice for 294 ms.
#[test]
fn a_bill_has_one_price_for_memory_disk_and_waiting() {
    let mib_ms = |mib: u128, ms: u128| (mib << 20) * ms;
    let expected = mib_ms(22, 10_000)
        + mib_ms(64 + 2 * 192, 110_000) / 50
        + mib_ms(61_440, 112)
        + mib_ms(61_440, 2 * 294);
    let bill = bill(10, 100, 1, 2).with_sleeps(220);
    assert_eq!(bill.waited(&costs()), Duration::from_millis(700));
    assert_eq!(bill.cost(&costs()), expected);
}

#[test]
fn a_world_in_which_nothing_can_happen_is_refused() {
    let clicks = clicks(10, &[(0, 0, "ana")]);
    let mut never = world(1);
    never.pass_every = Duration::ZERO;
    for world in [world(0), never] {
        assert_eq!(
            replay(&clicks, Choice::Rule, &world),
            Err(ReplayError::World)
        );
        assert_eq!(compare(&clicks, &world), Err(ReplayError::World));
    }
}

/// Whoever reads only the output sees that the clicks are made up, and that the rule lost.
#[test]
fn the_output_says_what_speaks_against_us() {
    let loses = clicks(3600, &[(0, 0, "ana")]);
    let text = compare(&loses, &world(9)).unwrap().to_string();
    assert!(text.contains("invented"), "{text}");
    assert!(
        text.contains("The rule does not beat: always delete"),
        "{text}"
    );
    for name in [
        "always keep",
        "always delete",
        "the guesses from before",
        "the rule",
        "best possible",
    ] {
        assert!(text.contains(name), "{name} is missing in: {text}");
    }
    let full = clicks(20, &[(0, 0, "ana"), (10, 10, "ben")]);
    let text = compare(&full, &world(1)).unwrap().to_string();
    assert!(text.contains("out of reach"), "{text}");
}
