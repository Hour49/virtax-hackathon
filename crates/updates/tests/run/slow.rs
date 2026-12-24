//! Our own slowness costs nobody their version, and a slow version can't hold up the update (spec 05, "Is our
//! server quick enough?"). The clock moves only when a page is opened.

use crate::outside::until_it_ends;
use crate::stage::{
    BROKEN, GOOD, HANGS_UP, How, LOSES, NEW, NOT_COMPARED, NOT_NOW, Now, Program, SILENT, Speed,
    Stage, TEACHER, Wish, a_wish, id, no_answer, our_failure,
};
use std::sync::atomic::Ordering;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{NewRelease, Releases};
use yours_core::ports::versions::VisitError;
use yours_core::version::OldVersionSafety::{self, Safe};
use yours_core::version::{UpdateState, Verdict};
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_testkit::updates::Makes;
use yours_updates::crawl::{FAIR_SECONDS, MOST_ADDRESSES};
use yours_updates::plan::{MOST_GOES, MOST_ROUNDS, rounds};

const fn steps(tries: &'static [&'static str], old: Option<OldVersionSafety>) -> Wish {
    a_wish("steps", &["pupil-1"], tries, old)
}

fn until_a_candidate(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

/// One page more than fits into the time.
fn is_slow(stage: &Stage) {
    *stage.speed.lock().unwrap() = Speed {
        seconds: 1,
        pages: usize::try_from(FAIR_SECONDS).unwrap() + 1,
        last: None,
    };
}

fn is_quick(stage: &Stage) {
    *stage.speed.lock().unwrap() = Speed::default();
}

fn waits(program: &Program, what: &str) -> String {
    match run(program.updates.go_on()) {
        Now::NotNow { why } => why,
        other @ (Now::NoUpdate | Now::GoOn | Now::WaitsForOwner(_) | Now::Over { .. }) => {
            panic!("{what}: {other:?}")
        }
    }
}

type Happens = fn(&Stage);

/// Each part of a round, and each way in which it can say nothing.
const UNKNOWN: [(&str, Happens); 5] = [
    ("no answer in a check", |stage| {
        stage.checks.faults.next((), no_answer());
    }),
    ("a comparison that was cut off", |stage| {
        stage.four_way.faults.next((), no_answer());
    }),
    ("records that nobody saw", |stage| {
        stage.trouble.records_unsure.store(1, Ordering::SeqCst);
    }),
    ("a machine that was not ready in time", |stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::StillStarting);
    }),
    ("a machine that did not start in time", |stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::CannotStart);
    }),
];

/// Longer than there are rounds. Nobody is moved meanwhile, and the owner reads why it waits.
#[test]
fn a_slow_server_costs_nobody_their_new_version() {
    for (name, happens) in UNKNOWN {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let program = until_a_candidate(&stage);
        is_slow(&stage);
        for _ in 0..2 * MOST_ROUNDS {
            happens(&stage);
            let why = waits(&program, name);
            assert!(why.contains("server is too slow"), "{name}: {why}");
            assert!(!why.contains(TEACHER), "{name}: {why}");
            assert_eq!(stage.rounds("steps"), 0, "{name}: it is given back");
            assert_eq!(stage.worlds(), 0, "{name}");
            assert_eq!(stage.record().state, UpdateState::Migrated, "{name}");
        }
        assert_eq!(stage.uses("pupil-1"), "steps, old");
        is_quick(&stage);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
        assert_eq!(stage.builds.orders().len(), 1, "{name}: it costs no try");
        // What was found out before is not asked again.
        assert_eq!(stage.times_asked("check of steps on steps"), 1, "{name}");
    }
}

#[test]
fn a_slow_server_does_not_make_an_old_version_unsafe() {
    let stage = Stage::new(&[steps(&[BROKEN; 3], None)]);
    let old = stage.version("steps").build.unwrap().hash;
    let program = stage.program();
    stage.begins(&program);
    is_slow(&stage);
    for _ in 0..2 * MOST_ROUNDS {
        let why = program.why_not_now();
        assert!(why.contains("server is too slow"), "{why}");
        assert_eq!(rounds(&stage.record(), &id("steps"), &old), 0);
    }
    is_quick(&stage);
    stage.old_with_new.says(&id("steps"), Some(Safe));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert!(!stage.version("steps").cannot_start);
}

