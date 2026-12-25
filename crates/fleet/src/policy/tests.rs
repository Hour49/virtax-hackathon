use super::*;
use crate::machines::Settings;

const MIB: u64 = 1 << 20;

/// Not the default, so that a new measurement changes no test of the arithmetic. This fork holds nothing on disk
/// before its first sleep.
fn costs(memory_mib: u64, stored_mib: u64) -> Costs {
    Costs {
        memory_bytes: memory_mib * MIB,
        disk_bytes: 0,
        sleep_bytes: stored_mib * MIB,
        disk_per_memory: 50,
        wake: Duration::from_millis(112),
        start: Duration::from_millis(294),
        waiting_bytes: 60 << 30,
    }
}

/// 22 MiB of memory, 64 on disk, and 192 more for each sleep.
fn that_grow() -> Costs {
    Costs {
        disk_bytes: 64 * MIB,
        ..costs(22, 192)
    }
}

/// For a fork that has never slept.
fn seconds(costs: Costs) -> (u64, u64) {
    seconds_after(costs, 0)
}

fn seconds_after(costs: Costs, sleeps: u32) -> (u64, u64) {
    let times = costs.times(sleeps);
    (times.sleep_after.as_secs(), times.remove_after.as_secs())
}

fn at(seconds: u64) -> Time {
    Time::from_seconds(seconds).unwrap()
}

fn awake(last_used: u64) -> Fork {
    Fork {
        is_awake: true,
        open_leases: 0,
        last_used: at(last_used),
        sleeps: 0,
    }
}

const TIMES: Times = Times {
    sleep_after: Duration::from_secs(100),
    remove_after: Duration::from_secs(1000),
};

/// Worked out by hand in spec 01, "What the numbers give". In MiB and seconds: a wake costs 61,440 x 0.112 =
/// 6,881.28 and a new fork 61,440 x 0.294 = 18,063.36.
#[test]
fn a_fork_is_kept_until_its_memory_has_cost_as_much_as_bringing_it_back() {
    for (memory, stored, answer) in [
        // 6,881.28 / (22 - 256/50) = 407.7, and (18,063.36 - 6,881.28) / (256/50) = 2,184.
        (22, 256, (408, 2184)),
        // 6,881.28 / (22 - 22/50) = 319.2, and 11,182.08 / (22/50) = 25,413.8.
        (22, 22, (320, 25_414)),
        (8, 8, (878, 69_888)),
    ] {
        assert_eq!(seconds(costs(memory, stored)), answer, "{memory} {stored}");
    }
}

#[test]
fn a_fork_that_is_too_dear_asleep_is_removed_without_sleeping() {
    // Asleep would pay from 6,881.28 / (8 - 5.12) = 2,390 s on, but gone is cheaper than asleep from 2,184 s on.
    // So only gone counts: 18,063.36 / 8 = 2,257.9.
    assert_eq!(seconds(costs(8, 256)), (2258, 2258));
    // The disk costs more than the memory: 18,063.36 / 2 = 9,031.7.
    assert_eq!(seconds(costs(2, 256)), (9032, 9032));
    let mut slow_to_wake = costs(22, 256);
    slow_to_wake.wake = slow_to_wake.start;
    // 18,063.36 / 22 = 821.1.
    assert_eq!(seconds(slow_to_wake), (822, 822));
    slow_to_wake.wake = Duration::from_secs(9);
    assert_eq!(seconds(slow_to_wake), (822, 822));
}

/// Worked out by hand in spec 01, "Each sleep makes the next one dearer". Between awake and asleep there is always
/// the same difference, 22 - 192/50 = 18.16 MiB, so sleeping begins to pay after 6,881.28 / 18.16 = 378.9 s.
/// Asleep it holds 64 + 192 x (sleeps + 1) MiB on disk, so gone is cheaper than asleep sooner each time.
#[test]
fn each_sleep_makes_the_next_one_dearer() {
    for (sleeps, answer) in [
        // 11,182.08 / (256/50) = 2,184.
        (0, (379, 2184)),
        // 11,182.08 / (448/50) = 1,248.
        (1, (379, 1248)),
        (2, (379, 874)),
        (3, (379, 672)),
        (4, (379, 546)),
        (5, (379, 460)),
        (6, (379, 398)),
        // 11,182.08 / (1,600/50) = 349.4 is before 378.9. So it never sleeps again, and what counts is
        // 18,063.36 / (22 + 1,408/50) = 360.1.
        (7, (361, 361)),
        (8, (335, 335)),
        (9, (313, 313)),
        (10, (293, 293)),
    ] {
        assert_eq!(
            seconds_after(that_grow(), sleeps),
            answer,
            "{sleeps} sleeps"
        );
        let is_worth_it = that_grow().is_worth_a_sleep(sleeps);
        assert_eq!(is_worth_it, sleeps < 7, "{sleeps} sleeps");
    }
}

