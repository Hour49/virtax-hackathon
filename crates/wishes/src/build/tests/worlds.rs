//! What happens around the runs with the wish: the blocks that a check misses, the test worlds, and trouble.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Run, Setup, check_says, honest, wish};
use super::support::{NOTHING, app, as_part, part};
use super::trouble::{FOR_EVER, FULL, LOST, OURS, Slow, crash_everywhere, trouble_everywhere};
use crate::build::{Checked, End, NotNoticed, NotYet};
use std::collections::BTreeSet;
use yours_core::formats::change::FilePath;
use yours_core::ports::live::{Gate, LiveStore, ReleaseState};
use yours_core::ports::versions::CheckError;
use yours_core::serves::{AppVersion, World};
use yours_core::version::WishState;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;

/// The page that `CHECK` looks for, and blocks that nobody asked for.
const BLOCKS: &str = "CHANGE 1
NEW pages/notes.php
CONTENT
My notes
Hello
END
NEW pages/more.php
CONTENT
more
END
FILE pages/tasks.php
SEARCH
one
REPLACE
one
three
END
FILE pages/tasks.php
SEARCH
three
REPLACE
four
END
DONE
";

/// A check that works at once, and this change.
fn with_change(change: &str) -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, change)];
    Setup::new(app(), answers, honest)
}

fn checked(end: Result<End, NotYet>) -> Checked {
    match end {
        Ok(End::Checked(checked)) => *checked,
        other => panic!("{other:?}"),
    }
}

fn missed(block: u8, file: &str, with: &[u8]) -> NotNoticed {
    let file = FilePath::new(file).unwrap();
    NotNoticed {
        block,
        file,
        with: with.to_vec(),
    }
}

fn all_missed() -> Vec<NotNoticed> {
    vec![
        missed(2, "pages/more.php", &[]),
        missed(3, "pages/tasks.php", &[4]),
        missed(4, "pages/tasks.php", &[]),
    ]
}

#[test]
fn what_the_check_misses_is_listed() {
    let setup = with_change(BLOCKS);
    let made = checked(setup.start());
    assert_eq!(
        (made.not_noticed, made.not_looked_at),
        (all_missed(), vec![])
    );
    assert_eq!(setup.runs().len(), 8);
    assert_eq!(setup.fakes.left(), NOTHING);

    // Without a single block there is only the app as it was, so nobody has to look.
    let builds_on_it = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nEND\nFILE pages/notes.php\nSEARCH\nMy notes\nREPLACE\nMy notes\nHello\nEND\nDONE";
    for (change, runs) in [(CODE, 4), (builds_on_it, 5)] {
        let setup = with_change(change);
        let made = checked(setup.start());
        assert_eq!(
            (made.not_noticed, made.not_looked_at),
            (vec![], vec![]),
            "{change}"
        );
        assert_eq!(setup.runs().len(), runs, "{change}");
    }

    // Without the second block, the app does not start.
    let repairs = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nHello\nDECLARED TWICE\nEND\nFILE pages/notes.php\nSEARCH\nDECLARED TWICE\nREPLACE\nEND\nDONE";
    let made = checked(with_change(repairs).start());
    assert_eq!((made.not_noticed, made.not_looked_at), (vec![], vec![]));

    let page = |number: u8| format!("NEW pages/more{number}.php\nCONTENT\nmore\nEND\n");
    let ten: String = (2..=10).map(page).collect();
    let made = checked(with_change(&CODE.replace("DONE", &format!("{ten}DONE"))).start());
    let numbers: Vec<u8> = made.not_noticed.iter().map(|missed| missed.block).collect();
    assert_eq!(
        (numbers, made.not_looked_at),
        ((2..=8).collect(), vec![9, 10])
    );
}

#[test]
fn trouble_with_the_blocks_does_not_stop_the_wish() {
    let no_room = |setup: &Setup| {
        setup
            .fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::Full);
    };
    let no_visit = |setup: &Setup| setup.break_runs(3);
    // The fifth run is the one without the first block.
    for plan in [no_room as fn(&Setup), no_visit] {
        let setup = with_change(BLOCKS);
        setup.after_run(5, plan);
        let made = checked(setup.start());
        assert_eq!(
            (made.not_noticed, made.not_looked_at),
            (vec![], vec![2, 3, 4])
        );
        assert_eq!(setup.fakes.left(), NOTHING);
    }

    // But no wish ends while a world of it is still there.
    let setup = with_change(BLOCKS);
    setup.after_run(6, |setup| {
        setup
            .fakes
            .fleet
            .faults
            .next(FleetCall::Retire, FleetFault::Lost);
    });
    let end = setup.start();
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    let made = checked(setup.go_on());
    assert_eq!(
        (made.not_noticed, made.not_looked_at),
        (all_missed(), vec![])
    );
    assert_eq!(setup.fakes.left(), NOTHING);
}

#[test]
fn a_world_is_ready_and_never_the_live_one() {
    let setup = with_change(BLOCKS);
    // Saving is paused, and that is none of our business.
    let live = &setup.fakes.live;
    run(live.close_gate(&World::Live)).unwrap();
    let people = run(live.everyone(&World::Live)).unwrap();
    checked(setup.start());

    let runs = setup.runs();
    for (number, found) in (1..).zip(&runs) {
        found.is_ready();
        assert_eq!(found.serves, Some(AppVersion::Wish(wish().version)));
        assert_eq!(found.people.len(), 2);
        let files: Vec<_> = found.files.keys().map(String::as_str).collect();
        let (home, tasks) = ("pages/home.php", "pages/tasks.php");
        let (notes, more) = ("pages/notes.php", "pages/more.php");
        let expected = match number {
            1 | 2 => vec![home, tasks],
            // Without the first block, and without the second one.
            5 => vec![home, more, tasks],
            6 => vec![home, notes, tasks],
            _ => vec![home, more, notes, tasks],
        };
        assert_eq!(files, expected, "run {number}");
        let is_new = |run: &Run| run.files[tasks] != "one\ntwo\n";
        assert_eq!(is_new(found), !matches!(number, 1 | 2 | 7), "run {number}");
        let state = if number <= 2 {
            WishState::Sorted
        } else {
            WishState::Checking
        };
        assert_eq!(found.state, state);
    }
    assert_eq!(run(live.gate(&World::Live)), Ok(Gate::Closed));
    assert_eq!(run(live.everyone(&World::Live)), Ok(people));
}

