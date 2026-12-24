//! What is written down when a request brings no page, and who goes on.

use crate::site::*;
use serde_json::json;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_updates::compare::{NoPage, RunState};

/// Seven steps with a page each, in two scenes and two journeys. Steps 2 to 7 come after step 1.
fn seven_steps() -> Stage {
    let mut stage = stage(json!([]));
    stage.check = check(&[
        (
            "pupil-1",
            json!([{"open": "/1"}, {"open": "/2"}, {"follow": {"link": "On"}}]),
        ),
        ("teacher-1", json!([{"open": "/4"}, {"open": "/5"}])),
    ]);
    let more = journey(
        "more",
        &[("teacher-1", json!([{"open": "/6"}, {"open": "/7"}]))],
    );
    stage.app.journeys = vec![more];
    for number in 1..=7 {
        stage.all(
            &format!("GET /{number}"),
            html("<a href=\"/3\">On</a>").with(&["me.get"]),
        );
    }
    stage
}

fn silent() -> DialError {
    DialError::NoAnswer {
        why: "it hung up".to_owned(),
    }
}

/// An error of the app is a page like any other. The rest are no pages, and each is another thing: a wrong
/// name would blame the version for a hiccup, or excuse it.
#[test]
fn each_outcome_has_its_own_name() {
    let not_shown = VisitError::NotShown {
        why: "a header is there twice".to_owned(),
    };
    for world in 0..5 {
        for (reply, state, asked) in [
            (
                with_status(500, "Something went wrong"),
                RunState::Complete,
                7,
            ),
            (fails(DialError::TooLarge), RunState::Complete, 7),
            (fails(not_shown.clone()), RunState::Complete, 7),
            (fails(silent()), RunState::CutOff, 2),
        ] {
            let stage = seven_steps();
            stage.at(world, "GET /2", reply.clone());
            let input = stage.records();
            for (number, run) in five(&input).into_iter().enumerate() {
                if number != world {
                    assert_eq!(run.state, RunState::Complete, "the others go on");
                    assert_eq!(stage.asked(number).len(), 7);
                    continue;
                }
                assert_eq!(run.state, state);
                assert_eq!(stage.asked(world).len(), asked, "{state:?}");
                let its = step(run, 2);
                assert!(its.possible);
                assert_eq!(its.address, "/2");
                if state == RunState::CutOff {
                    assert_eq!(no_page(its), Some(NoPage::NoAnswer));
                    assert_eq!(run.steps.len(), 2, "its rest is missing, in every journey");
                }
            }
        }
        let stage = seven_steps();
        stage.at(world, "GET /2", with_status(500, "Something went wrong"));
        let input = stage.records();
        let its = step(five(&input)[world], 2);
        assert_eq!(its.page.as_ref().unwrap().status, 500);
        assert!(!is_too_much(its));

        let stage = seven_steps();
        stage.at(world, "GET /2", fails(not_shown.clone()));
        let input = stage.records();
        assert_eq!(
            no_page(step(five(&input)[world], 2)),
            Some(NoPage::NotShown)
        );
    }
}

/// The comparison sees that nobody can read it. Otherwise it would be unsure each time, and the AI would
/// never hear of it.
#[test]
fn a_page_over_the_limit_of_the_router_is_one_that_is_too_much() {
    let stage = seven_steps();
    stage.at(
        B_PLUS,
        "GET /2",
        redirect(303, "/large").with(&["extras.put"]),
    );
    stage.at(B_PLUS, "GET /large", fails(DialError::TooLarge));
    let input = stage.records();
    let its = step(&input.b_plus, 2);
    assert!(is_too_much(its));
    assert_eq!(its.page.as_ref().unwrap().status, 200);
    assert_eq!(its.address, "/large");
    assert_eq!(operations(its), ["extras.put"]);
    // Nobody finds a link on it, so the next step opens the address of the others.
    assert!(!step(&input.b_plus, 3).possible);
    assert_eq!(step(&input.b_plus, 3).address, "/3");
}