/// Somebody comes back ten times, each time just after the fork fell asleep.
#[test]
fn a_fork_that_would_sleep_ten_times_is_removed_instead() {
    let costs = that_grow();
    let mut fork = awake(0);
    let mut did = Vec::new();
    for _ in 0..10 {
        let when = (0..).find_map(|idle| {
            let what = next(&fork, fork.last_used.plus(idle), costs.times_of(&fork));
            (what != Next::Keep).then_some((what, idle))
        });
        let (what, idle) = when.unwrap();
        did.push((what, idle));
        fork = match what {
            Next::Sleep => Fork {
                sleeps: fork.sleeps + 1,
                ..awake(0)
            },
            // The next one is new.
            Next::Remove | Next::Keep => awake(0),
        };
    }
    let mut expected = [(Next::Sleep, 379); 10];
    expected[7] = (Next::Remove, 361);
    assert_eq!(did, expected);
}

/// The count has the sleep in it that the fork is in now.
#[test]
fn a_sleeping_fork_goes_sooner_the_more_often_it_slept() {
    for (sleeps, gone_after) in [
        (1, 2184),
        (2, 1248),
        (7, 398),
        // Only somebody else can have put it to sleep. 11,182.08 / (1,984/50) = 281.8.
        (10, 282),
        // A row that never counted its sleep.
        (0, 2184),
    ] {
        let fork = Fork {
            is_awake: false,
            sleeps,
            ..awake(0)
        };
        let times = that_grow().times_of(&fork);
        assert_eq!(
            next(&fork, at(gone_after - 1), times),
            Next::Keep,
            "{sleeps}"
        );
        assert_eq!(next(&fork, at(gone_after), times), Next::Remove, "{sleeps}");
    }
}

/// One busy run on virtax looked like this for two of three forks.
#[test]
fn if_waking_is_not_faster_than_a_new_fork_nobody_is_put_to_sleep() {
    for wake in [294, 500] {
        let slow = Costs {
            wake: Duration::from_millis(wake),
            ..that_grow()
        };
        assert!(!slow.is_worth_a_sleep(0), "{wake} ms");
        assert_eq!(seconds(slow), (776, 776), "{wake} ms");
    }
}

#[test]
fn what_costs_nothing_is_kept_for_ever_and_nothing_overflows() {
    let for_ever = |time: Duration| time.as_secs() > 100 * 365 * 86_400;
    let free_disk = costs(22, 0).times(0);
    assert_eq!(free_disk.sleep_after, Duration::from_secs(313));
    assert!(for_ever(free_disk.remove_after));
    let free = costs(0, 0).times(0);
    assert!(for_ever(free.sleep_after) && for_ever(free.remove_after));
    let most = Costs {
        memory_bytes: u64::MAX,
        disk_bytes: u64::MAX,
        sleep_bytes: u64::MAX,
        disk_per_memory: u32::MAX,
        wake: Duration::MAX,
        start: Duration::MAX,
        waiting_bytes: u64::MAX,
    };
    for sleeps in [0, 1, u32::MAX] {
        let times = most.times(sleeps);
        assert!(times.sleep_after <= times.remove_after);
    }
    let free_to_wait = Costs {
        waiting_bytes: 0,
        ..costs(22, 256)
    };
    assert_eq!(seconds(free_to_wait), (0, 0));
}