/// Silence counts as a failure the second time. One of the two on a slow server is not the second one, and
/// not the first one either.
#[test]
fn silence_on_a_slow_server_is_not_stored() {
    for text in [HANGS_UP, SILENT] {
        let stage = Stage::new(&[steps(vec![text, GOOD].leak(), None)]);
        let program = until_a_candidate(&stage);
        for (slow, rounds) in [(true, 0), (false, 1), (true, 1)] {
            if slow {
                is_slow(&stage);
                waits(&program, text);
            } else {
                is_quick(&stage);
                assert_eq!(run(program.updates.go_on()), Now::GoOn, "it {text}");
            }
            assert_eq!(stage.rounds("steps"), rounds, "it {text}");
            let mut found = stage.candidate("steps").unwrap().found.into_values();
            assert!(found.all(|one| one != Verdict::Failed), "it {text}");
            assert_eq!(stage.builds.orders().len(), 1, "it {text}");
        }
        is_quick(&stage);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "it {text}");
        assert_eq!(stage.builds.orders().len(), 2, "it {text}");
    }
}

/// It is the version that is slow, each time. Everybody else comes along, and it never counts as passed.
#[test]
fn a_slow_version_on_a_quick_server_has_its_limit() {
    let good = a_wish("good", &["pupil-2"], &[GOOD], None);
    let stage = Stage::new(&[steps(&[NOT_COMPARED], None), good]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    assert_eq!(stage.uses("pupil-2"), "good, new");
    let asked = stage.times_asked("comparison of steps with main");
    assert_eq!(asked, usize::from(MOST_ROUNDS));
    // Once for each round of the new build, and once for each of the old one.
    assert_eq!(stage.speed_looks(TEACHER), 2 * usize::from(MOST_ROUNDS));
}

/// Three parts of one round say nothing, and the look takes time.
#[test]
fn one_look_is_enough_for_a_round() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = until_a_candidate(&stage);
    for (_, happens) in &UNKNOWN[..3] {
        happens(&stage);
    }
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.rounds("steps"), 1);
    assert_eq!(stage.speed_looks(TEACHER), 1);
    let new = stage.candidate("steps").unwrap();
    let unsure = new.found.values().chain(new.records_of.values());
    let unsure = unsure.filter(|one| **one == Verdict::Unsure).count();
    assert_eq!(unsure, 3, "the round went on after it");
}

/// One slow moment of ours can break the same page twice, and then the records behind it look lost.
#[test]
fn lost_records_count_only_on_a_quick_server() {
    let stage = Stage::new(&[steps(&[LOSES, GOOD], None)]);
    let program = until_a_candidate(&stage);
    is_slow(&stage);
    for _ in 0..2 * MOST_ROUNDS {
        let why = waits(&program, "lost records");
        assert!(why.contains("server is too slow"), "{why}");
        assert_eq!(stage.rounds("steps"), 0, "it is given back");
    }
    assert_eq!(stage.builds.orders().len(), 1, "it costs no try");
    is_quick(&stage);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.builds.orders().len(), 2, "and now it is a failure");
}

/// Whatever is known needs no look.
#[test]
fn nobody_looks_when_every_answer_is_clear() {
    for tries in [&[GOOD][..], &[BROKEN; 3]] {
        let stage = Stage::new(&[steps(tries, Some(Safe))]);
        let program = stage.updates();
        assert!(stage.check(&program));
        assert_eq!(stage.visits.asked().len(), 0, "{tries:?}");
    }
}

/// `true`: the round is given back.
fn is_given_back(stage: &Stage, what: &str) -> bool {
    let program = until_a_candidate(stage);
    stage.four_way.faults.next((), no_answer());
    let now = run(program.updates.go_on());
    assert!(stage.speed_looks(TEACHER) > 0, "{what}: nobody looked");
    let used = stage.rounds("steps");
    match now {
        Now::GoOn => assert_eq!(used, 1, "{what}"),
        Now::NotNow { .. } => assert_eq!(used, 0, "{what}"),
        other @ (Now::NoUpdate | Now::WaitsForOwner(_) | Now::Over { .. }) => {
            panic!("{what}: {other:?}")
        }
    }
    assert_eq!(stage.worlds(), 0, "{what}");
    used == 0
}