/// What it saved is unknown, so nothing after it is asked, not even while others cannot do a step.
#[test]
fn a_silent_world_gives_no_address_and_gets_none() {
    let stage = seven_steps();
    stage.at(A_PLUS, "GET /2", fails(silent()));
    stage.at(A, "GET /2", html("<a href=\"/way-of-a\">On</a>"));
    stage.at(B_PLUS, "GET /2", html(""));
    let input = stage.records();
    assert_eq!(step(&input.b_plus, 3).address, "/way-of-a");
    assert_eq!(stage.asked(A_PLUS), ["GET /1", "GET /2"]);
}

/// The database, or the ledger. The round is given back then, so it must not look like an answer.
#[test]
fn our_own_failure_ends_everything() {
    let full = StoreError::Failed {
        why: "the disk is full".to_owned(),
    };
    let damaged = StoreError::Damaged {
        why: "a row".to_owned(),
    };
    for error in [full, damaged] {
        for world in 0..5 {
            let stage = seven_steps();
            stage.at(world, "GET /2", redirect(303, "/2b"));
            stage.at(world, "GET /2b", fails(error.clone()));
            let ends = stage.tries().unwrap_err();
            assert_eq!(ends, CheckError::Visit(VisitError::Store(error.clone())));
            let later = stage
                .seen()
                .into_iter()
                .filter(|seen| seen.what == "GET /3");
            assert_eq!(later.count(), 0);
        }
    }
}

/// Also if another world had already failed for itself in the same step.
#[test]
fn our_own_failure_counts_more_than_all_else() {
    let full = StoreError::Failed {
        why: "the disk is full".to_owned(),
    };
    for (one, other) in [(A, B_PLUS), (B_PLUS, A)] {
        let stage = seven_steps();
        stage.at(one, "GET /1", fails(full.clone()));
        stage.at(other, "GET /1", fails(silent()));
        assert!(matches!(
            stage.tries(),
            Err(CheckError::Visit(VisitError::Store(_)))
        ));
    }
}

/// It can switch itself off, so this is no error of ours, and nobody knows whose fault it is.
#[test]
fn a_machine_that_is_gone_cuts_off_its_own_world() {
    let not_reached = || {
        VisitError::from(DialError::NotReached {
            why: "no route".to_owned(),
        })
    };
    for error in [not_reached(), VisitError::NotATest] {
        for world in 0..5 {
            for (number, state) in [(1, RunState::Missing), (2, RunState::CutOff)] {
                let stage = seven_steps();
                stage.at(world, &format!("GET /{number}"), fails(error.clone()));
                let input = stage.records();
                for (other, run) in five(&input).into_iter().enumerate() {
                    if other == world {
                        assert_eq!(run.state, state);
                        assert_eq!(run.steps.len(), number - 1, "nothing is made up");
                        assert_eq!(stage.asked(world).len(), number);
                    } else {
                        assert_eq!(run.state, RunState::Complete);
                    }
                }
            }
        }
    }
}

/// On its way through a redirect nobody saw where the step ended, so it is not written down half.
#[test]
fn a_step_that_was_cut_off_is_not_recorded() {
    let stage = seven_steps();
    stage.at(B, "GET /2", redirect(303, "/2b").with(&["extras.put"]));
    stage.at(
        B,
        "GET /2b",
        fails(DialError::NotReached {
            why: "no route".to_owned(),
        }),
    );
    let input = stage.records();
    assert_eq!(input.b.state, RunState::CutOff);
    assert_eq!(input.b.steps.len(), 1);
}

/// The saves of one would show in the other, and a version compared with itself is always the same.
#[test]
fn two_worlds_with_one_machine_are_refused() {
    for one in 0..5 {
        for other in 0..one {
            let mut stage = seven_steps();
            stage.apps[one] = stage.apps[other];
            let refused = stage.tries();
            assert!(matches!(
                refused,
                Err(CheckError::Visit(VisitError::NotATest))
            ));
            assert_eq!(stage.seen(), []);
        }
    }
}
