//! Yes, no, and the end of the time (AC 2 and 6 to 9).

use super::outside::Trouble;
use super::stage::{FAMILY, Idea, Stage, WEEK, ana, both, plans, steps, tried};
use crate::accept::{Problem, Stands};
use serde_json::json;
use yours_core::access::{Refusal, Wishes};
use yours_core::formats::class_app_v1::Write;
use yours_core::ids::{Epoch, ExtraKey};
use yours_core::machine::Purpose;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{DataError, LiveStore, ReleaseState};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::WishState;
use yours_testkit::build::{Visitor, extra, family, main_app, person, step, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;
use yours_testkit::school::{Extra, School};

/// What they were told is how it is.
fn is_as_told(stage: &Stage, told: &Result<Stands, Problem>) {
    match told {
        Ok(Stands::Accepted) => {
            assert_eq!(*stage.row(&ana()).version(), wish("steps"));
            stage.is_kept(WishState::Accepted, "told that it is theirs");
        }
        Ok(Stands::Ended) => stage.is_ended(WishState::Refused, "told that it is over"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn yes_changes_one_person() {
    let stage = tried();
    let others = stage.others();
    let in_the_trial = stage.files(&stage.their_fork());
    stage.ticks(&stage.page(), "one").unwrap();
    assert!(!stage.has_tick("one"));

    let trials = stage.program();
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    let row = stage.row(&ana());
    let now = (row.version().clone(), row.stored_trial());
    assert_eq!(now, (wish("steps"), None));
    stage.is_kept(WishState::Accepted, "after the yes");
    assert!(stage.has_tick("one"));
    // Nothing is built again: they get exactly what they tried.
    assert_eq!(stage.files(&stage.their_fork()), in_the_trial);
    assert_eq!(run(trials.trying(&ana())), Ok(None));

    assert_eq!(stage.others(), others);
    let machines = run(stage.ledger.machines()).unwrap();
    let serves = machines.into_iter().map(|machine| machine.purpose);
    for purpose in serves {
        if let Purpose::App(Serves::Private { person, .. }) = purpose {
            assert_eq!(person, ana());
        }
    }

    // A second click, and a no after the yes.
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    assert_eq!(run(trials.no(&ana(), &steps())), Ok(Stands::Accepted));
    assert_eq!(stage.row(&ana()), row);
    stage.is_kept(WishState::Accepted, "after a second click");
}

#[test]
fn after_a_no_nothing_is_left() {
    for by_a_click in [true, false] {
        let stage = tried();
        let others = stage.others();
        stage.opens(&stage.their_fork(), "/steps");
        stage.ticks(&stage.page(), "one").unwrap();
        let trials = stage.program();
        if by_a_click {
            assert_eq!(run(trials.no(&ana(), &steps())), Ok(Stands::Ended));
        } else {
            stage.clock.pass(WEEK - 1);
            assert_eq!(run(trials.tidy()), Ok(()));
            stage.is_trying("one second before the end");
            stage.clock.pass(1);
            assert_eq!(run(trials.trying(&ana())), Ok(None));
            assert_eq!(run(trials.tidy()), Ok(()));
        }
        stage.is_ended(WishState::Refused, "after the end");
        let row = stage.row(&ana());
        let now = (row.version(), row.epoch());
        assert_eq!(now, (&AppVersion::Main, Epoch::FIRST));
        assert!(!stage.has_tick("one"));
        assert_eq!(stage.others(), others);

        // A wish has one trial in its life, and a yes comes too late.
        assert_eq!(run(trials.start(&ana(), &steps())), Ok(Stands::Ended));
        assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Ended));
        stage.is_ended(WishState::Refused, "after more clicks");
        assert_eq!(stage.opens(&main_app("release-1"), "/"), "home\n");
    }
}

#[test]
fn nobody_else_can_answer() {
    let stage = tried();
    let trials = stage.program();
    let now = || {
        let rows = (stage.row(&ana()), stage.others());
        (rows, stage.record("steps"), stage.left())
    };
    let before = now();
    let other = person("pupil-2");
    for wish in [steps(), version("nobodys")] {
        assert_eq!(run(trials.yes(&other, &wish)), Err(Problem::NoSuchWish));
        assert_eq!(run(trials.no(&other, &wish)), Err(Problem::NoSuchWish));
    }
    assert_eq!(now(), before);
}

/// A page of the last wish is still open, and not everything of it is gone yet.
#[test]
fn an_answer_to_the_last_wish_leaves_the_next_trial_alone() {
    let stage = Stage::with_plans();
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    let fault = FleetFault::Lost;
    stage.fleet.faults.next(FleetCall::Retire, fault);
    let stuck = run(trials.no(&ana(), &steps()));
    assert!(matches!(stuck, Err(Problem::Later { .. })), "{stuck:?}");

    run(trials.start(&ana(), &plans())).unwrap();
    let next = (stage.row(&ana()), stage.record("plans"));
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Ended));
    assert_eq!(run(trials.no(&ana(), &steps())), Ok(Stands::Ended));
    let last = stage.record("steps");
    assert_eq!((last.state, last.build), (WishState::Refused, None));
    assert_eq!((stage.row(&ana()), stage.record("plans")), next);
    assert_eq!(
        stage.opens(&stage.their_fork(), "/plans"),
        "My plans\nOne\n"
    );
}

