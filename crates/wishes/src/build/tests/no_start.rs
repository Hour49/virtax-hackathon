//! An app that does not start, or gives no answer. In a test world the main app starts first, and only then the files of the
//! wishes below come in. So if the app never works with them, one of these wishes is the reason, and whoever made it can
//! cause that on purpose (spec 04, "The code change"). Trouble with the main app itself is our own.

use super::code::{CODE, checked, code_says};
use super::on_a_wish::{
    THIRD, TWO_BLOCKS, on_two_wishes, on_two_wishes_saying, on_two_wishes_with, third,
};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app, as_part, part};
use crate::build::{End, No, NotYet};
use yours_core::ids::PointId;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::guest::DialError;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::platform::PlatformError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::WishState;
use yours_testkit::build::release;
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

fn has_to_wait(end: &Result<End, NotYet>, what: &str) {
    assert!(matches!(end, Err(NotYet::Later { .. })), "{what}: {end:?}");
}

/// A run in which the app with the files of the wishes below does not work.
#[derive(Debug, Clone)]
enum Bad {
    /// This is what `/health` says.
    Start(Result<u16, DialError>),
    /// That is fine, and then a page says this.
    Page(DialError),
}

fn broken() -> Bad {
    Bad::Start(Ok(500))
}

fn silent() -> Bad {
    Bad::Start(Err(DialError::NoAnswer { why: why() }))
}

/// The port allows this, but the real check runner never says it: a page that hangs is a failed step there
/// (`crates/checks/src/run.rs`). Of `DialError` only `NotReached` comes back, for a machine that is gone.
fn hangs_up() -> Bad {
    Bad::Page(DialError::NoAnswer { why: why() })
}

/// The next runs go like this.
fn plan(setup: &Setup, runs: &[Bad]) {
    let mut pages: Vec<CheckError> = vec![];
    for bad in runs {
        let health = match bad {
            Bad::Start(says) => says.clone(),
            Bad::Page(says) => {
                pages.push(VisitError::from(says.clone()).into());
                Ok(200)
            }
        };
        setup.next_health([health]);
    }
    setup.end_runs(pages);
}

/// As our own trouble, such a wish would wait for ever. The main app has started in each of the three worlds, so nobody has
/// to start it once more to see whose fault it is.
#[test]
fn an_app_that_never_works_with_the_wishes_below_ends_the_wish_for_the_owner() {
    let too_large = || Bad::Start(Err(DialError::TooLarge));
    let is_gone = || Bad::Page(DialError::NotReached { why: why() });
    for three in [
        [broken(), broken(), broken()],
        [silent(), silent(), silent()],
        [hangs_up(), hangs_up(), hangs_up()],
        // Each time in another way.
        [too_large(), hangs_up(), broken()],
        [is_gone(), silent(), hangs_up()],
    ] {
        let what = format!("{three:?}");
        let setup = on_two_wishes();
        plan(&setup, &three);
        let end = setup.start_with(third());
        let is_for_the_owner = matches!(end, Ok(End::No(No::Owner { .. })));
        assert!(is_for_the_owner, "{what}: {end:?}");
        assert_eq!(setup.asked(), ["wish-check 1"], "{what}");
        let state = setup.record(&wish().version).state;
        assert_eq!(state, WishState::NotBuilt, "{what}");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
        // One for its files, and one for each world.
        let machines = &setup.fakes.machines;
        assert_eq!(machines.wanted(&main_app(&setup)), 1 + 3, "{what}");
    }
}

#[test]
fn one_good_run_of_three_is_enough() {
    for bad in [
        vec![broken()],
        vec![silent()],
        vec![hangs_up()],
        vec![hangs_up(), broken()],
        vec![silent(), hangs_up()],
    ] {
        let what = format!("{bad:?}");
        let setup = on_two_wishes();
        plan(&setup, &bad);
        let end = setup.start_with(third());
        assert!(matches!(end, Ok(End::Checked(_))), "{what}: {end:?}");
        assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"], "{what}");
        assert_eq!(setup.health_left(), 0, "{what}: nobody looked");
    }
}

