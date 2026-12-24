//! Several people look around at the same time. Every visit waits at a turnstile, so each order can be played.

use crate::stage::{ALL_PEOPLE, App, Stage, Waits};
use std::collections::BTreeMap;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::OldVersionSafety::{self, Safe, Unsafe};
use yours_testkit::places::Places;

/// Which of the calls that wait is answered next.
#[derive(Debug, Clone, Copy)]
enum Next {
    Oldest,
    Newest,
    /// Of whoever comes last in the order of the people.
    LastPerson,
}

impl Next {
    fn of(self, waiting: &[Waits]) -> usize {
        match self {
            Self::Oldest => 0,
            Self::Newest => waiting.len() - 1,
            Self::LastPerson => {
                let all = 0..waiting.len();
                all.max_by_key(|at| &waiting[*at].person).unwrap()
            }
        }
    }
}

/// The most of these calls that have the same name.
fn most<Name: Ord>(names: impl Iterator<Item = Name>) -> usize {
    let mut all = BTreeMap::<_, usize>::new();
    names.for_each(|name| *all.entry(name).or_default() += 1);
    all.into_values().max().unwrap_or_default()
}

type Ended = Result<Option<OldVersionSafety>, CheckError>;

/// Also the most visits that ever waited at the same time: for one machine, and for one world.
fn plays(stage: &Stage, next: Next) -> (Ended, (usize, usize)) {
    let mut at_most = (0, 0);
    let ended = stage.test_held(Places::default(), |waiting| {
        let visits = || waiting.iter().filter(|one| !one.is_check);
        let machines = most(visits().map(|one| &one.machine));
        let worlds = most(visits().map(|one| stage.world_of(&one.machine)));
        at_most = (at_most.0.max(machines), at_most.1.max(worlds));
        next.of(waiting)
    });
    assert_eq!(stage.worlds(), 0, "a world is left after {ended:?}");
    (ended.unwrap(), at_most)
}

/// Two people at one machine, and the machines of both apps, in each world.
#[test]
fn only_a_few_look_at_the_same_time() {
    for next in [Next::Oldest, Next::Newest, Next::LastPerson] {
        let (ended, most) = plays(&Stage::new(|_| {}), next);
        assert_eq!(ended, Ok(Some(Safe)), "{next:?}");
        assert_eq!(most, (2, 4), "{next:?}");
    }
}

/// Two things go wrong, and each alone would give another answer. It is the first person in the first app who
/// counts, as if they had looked one after the other.
#[test]
fn whoever_is_faster_changes_nothing() {
    let why = || "planned".to_owned();
    let silent = || VisitError::from(DialError::NoAnswer { why: why() });
    let broken = || VisitError::NotShown { why: why() };
    let gone = || VisitError::from(DialError::NotReached { why: why() });
    let store = || VisitError::from(StoreError::Failed { why: why() });
    let failed = |error: VisitError| Err(CheckError::Visit(error));

    let [first, second, .., last] = ALL_PEOPLE_IN_ORDER;
    let (old, new) = (App::Old, App::New);
    let cases = [
        ((old, first, silent()), (old, second, broken()), Ok(None)),
        (
            (old, first, broken()),
            (old, second, silent()),
            Ok(Some(Unsafe)),
        ),
        (
            (old, first, broken()),
            (old, second, gone()),
            Ok(Some(Unsafe)),
        ),
        ((old, first, gone()), (old, second, store()), failed(gone())),
        (
            (old, first, store()),
            (old, second, gone()),
            failed(store()),
        ),
        // The old app comes first before anything is typed, although its last person does not.
        (
            (old, last, broken()),
            (new, first, gone()),
            Ok(Some(Unsafe)),
        ),
        ((old, last, silent()), (new, first, store()), Ok(None)),
        ((old, last, gone()), (new, first, silent()), failed(gone())),
    ];
    for (one, other, expected) in cases {
        for next in [Next::Oldest, Next::Newest, Next::LastPerson] {
            for both in [[&one, &other], [&other, &one]] {
                let stage = Stage::new(|plan| plan.page_for = both.map(Clone::clone).into());
                let (ended, _) = plays(&stage, next);
                assert_eq!(ended, expected, "{both:?}, {next:?}");
            }
        }
    }
}

/// The test goes through the people in this order.
const ALL_PEOPLE_IN_ORDER: [&str; 4] = {
    let [six, five, first, second] = ALL_PEOPLE;
    [five, six, first, second]
};