#[test]
fn one_world_at_a_time() {
    // A check that is no good, a change that breaks its page, one that fails, and one that works.
    let broken = CODE.replace("Hello", "SYNTAX ERROR");
    let answers = vec![
        check_says(
            1,
            &CHECK.replace("My notes", "home").replace("Hello", "home"),
        ),
        check_says(2, CHECK),
        code_says(1, &broken),
        code_says(2, &CODE.replace("Hello", "Bye")),
        code_says(3, BLOCKS),
    ];
    let setup = Setup::new(app(), answers, honest);
    checked(setup.start());
    let runs = setup.runs();
    // One, two, none, one, two, and one for each of four blocks.
    assert_eq!((runs.len(), setup.worlds()), (10, 11));
    let worlds: BTreeSet<_> = runs.iter().map(|found| &found.world).collect();
    assert_eq!(worlds.len(), runs.len());
    for found in &runs {
        assert_eq!(found.machines, 2);
    }
    assert_eq!(setup.fakes.left(), NOTHING);
}

#[test]
fn a_page_without_an_end_is_a_failed_try() {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE), code_says(2, CODE)];
    let setup = Setup::new(app(), answers, honest);
    let slow = Slow::new(&setup, &[100, 0, FOR_EVER, 100]);
    checked(run(setup.builder_over(slow).start(wish())));
    // Two without the wish, one that somebody ended, and two for the second try.
    assert_eq!(setup.worlds(), 5);
    assert_eq!(
        setup.asked(),
        ["wish-check 1", "wish-code 1", "wish-code 2"]
    );
    let what = "The test did not end within 120 seconds. The pages are too slow.";
    assert_eq!(part(&setup.questions()[2], "WHAT HAPPENED"), as_part(what));
    assert_eq!(setup.fakes.left(), NOTHING);
}

/// A check that is no good, a good one, a change that fails, and one that works.
fn story_with(change: &str) -> Setup {
    let answers = vec![
        check_says(
            1,
            &CHECK.replace("My notes", "home").replace("Hello", "home"),
        ),
        check_says(2, CHECK),
        code_says(1, &CODE.replace("Hello", "Bye")),
        code_says(2, change),
    ];
    Setup::new(app(), answers, honest)
}

/// With one block, because trouble may leave out the runs without a block.
fn story() -> Setup {
    story_with(CODE)
}

#[test]
fn our_own_trouble_uses_no_try() {
    trouble_everywhere(story, &OURS, true);
    // The machine cannot be reached after the change is written. The change is not at fault.
    let setup = with_change(&CODE.replace("Hello", "Hello\nUNPLUGGED"));
    let end = setup.start();
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    assert_eq!(setup.fakes.left(), NOTHING);
    checked(setup.go_on());
    assert_eq!(
        setup.asked(),
        ["wish-check 1", "wish-code 1", "wish-code 1"]
    );
    // One visit that fails is no reason to wait.
    let setup = story();
    setup.after_run(4, |setup| setup.break_runs(2));
    checked(setup.start());
    assert_eq!(setup.runs().len(), 8);
}

#[test]
fn a_full_server_means_later() {
    trouble_everywhere(story, &FULL, true);
}

#[test]
fn a_crash_changes_nothing() {
    crash_everywhere(|| story_with(BLOCKS));
    trouble_everywhere(story, &LOST, false);

    let setup = with_change(CODE);
    let end = setup.start();
    checked(end.clone());
    let asked = setup.asked();
    // It has ended, so it only says how.
    assert_eq!(setup.go_on(), end);
    assert_eq!((setup.asked(), setup.runs().len()), (asked, 4));
}

#[test]
fn a_wish_is_built_only_once() {
    use yours_core::ports::ledger::LedgerError::AlreadyThere;
    let setup = with_change(CODE);
    assert_eq!(setup.go_on(), Err(NotYet::NoSuchWish));
    checked(setup.start());
    assert_eq!(setup.start(), Err(NotYet::Ledger(AlreadyThere)));
    assert_eq!(setup.asked().len(), 2);

    // Somebody clicks while it is still running.
    let setup = with_change(CODE);
    setup.after_run(1, super::trouble::crash_in_a_world);
    let builder = setup.builder();
    let mut works = Box::pin(builder.start(wish()));
    assert!(super::trouble::soon(works.as_mut()).is_none());
    let version = wish().version;
    assert_eq!(run(builder.go_on(&version)), Err(NotYet::Running));
    drop(works);
    checked(run(builder.go_on(&version)));
}

/// Any failure of the rest means that the check notices the block.
#[test]
fn a_block_run_that_cannot_be_judged_counts_as_noticed() {
    let answers = vec![check_says(1, CHECK), code_says(1, BLOCKS)];
    let setup = Setup::new(app(), answers, |number, run| match number {
        6 => Err(CheckError::BadCheck {
            why: "One label is set twice.".to_owned(),
        }),
        _ => honest(number, run),
    });
    let made = checked(setup.start());
    assert_eq!(made.not_noticed, all_missed()[1..]);
}
