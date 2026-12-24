//! Which wishes can be named, what is run, and what the runs show.

use crate::stage::{ALL_STATES, build_of, named, wish_of};
use std::collections::BTreeMap;
use yours_core::ids::PersonId;
use yours_core::sharing::{NamedWish, Outcome};
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_sharing::alike::{Alike, MOST_WISHES, NotNamed, ROUNDS, Run, alike, name_wishes, runs};
use yours_testkit::build::{family, person, release, version, wish};

fn three() -> Vec<VersionRecord> {
    vec![
        wish_of("steps", "ana"),
        wish_of("plan", "ben"),
        wish_of("list", "cleo"),
    ]
}

fn name_by(by: &str, wishes: &[VersionRecord]) -> Result<Vec<NamedWish>, NotNamed> {
    let owners: [PersonId; 2] = [person("olga"), person("ana")];
    name_wishes(&person(by), &owners, wishes, &release("release-1"))
}

#[test]
fn the_owner_names_wishes_by_hand_and_their_order_stays() {
    let mut wishes = three();
    wishes.reverse();
    let expected: Vec<_> = wishes.iter().map(named).collect();
    assert_eq!(name_by("olga", &wishes), Ok(expected.clone()));
    assert_eq!(expected[0].build, build_of(&wishes[0]));
    // It approves nothing, so the owner's own wish can be one of them.
    assert_eq!(name_by("ana", &wishes), Ok(expected));
    // `Live` is as good as `Accepted`.
    wishes[1].state = WishState::Live;
    assert!(name_by("olga", &wishes).is_ok());
}

#[test]
fn only_an_owner_names_wishes() {
    assert_eq!(name_by("ben", &three()), Err(NotNamed::NotAnOwner));
    let nobody = name_wishes(&person("olga"), &[], &three(), &release("release-1"));
    assert_eq!(nobody, Err(NotNamed::NotAnOwner));
}

/// Each case changes one thing about the second of three wishes that can be named.
#[test]
fn a_wish_that_cannot_be_shared_is_not_named() {
    type Change = fn(&mut VersionRecord);
    let plan = || version("plan");
    let cases: [(&str, Change, NotNamed); 5] = [
        (
            "it has no build",
            |row| row.build = None,
            NotNamed::NotUsable(plan()),
        ),
        (
            "it can't start",
            |row| row.cannot_start = true,
            NotNamed::NotUsable(plan()),
        ),
        (
            "it is built on another one",
            |row| row.parent = wish("steps"),
            NotNamed::BuiltOnAWish(plan()),
        ),
        (
            "it is for another release",
            |row| row.build.as_mut().unwrap().release = release("release-0"),
            NotNamed::OtherRelease(plan()),
        ),
        (
            "it is named twice",
            |row| *row = wish_of("steps", "ana"),
            NotNamed::Twice(version("steps")),
        ),
    ];
    for (why, change, expected) in cases {
        let mut wishes = three();
        change(&mut wishes[1]);
        assert_eq!(name_by("olga", &wishes), Err(expected), "{why}");
    }
}

#[test]
fn only_accepted_and_private_wishes_are_named() {
    for state in [
        WishState::Asked,
        WishState::Sorted,
        WishState::NotBuilt,
        WishState::Building,
        WishState::Checking,
        WishState::Trying,
        WishState::Refused,
    ] {
        let mut wishes = three();
        wishes[2].state = state;
        let expected = NotNamed::NotUsable(version("list"));
        assert_eq!(name_by("olga", &wishes), Err(expected), "{state:?}");
    }
    for sharing in ALL_STATES {
        let mut wishes = three();
        wishes[2].sharing = sharing;
        let done = name_by("olga", &wishes).map(drop);
        let on_its_way = NotNamed::AlreadyOnItsWay(version("list"));
        let is_private = sharing == Sharing::Private;
        let expected = if is_private { Ok(()) } else { Err(on_its_way) };
        assert_eq!(done, expected, "{sharing:?}");
    }
}

#[test]
fn it_takes_two_people_and_not_too_many_wishes() {
    let count = |count: usize| -> Vec<_> {
        let one = |number| wish_of(&format!("w{number}"), &format!("p{number}"));
        (0..count).map(one).collect()
    };
    assert_eq!(name_by("olga", &count(0)), Err(NotNamed::TooFew));
    assert_eq!(name_by("olga", &count(1)), Err(NotNamed::TooFew));
    // How many there are comes before what is wrong with one.
    let mut alone = count(1);
    alone[0].build = None;
    assert_eq!(name_by("olga", &alone), Err(NotNamed::TooFew));
    assert!(name_by("olga", &count(2)).is_ok());
    assert!(name_by("olga", &count(MOST_WISHES)).is_ok());
    let too_many = name_by("olga", &count(MOST_WISHES + 1));
    assert_eq!(too_many, Err(NotNamed::TooMany));
    let one_person = [wish_of("steps", "ana"), wish_of("plan", "ana")];
    assert_eq!(name_by("olga", &one_person), Err(NotNamed::TooFew));
}

