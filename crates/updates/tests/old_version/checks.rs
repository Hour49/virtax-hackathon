//! How a check, a page or a machine that goes wrong counts.

use crate::stage::{App, Ends, OF_A_WORLD, OLD_CHECKS, Stage};
use yours_core::formats::check::FailureReason;
use yours_core::ports::guest::DialError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::answers::html;
use yours_testkit::fleet::{FleetCall, FleetFault};

fn why() -> String {
    "planned".to_owned()
}

fn no_answer() -> Ends {
    Ends::Fails(FailureReason::RequestFailed)
}

fn fails() -> Ends {
    Ends::Fails(FailureReason::ExpectationFailed)
}

fn not_typed() -> Ends {
    Ends::Error(CheckError::NotTyped { why: why() })
}

fn bad_check() -> Ends {
    Ends::Error(CheckError::BadCheck { why: why() })
}

fn ending(half: usize, check: &'static str, ends: Ends) -> Stage {
    Stage::new(|plan| plan.ends.push((half, check, ends)))
}

#[test]
fn a_check_that_the_old_version_fails_makes_it_unsafe() {
    for half in [0, 1] {
        for check in OLD_CHECKS {
            for ends in [fails(), not_typed()] {
                let answer = ending(half, check, ends).answer();
                assert_eq!(answer, Ok(Some(Unsafe)), "{check} in half {half}");
            }
        }
    }
}

/// Only what the old version saved is new to it.
#[test]
fn a_new_app_that_fails_after_the_old_version_makes_it_unsafe() {
    for ends in [fails(), not_typed()] {
        assert_eq!(ending(0, "/owner-new", ends).answer(), Ok(Some(Unsafe)));
    }
}

/// It passed them before, and the old version has not done anything yet.
#[test]
fn a_new_app_that_fails_first_says_nothing() {
    for ends in [fails(), not_typed(), no_answer(), bad_check(), Ends::CutOff] {
        ending(1, "/owner-new", ends).assert_unknown();
    }
}

#[test]
fn a_check_without_an_answer_or_an_end_says_nothing() {
    for half in [0, 1] {
        for check in OLD_CHECKS.into_iter().chain(["/owner-new"]) {
            for ends in [no_answer(), bad_check(), Ends::CutOff] {
                ending(half, check, ends).assert_unknown();
            }
        }
    }
}

#[test]
fn a_check_about_somebody_who_is_not_there_says_nothing() {
    let stage = Stage::new(|plan| plan.owner_old.who = "nobody-we-know");
    stage.assert_unknown();
}

#[test]
fn an_app_that_we_did_not_see_all_of_says_nothing() {
    for half in [0, 1] {
        for app in [App::Old, App::New] {
            let stage = Stage::new(|plan| {
                let silent = DialError::NoAnswer { why: why() };
                plan.page = Some((half, app, Err(silent.into())));
            });
            stage.assert_unknown();
        }
    }
}

/// Its people would open it, too. The new app has passed its own tests before.
#[test]
fn a_page_of_the_old_version_that_nobody_would_see_makes_it_unsafe() {
    let pages = [
        VisitError::NotShown { why: why() },
        DialError::TooLarge.into(),
    ];
    for page in pages {
        for half in [0, 1] {
            for (app, expected) in [(App::Old, Unsafe), (App::New, Safe)] {
                let stage = Stage::new(|plan| plan.page = Some((half, app, Err(page.clone()))));
                assert_eq!(stage.answer(), Ok(Some(expected)), "{app:?}, half {half}");
            }
        }
    }
    let too_much = html(200, &"<div>".repeat(5000));
    let stage = Stage::new(|plan| plan.page = Some((0, App::Old, Ok(too_much))));
    assert_eq!(
        stage.answer(),
        Ok(Some(Safe)),
        "people see it, and we can't"
    );
}

/// Beside others it is asked again (`side_by_side`).
#[test]
fn an_app_that_does_not_start_when_it_is_alone_says_nothing() {
    for fault in [FleetFault::CannotStart, FleetFault::StillStarting] {
        let stage = Stage::new(|plan| plan.room = OF_A_WORLD);
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        stage.assert_unknown();
    }
}