/// Then nobody knows whose fault it is. Nothing of a wish has run yet when `/health` can't be reached, so there the wish
/// waits at once.
#[test]
fn our_own_trouble_in_one_of_the_runs_ends_no_wish() {
    let not_reached = || Err(DialError::NotReached { why: why() });
    let waits = |health: Vec<Result<u16, DialError>>, breaks: usize| {
        let what = format!("{health:?}, {breaks}");
        let setup = on_two_wishes();
        setup.next_health(health);
        setup.break_runs(breaks);
        has_to_wait(&setup.start_with(third()), &what);
        assert_eq!(setup.health_left(), 0, "{what}: nobody looked");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
        checked(setup.go_on());
    };
    waits(vec![not_reached()], 0);
    waits(vec![Ok(500), not_reached()], 0);
    // It is healthy in the second one, and then we can't reach a page.
    waits(vec![Ok(500), Ok(200), Ok(500)], 1);
}

/// The change can be the reason then, so it costs a try, as on the main app. Three of them, and the wish has ended: whoever
/// made the wish below can't let it wait for ever.
#[test]
fn an_app_that_does_not_work_with_the_change_in_it_costs_a_try() {
    let start = "The app does not start with this change, although its syntax is right. A page file must \
                 return its array and print nothing, and each function may be declared only once.";
    let page = "With this change, a request of the test got no whole answer, or one that is too large. The \
                test ran 3 times.";
    for (bad, tries, happened) in [
        (vec![broken()], 1, start),
        (vec![silent()], 1, start),
        (vec![hangs_up(); 3], 1, page),
        (vec![broken(); 3], 3, start),
    ] {
        let what = format!("{bad:?}");
        let code = (1..=3).map(|number| code_says(number, THIRD));
        let setup = on_two_wishes_saying([check_says(1, CHECK)].into_iter().chain(code).collect());
        setup.after_run(2, move |setup| plan(setup, &bad));
        let end = setup.start_with(third());
        if tries == 3 {
            assert_eq!(end, Ok(End::No(No::NoCode)), "{what}");
            assert_eq!(setup.asked().len(), 1 + 3, "{what}");
        } else {
            assert!(matches!(end, Ok(End::Checked(_))), "{what}: {end:?}");
            assert_eq!(setup.asked().len(), 1 + 2, "{what}");
        }
        let again = &setup.questions()[2];
        assert_eq!(part(again, "WHAT HAPPENED"), as_part(happened), "{what}");
    }
}

/// The files of the wishes below are written into the world as well, and they are not the change. A check that is no good
/// costs one of its own tries, and nobody has to look at it.
#[test]
fn a_run_without_the_change_is_one_on_other_wishes_too() {
    for error in [
        CheckError::BadCheck { why: why() },
        CheckError::NotTyped { why: why() },
    ] {
        let what = format!("{error:?}");
        let answers = [
            check_says(1, CHECK),
            check_says(2, CHECK),
            code_says(1, THIRD),
        ];
        let setup = on_two_wishes_saying(answers.into());
        setup.end_runs([error]);
        let end = setup.start_with(third());
        assert!(matches!(end, Ok(End::Checked(_))), "{what}: {end:?}");
        let asked = ["wish-check 1", "wish-check 2", "wish-code 1"];
        assert_eq!(setup.asked(), asked, "{what}");
    }
}

/// No file of any wish is in its machine yet. As a fault of the wishes below, this would end each wish that stands on another
/// one. The wish waits after one run, goes on as soon as the trouble is over, and no question is paid twice.
#[test]
fn a_main_app_that_does_not_start_only_delays_a_wish_on_others() {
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
        let (machines, main) = (&setup.fakes.machines, main_app(&setup));
        // The first one is for its files.
        machines.next_starts(&main, [Ok(()), Err(error)]);
        has_to_wait(&setup.start_with(third()), &what);
        assert_eq!(machines.wanted(&main), 2, "{what}");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
        assert_eq!(checked(setup.go_on()), made, "{what}");
        assert_eq!(spent(&setup), spent(&undisturbed), "{what}");
    }
}

/// The wish has passed its check by then, and nobody has looked at its blocks. Whatever goes wrong without a block shows
/// that the check needs it, and this must not count as that.
#[test]
fn a_main_app_that_starts_no_more_leaves_the_blocks_untested() {
    for error in [hangs(), is_refused()] {
        let setup = on_two_wishes_with(TWO_BLOCKS);
        let (main, fails) = (main_app(&setup), vec![Err(error.clone()); 20]);
        // Two runs without the wish. With it, its own check and those of the two wishes below run twice.
        setup.after_run(8, move |setup| {
            setup.fakes.machines.next_starts(&main, fails);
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