/// The first thing that is wrong is the answer.
#[test]
fn what_is_wrong_first_is_said_first() {
    let mut wishes = vec![wish_of("steps", "ana"), wish_of("plan", "ana")];
    wishes[0].sharing = Sharing::Shared;
    wishes[1].build = None;
    assert_eq!(name_by("ben", &wishes), Err(NotNamed::NotAnOwner));
    let first = NotNamed::AlreadyOnItsWay(version("steps"));
    assert_eq!(name_by("olga", &wishes), Err(first));
    wishes[0].build.as_mut().unwrap().release = release("release-0");
    let earlier_rule = NotNamed::OtherRelease(version("steps"));
    assert_eq!(name_by("olga", &wishes), Err(earlier_rule));
    wishes[1] = wishes[0].clone();
    let twice = NotNamed::Twice(version("steps"));
    assert_eq!(name_by("olga", &wishes), Err(twice));
}

fn run(version_id: &str, check_of: &str, round: u8) -> Run {
    Run {
        version: version(version_id),
        check_of: version(check_of),
        family: family(version_id),
        round,
    }
}

/// A check of Ben on Ana's version finds the saved records only in Ana's family: her code names it.
#[test]
fn every_version_meets_every_check_twice_and_keeps_its_own_family() {
    let two: Vec<_> = three()[..2].iter().map(named).collect();
    let expected = [
        run("steps", "steps", 1),
        run("steps", "steps", 2),
        run("steps", "plan", 1),
        run("steps", "plan", 2),
        run("plan", "steps", 1),
        run("plan", "steps", 2),
        run("plan", "plan", 1),
        run("plan", "plan", 2),
    ];
    assert_eq!(runs(&two), expected);
    let all: Vec<_> = three().iter().map(named).collect();
    assert_eq!(runs(&all).len(), 3 * 3 * usize::from(ROUNDS));
}

const IDS: [&str; 3] = ["steps", "plan", "list"];

/// Everything passes, except the runs that `change` names as `(version, check, round, outcome)`.
fn shows(changes: &[(&str, &str, u8, Outcome)]) -> Alike {
    let mut found = BTreeMap::new();
    for version in IDS {
        for check in IDS {
            for round in 1..=ROUNDS {
                found.insert(run(version, check, round), Outcome::Passed);
            }
        }
    }
    for (version, check, round, outcome) in changes {
        found.insert(run(version, check, *round), *outcome);
    }
    let named: Vec<_> = three().iter().map(named).collect();
    alike(&named, &found)
}

fn covers(id: &str) -> Alike {
    Alike::Covers { pick: version(id) }
}

#[test]
fn what_the_runs_show() {
    use Outcome::{Failed, Unsure};
    let same = Alike::Same {
        pick: version("steps"),
    };
    assert_eq!(shows(&[]), same);
    // One failure is enough, in any round.
    for round in 1..=ROUNDS {
        assert_eq!(shows(&[("plan", "list", round, Failed)]), covers("steps"));
        assert_eq!(shows(&[("steps", "list", round, Failed)]), covers("plan"));
    }
    // A version that fails its own check covers nobody.
    assert_eq!(shows(&[("steps", "steps", 2, Failed)]), covers("plan"));
    let only_the_last = [("steps", "plan", 1, Failed), ("plan", "steps", 1, Failed)];
    assert_eq!(shows(&only_the_last), covers("list"));
    let nobody = [
        ("steps", "plan", 1, Failed),
        ("plan", "steps", 1, Failed),
        ("list", "steps", 2, Failed),
    ];
    assert_eq!(shows(&nobody), Alike::Different);
    // What we don't know about others takes nothing from the one that passed everything.
    assert_eq!(shows(&[("steps", "plan", 1, Unsure)]), covers("plan"));
}

/// Unsure is neither yes nor no. Only what can still change the answer is run again.
#[test]
fn an_unsure_run_never_counts_as_passed() {
    use Outcome::{Failed, Unsure};
    let unsure = [
        ("steps", "plan", 2, Unsure),
        ("plan", "steps", 1, Failed),
        ("plan", "list", 1, Unsure),
        ("list", "steps", 1, Unsure),
        ("list", "steps", 2, Failed),
    ];
    let again = vec![run("steps", "plan", 2)];
    assert_eq!(shows(&unsure), Alike::NotKnown { again });
}

#[test]
fn a_run_that_is_missing_is_unsure_and_a_strange_one_says_nothing() {
    let two: Vec<_> = three()[..2].iter().map(named).collect();
    let again = runs(&two);
    assert_eq!(again.len(), 8);
    assert_eq!(
        alike(&two, &BTreeMap::new()),
        Alike::NotKnown {
            again: again.clone()
        }
    );
    let mut found: BTreeMap<_, _> = again
        .into_iter()
        .map(|run| (run, Outcome::Passed))
        .collect();
    let same = Alike::Same {
        pick: version("steps"),
    };
    found.insert(run("list", "steps", 1), Outcome::Failed);
    found.insert(run("steps", "list", 1), Outcome::Failed);
    found.insert(run("steps", "plan", ROUNDS + 1), Outcome::Failed);
    assert_eq!(alike(&two, &found), same);
    // It looked for the records in Ben's family, where Ana's code never writes.
    let wrong_place = Run {
        family: family("plan"),
        ..run("steps", "plan", 1)
    };
    found.remove(&run("steps", "plan", 1));
    found.insert(wrong_place, Outcome::Passed);
    assert_eq!(alike(&two, &found), covers("plan"));
}