/// Two tabs, with all their calls in every order.
#[test]
fn the_first_answer_counts() {
    in_every_order(|order| {
        let stage = tried();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let (yes, no) = (trials.yes(&ana, &steps), trials.no(&ana, &steps));
        let (one, other) = both(&stage, order, yes, no);
        assert_eq!(one, other);
        is_as_told(&stage, &one);
    });
}

#[test]
fn a_yes_in_the_last_second_counts_or_not() {
    in_every_order(|order| {
        let stage = tried();
        stage.clock.pass(WEEK - 1);
        let trials = stage.program();
        let the_end = async {
            stage.outside.turns.turn("the last second").await;
            stage.clock.pass(1);
            trials.tidy().await
        };
        let (ana, steps) = (ana(), steps());
        let (told, tidied) = both(&stage, order, trials.yes(&ana, &steps), the_end);
        assert_eq!(tidied, Ok(()));
        // If the yes came too late after all, `tidy` may have looked too early.
        assert_eq!(run(trials.tidy()), Ok(()));
        is_as_told(&stage, &told);
    });
}

/// Nobody knows if the first call counted, or it is still on its way. The same call again waits for the
/// row, so Ana gets a true answer at once.
#[test]
fn a_lost_answer_is_asked_for_again() {
    for says_yes in [true, false] {
        let answer = |stage: &Stage| {
            let trials = stage.program();
            match says_yes {
                true => run(trials.yes(&ana(), &steps())),
                false => run(trials.no(&ana(), &steps())),
            }
        };
        let undisturbed = tried();
        let expected = answer(&undisturbed);
        let number = undisturbed.number_of("change_access");
        for what in [Some(Trouble::Lost), Some(Trouble::LostButDone), None] {
            let stage = tried();
            match what {
                Some(what) => stage.outside.trouble(number, what),
                None => stage.is_late_at(number),
            }
            let told = answer(&stage);
            assert_eq!(told, expected, "{what:?}");
            is_as_told(&stage, &told);
        }
    }
}

#[test]
fn a_held_save_counts_once_or_not_at_all() {
    in_every_order(|order| {
        let stage = tried();
        let page = stage.page();
        let trials = stage.program();
        let save = async {
            stage.outside.turns.turn("the save").await;
            stage.ticks(&page, "one")
        };
        let (ana, steps) = (ana(), steps());
        let (told, saved) = both(&stage, order, trials.yes(&ana, &steps), save);
        assert_eq!(told, Ok(Stands::Accepted));
        assert_eq!(stage.has_tick("one"), saved.is_ok());
        if let Err(error) = saved {
            assert_eq!(error, DataError::Refused(Refusal::NotCurrent));
        }
    });
    let stage = tried();
    let page = stage.page();
    let told = run(stage.program().no(&ana(), &steps()));
    assert_eq!(told, Ok(Stands::Ended));
    let late = stage.ticks(&page, "one");
    assert_eq!(late, Err(DataError::Refused(Refusal::NotCurrent)));
    assert!(!stage.has_tick("one"));
}

#[test]
fn nothing_changes_while_the_gate_is_closed() {
    let stage = tried();
    let trials = stage.program();
    let (row, record, left) = (stage.row(&ana()), stage.record("steps"), stage.left());
    run(stage.live.close_gate(&World::Live)).unwrap();
    assert_eq!(run(trials.yes(&ana(), &steps())), Err(Problem::Updating));
    assert_eq!(run(trials.no(&ana(), &steps())), Err(Problem::Updating));
    let back = run(trials.go_to(&ana(), &AppVersion::Main));
    assert_eq!(back, Err(Problem::Updating));
    assert_eq!(stage.row(&ana()), row);
    assert_eq!((stage.record("steps"), stage.left()), (record, left));
    run(stage.live.open_gate(&World::Live)).unwrap();
    is_as_told(&stage, &run(trials.yes(&ana(), &steps())));
}