#[test]
fn what_counts_as_a_slow_server() {
    let why = || "planned".to_owned();
    let store = VisitError::Store(StoreError::Failed { why: why() });
    let not_reached = VisitError::Dial(DialError::NotReached { why: why() });
    let silent = VisitError::Dial(DialError::NoAnswer { why: why() });
    let cases = [
        ("just quick enough", FAIR_SECONDS / 10, 10, None, false),
        ("one page, just too slow", FAIR_SECONDS + 1, 1, None, true),
        ("a page without an answer", 0, 3, Some(silent), true),
        ("our database", 0, 3, Some(store), true),
        ("a machine nobody reaches", 0, 3, Some(not_reached), true),
        (
            "a machine that is gone",
            0,
            3,
            Some(VisitError::NotATest),
            true,
        ),
        // Many pages are not slowness. Otherwise every round would be given back for ever.
        (
            "more pages than we open",
            0,
            2 * MOST_ADDRESSES,
            None,
            false,
        ),
    ];
    for (what, seconds, pages, last, expected) in cases {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        *stage.speed.lock().unwrap() = Speed {
            seconds,
            pages,
            last,
        };
        assert_eq!(is_given_back(&stage, what), expected, "{what}");
    }
}

/// The limit is for one person, as in the tests that it is about.
#[test]
fn each_person_of_the_owners_checks_looks_and_has_the_whole_time() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let mut new = run(stage.releases.release(&release(NEW))).unwrap();
    let mut second = serde_json::to_value(&new.owner_checks[0]).unwrap();
    second["scenes"][0]["as"] = "parent-1".into();
    new.owner_checks
        .push(serde_json::from_value(second).unwrap());
    stage.releases.add(NewRelease { ..new });
    *stage.speed.lock().unwrap() = Speed {
        seconds: FAIR_SECONDS / 3,
        pages: 2,
        last: None,
    };
    assert!(!is_given_back(&stage, "two people"));
    assert_eq!(stage.speed_looks(TEACHER), 1);
    assert_eq!(stage.speed_looks("parent-1"), 1);
}

/// There is no room for the look, or its world does not start. Then nobody knows how quick the server is.
#[test]
fn a_look_that_cannot_begin_blames_nobody() {
    for fault in [
        FleetFault::Full,
        FleetFault::Lost,
        FleetFault::LostButDone,
        FleetFault::CannotStart,
        FleetFault::StillStarting,
    ] {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let program = until_a_candidate(&stage);
        for _ in 0..2 * MOST_ROUNDS {
            // The first world is the one of the version.
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::StillStarting);
            faults.next(FleetCall::CopyWorld, fault);
            waits(&program, "no look");
            assert_eq!(stage.rounds("steps"), 0, "{fault:?}");
            assert_eq!(stage.fleet.faults.left(), 0, "{fault:?}");
        }
        assert_eq!(program.goes_on(), Now::NoUpdate, "{fault:?}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{fault:?}");
    }
}

/// A slow server can look like a failure of the platform or the database, too. The plain new app passes its
/// checks, only slowly.
#[test]
fn the_look_after_not_now_asks_for_the_speed_too() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = until_a_candidate(&stage);
    is_slow(&stage);
    for _ in 0..2 * MOST_ROUNDS {
        stage.four_way.faults.next((), our_failure());
        waits(&program, "a round");
        assert_eq!(stage.rounds("steps"), 0);
    }

    let stage = Stage::new(&[steps(&[NOT_NOW], None)]);
    let program = stage.program();
    stage.begins(&program);
    is_slow(&stage);
    for _ in 0..2 * MOST_GOES {
        program.why_not_now();
        assert_eq!(stage.goes("steps"), 0);
    }
    is_quick(&stage);
    stage.builds.plan(&id("steps"), 1, Makes::CarriedOver);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// Waiting has no limit of its own.
#[test]
fn the_owner_can_stop_an_update_on_a_slow_server() {
    let stage = Stage::new(&[steps(&[NOT_COMPARED], None)]);
    let program = until_a_candidate(&stage);
    is_slow(&stage);
    for _ in 0..20 {
        waits(&program, "a slow server");
    }
    assert_eq!(run(program.updates.stop("another day")), Ok(()));
    let why = "another day".to_owned();
    assert_eq!(program.ends(), How::Stopped { why });
    assert!(!stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// The round stays used then, as after every crash: the version could be what ended the program.
#[test]
fn a_program_that_ends_during_the_look_leaves_nothing() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    drop(until_a_candidate(&stage));
    let program = stage.start(Places::hanging_at("visit", Hangs::Before));
    run(program.updates.recover()).unwrap();
    stage.four_way.faults.next((), no_answer());
    assert_eq!(until_it_ends(program.updates.go_on()), None);
    drop(program);
    assert_eq!(stage.rounds("steps"), 1);
    let program = stage.repair();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}