/// The promise of the rule, for one pause: whenever the next visit comes, it has cost at most twice as much as the
/// best that somebody could do in this pause who knew the time of that visit. Rounding up to whole seconds adds one
/// second of memory. That a sleep also makes later pauses dearer is not in it (spec 01).
#[test]
fn in_one_pause_the_rule_never_costs_more_than_twice_the_best_choice() {
    let never_slept = [costs(22, 256), costs(22, 22), costs(8, 256), costs(8, 8)];
    let grows = [0, 1, 3, 6, 7, 8, 20].map(|sleeps| (that_grow(), sleeps));
    for (costs, sleeps) in never_slept.map(|costs| (costs, 0)).into_iter().chain(grows) {
        let millis = |time: Duration| time.as_millis();
        let on_disk =
            |sleeps| u128::from(costs.stored(sleeps)) * 1000 / u128::from(costs.disk_per_memory);
        let awake = u128::from(costs.memory_bytes) * 1000 + on_disk(sleeps);
        let asleep = on_disk(sleeps + 1);
        let wake = u128::from(costs.waiting_bytes) * millis(costs.wake);
        let start = u128::from(costs.waiting_bytes) * millis(costs.start);
        let (sleep_after, remove_after) = seconds_after(costs, sleeps);
        let (sleep_after, remove_after) = (u128::from(sleep_after), u128::from(remove_after));
        for gap in (0..200_000).step_by(7) {
            let best = (awake * gap).min(asleep * gap + wake).min(start);
            let held = awake * gap.min(sleep_after)
                + asleep * gap.min(remove_after).saturating_sub(sleep_after);
            let back = match gap {
                _ if gap >= remove_after => start,
                _ if gap >= sleep_after => wake,
                _ => 0,
            };
            assert!(
                held + back <= 2 * best + awake + asleep,
                "{costs:?} after {sleeps} sleeps and {gap} s"
            );
        }
    }
}

#[test]
fn an_idle_fork_sleeps_and_goes_at_its_times() {
    for (idle, is_awake, answer) in [
        (0, true, Next::Keep),
        (99, true, Next::Keep),
        (100, true, Next::Sleep),
        (999, true, Next::Sleep),
        (1000, true, Next::Remove),
        (99, false, Next::Keep),
        (100, false, Next::Keep),
        (999, false, Next::Keep),
        (1000, false, Next::Remove),
    ] {
        let fork = Fork {
            is_awake,
            ..awake(5000)
        };
        assert_eq!(
            next(&fork, at(5000 + idle), TIMES),
            answer,
            "{idle} {is_awake}"
        );
    }
}

#[test]
fn without_a_time_to_sleep_a_fork_goes_at_once() {
    let times = Times {
        sleep_after: TIMES.remove_after,
        ..TIMES
    };
    assert_eq!(next(&awake(0), at(999), times), Next::Keep);
    assert_eq!(next(&awake(0), at(1000), times), Next::Remove);
}

/// Each line is also asked without the lease, so the lease is the only reason.
#[test]
fn a_fork_with_a_lease_is_never_touched() {
    for (idle, without) in [(100, Next::Sleep), (1000, Next::Remove)] {
        for open_leases in [1, 2] {
            let held = Fork {
                open_leases,
                ..awake(0)
            };
            assert_eq!(next(&held, at(idle), TIMES), Next::Keep);
        }
        assert_eq!(next(&awake(0), at(idle), TIMES), without);
    }
}

/// A clock that went back says nothing about how long a fork was idle.
#[test]
fn a_clock_that_went_back_puts_nobody_to_sleep() {
    assert_eq!(next(&awake(5000), at(0), TIMES), Next::Keep);
    assert_eq!(next(&awake(5000), at(5100), TIMES), Next::Sleep);
}

#[test]
fn the_fork_that_was_idle_longest_makes_room_first() {
    let with_a_lease = Fork {
        open_leases: 1,
        ..awake(1)
    };
    let asleep = Fork {
        is_awake: false,
        ..awake(2)
    };
    let forks = vec![
        ("d", awake(30)),
        ("a lease", with_a_lease),
        ("c", awake(20)),
        ("asleep", asleep),
        ("b", awake(20)),
        ("a", awake(40)),
    ];
    assert_eq!(sleep_first(forks), ["b", "c", "d", "a"]);
}

/// The fleet has no costs of its own next to the rule.
#[test]
fn the_fleet_starts_with_the_costs_of_the_rule() {
    assert_eq!(Settings::default().costs, Costs::default());
    assert_ne!(
        seconds(Costs::default()),
        (600, 86_400),
        "the guesses from before the rule"
    );
}