#[test]
fn too_many_records_are_told_and_the_trial_goes_on() {
    let old = |number: usize| Extra {
        family: family(FAMILY),
        person: ana(),
        key: ExtraKey::new(format!("old-{number}")).unwrap(),
        value: json!(true).try_into().unwrap(),
    };
    let mut school = School::invented();
    school.extras.extend((0..999).map(old));
    let stage = Stage::with(school, &[Idea::steps()]);
    stage.build(&Idea::steps());
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    let page = stage.page();
    stage.ticks(&page, "in-the-trial").unwrap();
    // The version that they use now goes on saving for the same wish, as one that was rebuilt does.
    let wishes = Wishes {
        own: Some(family(FAMILY)),
        inherited: vec![],
    };
    let current = Visitor {
        wishes,
        ..Visitor::new("pupil-1")
    };
    stage.ticks(&current, "meanwhile").unwrap();

    let row = stage.row(&ana());
    let told = run(trials.yes(&ana(), &steps()));
    assert_eq!(told, Err(Problem::TooManyRecords));
    assert_eq!(stage.row(&ana()), row);
    stage.is_trying("after a yes with too many records");
    let less = Write::DeleteExtra(extra(FAMILY, "in-the-trial"));
    let page = page.sends("less");
    run(stage.live.save(&page.arrive(), step(1), &less, page.now)).unwrap();
    is_as_told(&stage, &run(trials.yes(&ana(), &steps())));
}

#[test]
fn an_update_ends_the_trial() {
    for clicks in [true, false] {
        let stage = tried();
        stage.ticks(&stage.page(), "one").unwrap();
        stage.update();
        let trials = stage.program();
        assert_eq!(run(trials.trying(&ana())), Ok(None));
        if clicks {
            assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Ended));
        }
        assert_eq!(run(trials.tidy()), Ok(()));
        stage.is_ended(WishState::Refused, "after the update");
        assert!(!stage.has_tick("one"));
    }
}

/// The whole update, and a yes at any moment of it.
#[test]
fn an_update_loses_no_yes() {
    in_every_order(|order| {
        let stage = tried();
        let trials = stage.program();
        let update = async {
            stage.outside.turns.turn("close the gate").await;
            run(stage.live.close_gate(&World::Live)).unwrap();
            let tidied = trials.tidy().await;
            stage.outside.turns.turn("switch").await;
            stage.update();
            tidied
        };
        let (ana, steps) = (ana(), steps());
        let (told, tidied) = both(&stage, order, trials.yes(&ana, &steps), update);
        assert_eq!(tidied, Ok(()));
        assert_eq!(run(trials.tidy()), Ok(()));
        match told {
            Ok(Stands::Accepted) => stage.is_kept(WishState::Accepted, "told that it is theirs"),
            Ok(Stands::Ended) | Err(Problem::Updating) => {
                stage.is_ended(WishState::Refused, "told that it is not");
            }
            other => panic!("{other:?}"),
        }
    });
}

/// An update reads the rows once the gate is closed, and then writes new ones. If the ledger doesn't
/// know of a yes until then, nobody ever will. So the update lets `tidy` run in between. Everybody
/// waits meanwhile, so the rest of the work has to wait too.
#[test]
fn a_yes_is_written_down_before_an_update_hides_it() {
    let other = person("pupil-2");
    let theirs = Idea {
        author: "pupil-2",
        ..Idea::plans()
    };
    for is_stuck in [true, false] {
        let stage = Stage::with(School::invented(), &[Idea::steps(), theirs.clone()]);
        stage.build(&Idea::steps());
        stage.build(&theirs);
        let trials = stage.program();
        run(trials.start(&ana(), &steps())).unwrap();
        // Somebody else's start got stuck, or their time is up.
        if is_stuck {
            let full = FleetFault::Full;
            stage.fleet.faults.next(FleetCall::Publish, full);
        }
        assert_eq!(run(trials.start(&other, &plans())).is_err(), is_stuck);
        stage.outside.forget();
        stage.lose_the_record_of_a_yes(Trouble::Lost);
        stage.clock.pass(WEEK);

        run(stage.live.close_gate(&World::Live)).unwrap();
        stage.outside.forget();
        assert_eq!(run(stage.program().tidy()), Ok(()));
        assert_eq!(stage.record("steps").state, WishState::Accepted);
        let calls = stage.outside.calls();
        for slow in ["workspace", "publish", "retire"] {
            assert!(!calls.contains(&slow), "{calls:?}");
        }
        stage.update();
        assert_eq!(run(stage.program().tidy()), Ok(()));
        stage.is_kept(WishState::Accepted, "after the update");
    }
}
