//! A wish is written down before anybody works on it. The page that takes it can wait for that, and for
//! nothing else.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use crate::build::{Doing, End, Look, NewWish, NotYet, Settings};
use std::sync::Arc;
use yours_core::operation::{NoHook, Operation};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_testkit::build::{built, operation, version, wish as version_of};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::run;

fn story() -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
    Setup::new(app(), answers, honest)
}

fn take(setup: &Setup) -> Result<(), NotYet> {
    run(setup.builder().take(wish()))
}

/// All rows about wishes, without the failures that a test has planned.
fn rows(setup: &Setup) -> (Vec<VersionRecord>, Option<Operation>) {
    let ledger = setup.fakes.ledger.open_again();
    let versions = run(ledger.versions()).unwrap();
    let wish = run(ledger.operation(&operation("notes"))).unwrap();
    (versions, wish)
}

#[test]
fn taking_a_wish_only_writes_it_down() {
    let setup = story();
    let wish = NewWish {
        parent: version_of("colours"),
        ..wish()
    };
    let builder = setup.builder();
    assert_eq!(run(builder.take(wish.clone())), Ok(()));
    let in_line = Look::Working {
        since: wish.at,
        doing: Doing::Nothing,
        try_number: 1,
        asks_if_okay: true,
    };
    assert_eq!(run(builder.look(&wish.version)), Ok(in_line));
    assert_eq!(run(builder.waiting()), Ok(vec![wish.version.clone()]));
    // The first step writes the same row, but that can be an hour later.
    let row = VersionRecord {
        id: wish.version,
        parent: wish.parent,
        family: wish.family,
        author: wish.author,
        words: wish.words,
        state: WishState::Asked,
        sharing: Sharing::Private,
        cannot_start: false,
        build: None,
    };
    assert_eq!(rows(&setup).0, [row]);
    assert_eq!(setup.asked(), NOTHING);
    assert_eq!(setup.fakes.left(), NOTHING);
}

#[test]
fn a_wish_that_was_taken_costs_as_much_as_one_that_was_started() {
    let bill = |setup: &Setup| {
        let spent = setup.fakes.model.spent_micro_dollars();
        let runs = setup.runs().len();
        (setup.questions(), spent, runs, rows(setup).0)
    };
    let started = story();
    let end = started.start();
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");

    let taken = story();
    take(&taken).unwrap();
    // The program comes back with other settings. A wish keeps those that it was taken with.
    let new_settings = Settings {
        model: "another-model".to_owned(),
        max_answer_tokens: 9,
    };
    let builder = taken.builder_with(Arc::new(NoHook), new_settings);
    assert_eq!(run(builder.go_on(&wish().version)), end);
    assert_eq!(bill(&taken), bill(&started));
}

/// A second click comes later than the first one, maybe much later.
#[test]
fn the_same_wish_again_changes_nothing() {
    let setup = story();
    let again = |when: &str| {
        let before = rows(&setup);
        assert_eq!(take(&setup), Ok(()), "{when}");
        assert_eq!(rows(&setup), before, "{when}");
    };
    take(&setup).unwrap();
    again("nobody has begun");

    // While somebody works on it, in every state that it has then.
    let builder = Arc::new(setup.builder());
    for number in 1..=4 {
        let builder = builder.clone();
        setup.after_run(number, move |setup| {
            let before = rows(setup);
            assert_eq!(run(builder.take(wish())), Ok(()), "in run {number}");
            assert_eq!(rows(setup), before, "in run {number}");
        });
    }
    let end = run(builder.go_on(&wish().version));
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
    assert_eq!(setup.runs().len(), 4);
    again("it has passed its test");

    for state in [WishState::Trying, WishState::Accepted, WishState::Refused] {
        let row = VersionRecord {
            state,
            build: built("notes").build,
            ..setup.record(&wish().version)
        };
        run(setup.fakes.ledger.save_version(&row)).unwrap();
        again(&format!("{state:?}"));
    }
}

/// First the row, then the operation. In the other order, somebody could work on a wish that no page knows.
#[test]
fn half_a_wish_is_none() {
    let setup = story();
    let faults = &setup.fakes.ledger.faults;
    let builder = setup.builder();
    let id = wish().version;
    let is_none = |when: &str| {
        assert_eq!(run(builder.waiting()), Ok(vec![]), "{when}");
        assert_eq!(run(builder.look(&id)), Err(NotYet::NoSuchWish), "{when}");
        assert_eq!(run(builder.go_on(&id)), Err(NotYet::NoSuchWish), "{when}");
    };
    faults.next(LedgerCall::Save, LedgerFault::Fails);
    assert!(run(builder.take(wish())).is_err());
    assert_eq!(rows(&setup), (vec![], None));
    is_none("nothing is written");

    faults.next(LedgerCall::SaveOperation, LedgerFault::Fails);
    assert!(run(builder.take(wish())).is_err());
    let (versions, operation) = rows(&setup);
    let states: Vec<_> = versions.iter().map(|row| row.state).collect();
    assert_eq!((&states[..], operation), (&[WishState::Asked][..], None));
    is_none("only the row is written");

    // The person sends the same form again.
    assert_eq!(run(builder.take(wish())), Ok(()));
    assert_eq!(run(builder.waiting()), Ok(vec![id]));
}

/// Nobody can say what became of a wish when the ledger fails. The page says "Send it again: it counts only
/// once", so that has to be true.
#[test]
fn after_trouble_with_the_ledger_the_same_wish_counts_once() {
    let undisturbed = story();
    take(&undisturbed).unwrap();
    // An update has not made a new version of it yet, and it is in use.
    let accepted = VersionRecord {
        state: WishState::Accepted,
        ..built("notes")
    };
    let mut happened = 0;
    for call in [
        LedgerCall::Read,
        LedgerCall::Save,
        LedgerCall::ReadOperation,
        LedgerCall::SaveOperation,
    ] {
        for fault in [
            LedgerFault::Fails,
            LedgerFault::FailsButDone,
            LedgerFault::Damaged,
        ] {
            let what = format!("{fault:?} at {call:?}");
            let setup = story();
            let faults = &setup.fakes.ledger.faults;
            faults.next(call, fault);
            let first = take(&setup);
            assert_eq!(first.is_err(), faults.left() == 0, "{what}: {first:?}");
            happened += usize::from(first.is_err());
            // The plan may still be there, if `take` has no such call.
            while faults.left() > 0 {
                let _ = run(setup.fakes.ledger.versions());
                let _ = run(setup.fakes.ledger.open_operations());
            }
            assert_eq!(take(&setup), Ok(()), "{what}");
            assert_eq!(rows(&setup), rows(&undisturbed), "{what}");

            // Long after that. "I can't read it" is not "it is not there".
            run(setup.fakes.ledger.save_version(&accepted)).unwrap();
            let before = rows(&setup);
            faults.next(call, fault);
            let _ = take(&setup);
            assert_eq!(rows(&setup), before, "{what}, for an accepted one");
        }
    }
    // Two rows have to be written, and one has to be read.
    assert!(happened >= 9, "only {happened} failures happened");
}

#[test]
fn whoever_came_first_is_first() {
    let setup = story();
    let builder = setup.builder();
    // The names sort the other way round.
    let sent = ["c", "b", "a"].map(version);
    for version in &sent {
        let version = version.clone();
        assert_eq!(run(builder.take(NewWish { version, ..wish() })), Ok(()));
    }
    assert_eq!(run(builder.waiting()), Ok(sent.to_vec()));
}
