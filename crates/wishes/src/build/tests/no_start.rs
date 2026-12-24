//! No machine starts from the clean point of the wish below. Whoever made that one can cause this on purpose, and it can
//! be our own trouble as well: virtax doesn't take our key, say. The main app tells the two apart (spec 04, "The code
//! change").

use super::code::{CODE, checked, code_says};
use super::on_a_wish::{on_two_wishes, on_two_wishes_with, third};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use crate::build::{End, No, NotYet};
use yours_core::ids::PointId;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::platform::PlatformError;
use yours_core::version::WishState;
use yours_testkit::build::{release, version};
use yours_testkit::run;

fn why() -> String {
    "planned".to_owned()
}

/// The app in it gives no answer.
fn hangs() -> FleetError {
    FleetError::CannotStart { why: why() }
}

/// It has ended its machine at once, or virtax has called the start off by itself.
fn is_refused() -> FleetError {
    PlatformError::Refused { why: why() }.into()
}

/// The clean point of the main app.
fn main_app(setup: &Setup) -> PointId {
    let base = run(setup.fakes.ledger.base(&release("release-1")));
    base.unwrap().unwrap().point
}

/// The clean point of what the third wish is built on.
fn its_parent(setup: &Setup) -> PointId {
    let parent = setup.record(&version("second")).build;
    parent.unwrap().clean_point
}

fn has_to_wait(end: &Result<End, NotYet>, what: &str) {
    assert!(matches!(end, Err(NotYet::Later { .. })), "{what}: {end:?}");
}

/// The parent can wait with it until the code is tested. At "our own trouble", such a wish would wait for ever.
#[test]
fn a_parent_that_never_starts_ends_the_wish_for_the_owner() {
    let questions = ["wish-check 1", "wish-code 1"];
    for (after_run, asked) in [(0, 1), (2, 2)] {
        for three in [
            [hangs(), hangs(), hangs()],
            [is_refused(), is_refused(), is_refused()],
            [hangs(), is_refused(), hangs()],
        ] {
            let what = format!("after run {after_run}, {three:?}");
            let setup = on_two_wishes();
            let (main, parent) = (main_app(&setup), its_parent(&setup));
            let from = parent.clone();
            setup.after_run(after_run, move |setup| {
                setup.fakes.machines.next_starts(&from, three.map(Err));
            });
            let end = setup.start_with(third());
            assert!(
                matches!(end, Ok(End::No(No::Owner { .. }))),
                "{what}: {end:?}"
            );
            assert_eq!(setup.asked(), questions[..asked], "{what}");
            let state = setup.record(&wish().version).state;
            assert_eq!(state, WishState::NotBuilt, "{what}");
            assert_eq!(setup.fakes.left(), NOTHING, "{what}");
            let machines = &setup.fakes.machines;
            assert_eq!(machines.wanted(&parent), after_run + 3, "{what}");
            // One for its files, and one to see whose fault it is.
            assert_eq!(machines.wanted(&main), 2, "{what}");
        }
    }
}

/// Then it is our own trouble. As a fault of the parent, it would end each wish that stands on another one. The wish goes
/// on as soon as the trouble is over, and no question is paid twice.
#[test]
fn a_parent_that_never_starts_waits_while_the_main_app_does_not_start_either() {
    let undisturbed = on_two_wishes();
    let made = checked(undisturbed.start_with(third()));
    let spent = |setup: &Setup| setup.fakes.model.spent_micro_dollars();
    for error in [
        hangs(),
        is_refused(),
        FleetError::Full,
        FleetError::StillStarting,
        PlatformError::Unknown { why: why() }.into(),
        LedgerError::Failed { why: why() }.into(),
    ] {
        let what = format!("{error:?}");
        let setup = on_two_wishes();
        let machines = &setup.fakes.machines;
        let three = [is_refused(), hangs(), is_refused()];
        machines.next_starts(&its_parent(&setup), three.map(Err));
        // The first one is for its files.
        machines.next_starts(&main_app(&setup), [Ok(()), Err(error)]);
        has_to_wait(&setup.start_with(third()), &what);
        assert_eq!(machines.starts_left(), 0, "{what}: nobody looked");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
        assert_eq!(checked(setup.go_on()), made, "{what}");
        assert_eq!(spent(&setup), spent(&undisturbed), "{what}");
    }
}

/// Whoever can start once is no version that never starts.
#[test]
fn a_parent_that_starts_in_one_of_three_runs_ends_no_wish() {
    for fails in [
        vec![hangs()],
        vec![is_refused()],
        vec![is_refused(), hangs()],
    ] {
        let what = format!("{fails:?}");
        let setup = on_two_wishes();
        let machines = &setup.fakes.machines;
        machines.next_starts(&its_parent(&setup), fails.into_iter().map(Err));
        let end = setup.start_with(third());
        assert!(matches!(end, Ok(End::Checked(_))), "{what}: {end:?}");
        assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"], "{what}");
    }

    // The first world is there, and our own side fails in it. Then no other one starts.
    let setup = on_two_wishes();
    let machines = &setup.fakes.machines;
    let starts = [Ok(()), Err(is_refused()), Err(is_refused())];
    machines.next_starts(&its_parent(&setup), starts);
    setup.break_runs(1);
    has_to_wait(&setup.start_with(third()), "it started once");
    checked(setup.go_on());
}

/// The wish has passed its check by then, and nobody has looked at its blocks. Whatever goes wrong without a block shows
/// that the check needs it, and this must not count as that.
#[test]
fn a_parent_that_starts_no_more_leaves_the_blocks_untested() {
    let two_blocks = "CHANGE 1\nFILE pages/home.php\nSEARCH\nfirst\nREPLACE\nfirst\nMy notes\nHello\nEND\nNEW pages/more.php\nCONTENT\nmore\nEND\nDONE";
    for error in [hangs(), is_refused()] {
        let setup = on_two_wishes_with(two_blocks);
        let parent = its_parent(&setup);
        let fails = vec![Err(error.clone()); 20];
        // Two runs without the wish. With it, its own check and those of the two wishes below run twice.
        setup.after_run(8, move |setup| {
            setup.fakes.machines.next_starts(&parent, fails);
        });
        let made = checked(setup.start_with(third()));
        assert_eq!(
            (made.not_noticed, made.not_looked_at),
            (vec![], vec![1, 2]),
            "{error:?}"
        );
        assert_eq!(setup.fakes.left(), NOTHING, "{error:?}");
    }
}

/// Nobody else is there who could be at fault, so the wish waits for as long as it takes.
#[test]
fn a_main_app_that_does_not_start_only_delays_the_wish() {
    for error in [hangs(), is_refused()] {
        let what = format!("{error:?}");
        let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
        let setup = Setup::new(app(), answers, honest);
        let machines = &setup.fakes.machines;
        // The first one is for its files.
        machines.next_starts(&main_app(&setup), [Ok(())]);
        machines.next_starts(&main_app(&setup), vec![Err(error); 7]);
        let mut end = setup.start();
        while machines.starts_left() > 0 {
            has_to_wait(&end, &what);
            assert_eq!(setup.fakes.left(), NOTHING, "{what}");
            end = setup.go_on();
        }
        checked(end.or_else(|_| setup.go_on()));
    }
}
