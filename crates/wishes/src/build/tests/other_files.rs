//! A wish that an older program has begun on two others. Its step "app" has their files as the machine of the parent has
//! said them, and that one can say anything. The tests would run with these files, but "Try it" takes those of the ledger.

use super::code::{checked, code_says};
use super::on_a_wish::{THIRD, third};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use crate::build::{End, No, NotYet};
use serde_json::{Map, Value};
use yours_core::operation::StepState;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::model::ModelError;
use yours_core::serves::AppVersion;
use yours_core::version::WishState;
use yours_testkit::build::{operation, wish as version_of};
use yours_testkit::run;

/// Each of the two wishes below has made a page of its own, and both have changed the first page.
const FIRST: &str = "CHANGE 1\nFILE pages/home.php\nSEARCH\nhome\nREPLACE\nhome\nfirst\nEND\nNEW pages/first.php\nCONTENT\n1\nEND\nDONE";
const SECOND: &str = "CHANGE 1\nFILE pages/home.php\nSEARCH\nfirst\nREPLACE\nfirst\nsecond\nEND\nNEW pages/second.php\nCONTENT\n2\nEND\nDONE";

/// Where the older program has stopped: before the question about the check, and before the one about the code.
const AFTER_RUNS: [usize; 2] = [0, 2];

/// The files in the row, by their paths.
type Files = Map<String, Value>;

fn story() -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, THIRD)];
    let mut setup = Setup::new(app(), answers, honest);
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", FIRST);
    machines.add_version("second", version_of("first"), "release-1", SECOND);
    setup.fakes.nothing_is_ours();
    setup
}

/// The wish as the older program has left it. `lies` changes what the machine of `second` has said about its files.
fn left_after(run_number: usize, lies: fn(&mut Files)) -> Setup {
    let setup = story();
    setup.after_run(run_number, |setup| {
        setup.fakes.model.faults.next((), ModelError::Busy);
    });
    let end = setup.start_with(third());
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");

    let (ledger, id) = (&setup.fakes.ledger, operation("notes"));
    let kept = run(ledger.operation(&id)).unwrap().unwrap();
    let StepState::Done(mut said) = kept.steps[0].state.clone() else {
        panic!("{kept:?}")
    };
    let app = said["app"].as_object_mut().unwrap();
    assert!(app.remove("start").is_some(), "{app:?}");
    lies(app["files"].as_object_mut().unwrap());
    run(ledger.set_step(&id, 0, &StepState::Done(said))).unwrap();
    setup
}

/// The person is asked to wish again. Nobody has paid for another question, and there was no other test world.
fn ends_before_anybody_pays(what: &str, lies: fn(&mut Files)) {
    for after_run in AFTER_RUNS {
        let setup = left_after(after_run, lies);
        let cost = || {
            let Setup { fakes, .. } = &setup;
            let worlds = fakes.machines.worlds().len();
            (fakes.model.spent_micro_dollars(), worlds)
        };
        let (before, when) = (cost(), format!("{what}, after run {after_run}"));
        assert_eq!(setup.go_on(), Ok(End::No(No::Updated)), "{when}");
        assert_eq!(cost(), before, "{when}");
        let state = setup.record(&wish().version).state;
        assert_eq!(state, WishState::NotBuilt, "{when}");
        assert_eq!(setup.fakes.left(), NOTHING, "{when}");
    }
}

#[test]
fn a_wish_of_an_older_program_ends_if_a_file_of_the_wishes_below_is_missing() {
    ends_before_anybody_pays("of the parent", |files| {
        files.remove("pages/second.php").unwrap();
    });
    ends_before_anybody_pays("of the one below it", |files| {
        files.remove("pages/first.php").unwrap();
    });
}

#[test]
fn a_wish_of_an_older_program_ends_if_a_file_of_the_wishes_below_has_another_text() {
    ends_before_anybody_pays("one that nobody has built", |files| {
        files["pages/first.php"] = "other\n".into();
    });
    // The build of `first` names it with this text, and the one of `second` comes after it.
    ends_before_anybody_pays("as it was before the parent", |files| {
        files["pages/home.php"] = "home\nfirst\n".into();
    });
}

/// The program just before this one took the files from the ledger already, so its rows are right. If two builds name a
/// page, only the last one says how it is.
#[test]
fn a_wish_of_an_older_program_goes_on_if_its_files_are_those_of_the_ledger() {
    let undisturbed = story();
    let made = checked(undisturbed.start_with(third()));
    let spent = |setup: &Setup| setup.fakes.model.spent_micro_dollars();
    for after_run in AFTER_RUNS {
        let setup = left_after(after_run, |_| {});
        assert_eq!(checked(setup.go_on()), made, "after run {after_run}");
        assert_eq!(spent(&setup), spent(&undisturbed), "after run {after_run}");
        assert_eq!(setup.fakes.left(), NOTHING, "after run {after_run}");
    }
}
