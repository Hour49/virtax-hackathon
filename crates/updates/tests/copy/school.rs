//! The point with the invented school, which every release needs before it can have a base.

use crate::outside::Going;
use crate::stage::{Program, Stage, app};
use yours_core::ids::PointId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::Points;
use yours_testkit::build::{operation, release};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::copy::{Recovered, SchoolFailed};

fn school(program: &Program, id: &str) -> Result<PointId, SchoolFailed> {
    run(program.copier.school(&release("release-2"), &operation(id)))
}

#[test]
fn a_release_gets_one_school_and_its_machine_goes() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let point = school(&program, "school-1").unwrap();
    assert_eq!(run(stage.platform.ready(&point)), Ok(()));
    assert_eq!(
        stage.left(),
        [point.to_string()].into(),
        "only the point stays"
    );
    // Asked again before the base is there, also by the next program.
    assert_eq!(school(&program, "school-2"), Ok(point.clone()));
    let program = stage.start(Places::default());
    assert_eq!(school(&program, "school-3"), Ok(point.clone()));

    let (id, source) = (release("release-2"), app("b"));
    run(stage.fleet.build_base(&id, &source, &point)).unwrap();
    assert_eq!(school(&program, "school-4"), Ok(point.clone()));
    assert_eq!(stage.base(), Some(point.clone()));
    assert!(!program.places.calls().contains(&"make a school".into()));

    let other = run(program
        .copier
        .school(&release("release-1"), &operation("school-5")));
    assert_ne!(other, Ok(point), "two releases never share one");
}

/// The first release got its base before there was a copier.
#[test]
fn a_release_with_a_base_keeps_its_school() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let first = release("release-1");
    let base = run(stage.ledger.base(&first)).unwrap().unwrap();
    let school = run(program.copier.school(&first, &operation("school-1")));
    assert_eq!(school, Ok(base.school));
    assert_eq!(stage.left(), [].into());
}

/// It has nothing to do with the live database: nobody waits for it, and nothing of real people is
/// in it.
#[test]
fn a_school_is_not_made_from_the_live_database() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let live = run(stage.database.machine()).unwrap();
    school(&program, "school-1").unwrap();
    let calls = program.places.calls();
    for call in [
        "hold saves",
        "pause saves",
        "the pause begins",
        "connect",
        "disconnect",
    ] {
        assert!(!calls.contains(&call.to_owned()), "{calls:?}");
    }
    assert!(!calls.contains(&format!("a point of {live}")), "{calls:?}");
    assert_eq!(run(stage.database.machine()), Ok(live));
    // `capture` was called once, on the machine of the school.
    assert_eq!(
        calls.iter().filter(|call| *call == "take a point").count(),
        1
    );
    let point_from = calls.iter().position(|call| call == "take a point");
    assert!(calls.iter().position(|call| call == "make a school") < point_from);
}

#[test]
fn an_end_at_any_place_leaves_one_school_or_none() {
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.start(Places::ending_at(place));
        let (id, first) = (release("release-2"), operation("school-1"));
        drop(Going::new(program.copier.school(&id, &first)).go_on());
        if program.places.passed() < place {
            break;
        }
        for second in 1.. {
            let program = stage.start(Places::ending_at(second));
            drop(Going::new(program.copier.recover()).go_on());
            if program.places.passed() < second {
                break;
            }
        }
        let program = stage.repair();
        stage.check(&program);
        assert!(stage.left().len() <= 1, "place {place}: {:?}", stage.left());
        let point = school(&program, "school-2").unwrap();
        assert_eq!(stage.left(), [point.to_string()].into(), "place {place}");
    }
}

#[test]
fn a_school_that_fails_leaves_nothing() {
    for call in [PlatformCall::Capture, PlatformCall::PointReady] {
        for fault in [
            PlatformFault::NotNow,
            PlatformFault::Lost,
            PlatformFault::LostButDone,
        ] {
            let stage = Stage::new();
            stage.platform.faults.next(call, fault);
            let program = stage.start(Places::default());
            let made = school(&program, "school-1");
            if made.is_err() {
                let program = stage.repair();
                assert!(
                    stage.left().len() <= 1,
                    "{call:?} {fault:?}: {:?}",
                    stage.left()
                );
                school(&program, "school-2").unwrap();
            }
            assert_eq!(stage.left().len(), 1, "{call:?} {fault:?}");
            assert_eq!(run(stage.ledger.open_operations()), Ok(vec![]));
        }
    }
}

#[test]
fn two_at_once_make_one() {
    let stage = Stage::new();
    let program = stage.start(Places::hanging_at("make a school", Hangs::Before));
    let (id, first) = (release("release-2"), operation("school-1"));
    let mut making = Going::new(program.copier.school(&id, &first));
    assert!(making.go_on().is_none());
    assert_eq!(school(&program, "school-2"), Err(SchoolFailed::Busy));
    drop(making);
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Ended));
    let point = school(&program, "school-3").unwrap();
    assert_eq!(stage.left(), [point.to_string()].into());
}
