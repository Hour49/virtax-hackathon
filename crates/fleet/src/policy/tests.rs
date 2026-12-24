use super::*;
use crate::machines::Settings;

const MIB: u64 = 1 << 20;

/// Not the default, so that a new measurement changes no test of the arithmetic.
fn costs(memory_mib: u64, stored_mib: u64) -> Costs {
    Costs {
        memory_bytes: memory_mib * MIB,
        stored_bytes: stored_mib * MIB,
        disk_per_memory: 50,
        wake: Duration::from_millis(112),
        start: Duration::from_millis(294),
        waiting_bytes: 60 << 30,
    }
}

fn seconds(costs: Costs) -> (u64, u64) {
    let times = costs.times();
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

#[test]
fn what_costs_nothing_is_kept_for_ever_and_nothing_overflows() {
    let for_ever = |time: Duration| time.as_secs() > 100 * 365 * 86_400;
    let free_disk = costs(22, 0).times();
    assert_eq!(free_disk.sleep_after, Duration::from_secs(313));
    assert!(for_ever(free_disk.remove_after));
    let free = costs(0, 0).times();
    assert!(for_ever(free.sleep_after) && for_ever(free.remove_after));
    let most = Costs {
        memory_bytes: u64::MAX,
        stored_bytes: u64::MAX,
        disk_per_memory: u32::MAX,
        wake: Duration::MAX,
        start: Duration::MAX,
        waiting_bytes: u64::MAX,
    };
    assert!(most.times().sleep_after <= most.times().remove_after);
    let free_to_wait = Costs {
        waiting_bytes: 0,
        ..costs(22, 256)
    };
    assert_eq!(seconds(free_to_wait), (0, 0));
}

/// The promise of the rule: whenever the next visit comes, it has cost at most twice as much as the best that
/// somebody could do who knew the time of that visit. Rounding up to whole seconds adds one second of memory.
#[test]
fn the_rule_never_costs_more_than_twice_the_best_choice() {
    for costs in [costs(22, 256), costs(22, 22), costs(8, 256), costs(8, 8)] {
        let millis = |time: Duration| time.as_millis();
        let awake = u128::from(costs.memory_bytes) * 1000;
        let asleep = u128::from(costs.stored_bytes) * 1000 / u128::from(costs.disk_per_memory);
        let wake = u128::from(costs.waiting_bytes) * millis(costs.wake);
        let start = u128::from(costs.waiting_bytes) * millis(costs.start);
        let (sleep_after, remove_after) = seconds(costs);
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
                "{costs:?} after {gap} s"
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

/// The fleet has no times of its own next to the rule.
#[test]
fn the_fleet_starts_with_the_times_of_the_rule() {
    let (settings, times) = (Settings::default(), Costs::default().times());
    assert_eq!(settings.sleep_after, times.sleep_after);
    assert_eq!(settings.remove_after, times.remove_after);
    assert_ne!(
        seconds(Costs::default()),
        (600, 86_400),
        "the guesses from before the rule"
    );
}
