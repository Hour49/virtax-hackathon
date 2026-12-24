//! The three invented files. The numbers were worked out by a second program in another language, which shares
//! no code with this one.

use super::{Bill, Choice, bill, check, world};
use crate::policy::clicks::{Clicks, Origin};
use crate::policy::{Verdict, World, compare, replay};

const LONELY_USER: &str = include_str!("../clicks/lonely-user.jsonl");
const SCHOOL_DAY: &str = include_str!("../clicks/school-day.jsonl");
const RUSH: &str = include_str!("../clicks/rush.jsonl");

/// 30 places of 256 MiB in our VM, less four for a database of 1 GiB and one for the main app (infra/README.md).
const PLACES: usize = 25;

fn read(file: &str) -> Clicks {
    let clicks = Clicks::read(file).unwrap();
    assert_eq!(clicks.origin, Origin::Invented);
    clicks
}

/// What a second of waiting is worth is our choice. So everything is also asked with a quarter and four times
/// of it.
fn prices() -> [World; 3] {
    let normal = world(PLACES);
    let (mut low, mut high) = (normal, normal);
    low.costs.waiting_bytes /= 4;
    high.costs.waiting_bytes *= 4;
    [low, normal, high]
}

#[test]
fn a_lonely_user() {
    let clicks = read(LONELY_USER);
    check(
        &clicks,
        &world(PLACES),
        [
            (Choice::AlwaysKeep, bill(58_200, 0, 0, 1)),
            (Choice::AlwaysDelete, bill(600, 0, 0, 13)),
            (Choice::Guesses, bill(3180, 55_020, 2, 1)),
            (Choice::Rule, bill(2580, 5400, 0, 3)),
            (Choice::BestPossible, bill(1295, 0, 0, 3)),
        ],
    );
}

#[test]
fn a_school_day() {
    let clicks = read(SCHOOL_DAY);
    check(
        &clicks,
        &world(PLACES),
        [
            (Choice::AlwaysKeep, bill(1_359_780, 0, 0, 24)),
            (Choice::AlwaysDelete, bill(3840, 0, 0, 1476)),
            (Choice::Guesses, bill(301_090, 1_058_690, 86, 24)),
            (Choice::Rule, bill(276_321, 145_569, 93, 60)),
            (Choice::BestPossible, bill(206_323, 82_855, 100, 60)),
        ],
    );
}

#[test]
fn a_rush_of_more_people_than_places() {
    let clicks = read(RUSH);
    let full = |awake_seconds, asleep_seconds| Bill {
        was_full: true,
        ..bill(awake_seconds, asleep_seconds, 0, 40)
    };
    check(
        &clicks,
        &world(PLACES),
        [
            (Choice::AlwaysKeep, full(178_679, 105_881)),
            (Choice::AlwaysDelete, bill(0, 0, 0, 120)),
            (Choice::Guesses, full(18_419, 266_141)),
            (Choice::Rule, full(13_619, 76_481)),
            (Choice::BestPossible, bill(1600, 0, 0, 40)),
        ],
    );
}

/// The replay must be able to say that our rule is worse. With a waited second at four times its price, the
/// guesses from before cost less than the rule in the rush: 4,549 against 4,974 GiB x seconds.
#[test]
fn the_rule_is_not_better_everywhere() {
    let clicks = read(RUSH);
    let [_, _, high] = prices();
    let cost = |choice| replay(&clicks, choice, &high).unwrap().cost(&high.costs);
    assert!(cost(Choice::Guesses) < cost(Choice::Rule));
}

#[test]
fn nothing_beats_the_best_possible() {
    for file in [LONELY_USER, SCHOOL_DAY, RUSH] {
        let clicks = read(file);
        for world in prices() {
            let cost = |choice| replay(&clicks, choice, &world).unwrap().cost(&world.costs);
            let best = cost(Choice::BestPossible);
            assert!(best > 0);
            for choice in Choice::ALL {
                assert!(best <= cost(choice), "{choice:?} in {}", clicks.about);
            }
        }
    }
}

/// The promise of spec 01, on whole files. It counts only while room is not short. The regular work comes once
/// in a minute, so each pause can cost up to a minute more, awake and once more asleep.
#[test]
fn the_rule_costs_at_most_twice_the_best_possible() {
    for file in [LONELY_USER, SCHOOL_DAY, RUSH] {
        let clicks = read(file);
        for mut world in prices() {
            world.places = 100;
            let bill = |choice| replay(&clicks, choice, &world).unwrap();
            let rule = bill(Choice::Rule);
            assert!(!rule.was_full);
            let late = Bill {
                awake_seconds: 61 * clicks.visits.len() as u64,
                asleep_seconds: 61 * clicks.visits.len() as u64,
                ..Bill::default()
            };
            let best = bill(Choice::BestPossible).cost(&world.costs);
            let most = 2 * best + late.cost(&world.costs);
            assert!(rule.cost(&world.costs) <= most, "{}", clicks.about);
        }
    }
}

/// The verdict follows from the bills, and a draw is no win.
#[test]
fn the_verdict_is_what_the_bills_say() {
    for file in [LONELY_USER, SCHOOL_DAY, RUSH] {
        let clicks = read(file);
        for world in prices() {
            let comparison = compare(&clicks, &world).unwrap();
            let cost = |choice| replay(&clicks, choice, &world).unwrap().cost(&world.costs);
            let mut not_beaten = vec![Choice::AlwaysKeep, Choice::AlwaysDelete];
            not_beaten.retain(|fixed| cost(*fixed) <= cost(Choice::Rule));
            let verdict = match not_beaten.is_empty() {
                true => Verdict::BeatsBoth,
                false => Verdict::DoesNotBeat(not_beaten),
            };
            assert_eq!(comparison.verdict, verdict, "{}", clicks.about);
            assert_eq!(comparison.bills.len(), Choice::ALL.len());
            for ((choice, bill), expected) in comparison.bills.iter().zip(Choice::ALL) {
                assert_eq!(*choice, expected);
                assert_eq!(*bill, replay(&clicks, *choice, &world).unwrap());
            }
        }
    }
}
