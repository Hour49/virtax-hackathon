//! A change that brings a clock of its own, random numbers or sessions (#243). What counts as one is tested beside the
//! search (`change/calls_tests.rs`).

use super::code::{CODE, checked, code_says};
use super::rebuild::{order, rebuild, says, world};
use super::runs::{CHECK, Setup, check_says, honest};
use super::support::{app, as_part, part};
use yours_core::ports::versions::RebuildError;
use yours_testkit::build::file;

/// It has what `CHECK` looks for, so nothing else is wrong with it.
const OWN_CLOCK: &str = "CHANGE 1\nNEW pages/notes.php\nCONTENT\n<?php\necho 'My notes', 'Hello', date('Y');\nEND\nDONE\n";
const WHY: &str = "`date()` in pages/notes.php: the app has no clock of its own. Use `$me['now']`.";

#[test]
fn a_change_with_a_clock_of_its_own_is_refused_before_anything_is_built() {
    let answers = vec![
        check_says(1, CHECK),
        code_says(1, OWN_CLOCK),
        code_says(2, CODE),
    ];
    let setup = Setup::new(app(), answers, honest);
    checked(setup.start());
    // It has used up its try.
    let asked = ["wish-check 1", "wish-code 1", "wish-code 2"];
    assert_eq!(setup.asked(), asked);
    let again = &setup.questions()[2];
    assert_eq!(part(again, "AN EARLIER CHANGE"), as_part(OWN_CLOCK));
    assert_eq!(part(again, "WHAT HAPPENED"), as_part(WHY));
    // Two worlds without the wish, and two with the change that is fine.
    assert_eq!((setup.worlds(), setup.fakes.left()), (4, vec![]));
}

/// The block repeats the line, because a block holds whole lines.
#[test]
fn a_call_that_was_there_before_is_no_reason() {
    let change = "CHANGE 1\nFILE pages/home.php\nSEARCH\necho date('Y');\nREPLACE\necho date('Y');\n\
                  echo 'My notes', 'Hello';\nEND\nDONE";
    let answers = vec![check_says(1, CHECK), code_says(1, change)];
    let files = vec![file("pages/home.php", "<?php\necho date('Y');\n")];
    let setup = Setup::new(files, answers, honest);
    checked(setup.start());
    assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"]);
}

/// The same for the answer of the AI after an update.
#[test]
fn a_rebuild_with_a_clock_of_its_own_costs_a_try() {
    let fakes = world(vec![says(1, OWN_CLOCK)]);
    let why = WHY.to_owned();
    let answer = rebuild(&fakes, &order(1));
    assert_eq!(answer, Err(RebuildError::NotUsable { why }));
    assert_eq!(fakes.model.asked().len(), 1);
}
