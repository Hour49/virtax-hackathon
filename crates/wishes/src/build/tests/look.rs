//! How a wish stands, for its page. A page asks every ten seconds, also while somebody works on the wish.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Setup, check_says, honest, okay_says, wish};
use super::support::{NOTHING, app, settings};
use super::trouble::{crash_in_a_world, soon};
use crate::build::{Builder, Doing, End, Look, NewWish, No, NotYet, Ports};
use serde_json::json;
use std::pin::pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Waker};
use yours_core::Answer;
use yours_core::ids::OperationId;
use yours_core::operation::{
    Go, Hook, Moment, NoHook, Operation, OperationState, Runner, StepState,
};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_core::time::Time;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{at, built, operation, school_time, version};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::orders::Turns;
use yours_testkit::run;

/// The clock says something else since then.
fn sent() -> Time {
    at(school_time().seconds() - 240)
}

fn sent_wish() -> NewWish {
    NewWish {
        at: sent(),
        ..wish()
    }
}

fn working(doing: Doing, try_number: u8) -> Look {
    Look::Working {
        since: sent(),
        doing,
        try_number,
        asks_if_okay: true,
    }
}

/// How a page calls the time before the test, until somebody says if the wish is okay. A text, so that this can be built
/// before the program has it.
const IS_IT_OKAY: &str = "AsksIfOkay";

/// The first test is no test, and the first code fails the second one. The second code has two parts.
fn long_story() -> Setup {
    let empty = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nEND\nDONE\n";
    let two_parts = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nHello\nEND\nNEW pages/more.php\nCONTENT\nmore\nEND\nDONE";
    let answers = vec![
        check_says(1, "I can't test this."),
        check_says(2, CHECK),
        code_says(1, empty),
        code_says(2, two_parts),
    ];
    Setup::new(app(), answers, honest)
}

/// A page that stays open. The program that works on the wish answers it, too.
#[derive(Default)]
struct Page {
    program: OnceLock<Arc<Builder>>,
    /// At each moment of the runner, each question and each run of the test.
    seen: Mutex<Vec<(String, Look)>>,
}

impl Page {
    fn looks(&self, when: String) {
        let program = self.program.get().unwrap();
        // It never hears "running".
        let look = run(program.look(&wish().version)).unwrap();
        self.seen.lock().unwrap().push((when, look));
    }

    fn seen(&self) -> Vec<(String, Look)> {
        self.seen.lock().unwrap().clone()
    }
}

impl Hook for Page {
    fn at(&self, moment: &Moment<'_>) -> Go {
        self.looks(format!("{} {:?}", moment.step, moment.when));
        Go::On
    }
}

struct Watched {
    model: Arc<FakeModel>,
    page: Arc<Page>,
}

impl Model for Watched {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        let when = format!("{} {}", question.prompt, question.try_number);
        self.page.looks(when);
        self.model.ask(question)
    }
}

/// Takes the wish and works on it to its end, while a page is open.
fn followed(setup: &Setup) -> (Result<End, NotYet>, Vec<(String, Look)>) {
    let page = Arc::<Page>::default();
    for number in 1..=20 {
        let page = page.clone();
        setup.after_run(number, move |_| page.looks(format!("run {number}")));
    }
    let model = Watched {
        model: setup.fakes.model.clone(),
        page: page.clone(),
    };
    let ports = Ports {
        model: Arc::new(model),
        ..setup.fakes.ports(setup.checks(), page.clone())
    };
    let program = Arc::new(Builder::new(ports, settings()).unwrap());
    assert!(page.program.set(program.clone()).is_ok());
    run(program.take(sent_wish())).unwrap();
    page.looks("taken".to_owned());
    let end = run(program.go_on(&wish().version));
    page.looks("ended".to_owned());
    (end, page.seen())
}

#[test]
fn a_page_shows_what_is_done_with_the_wish() {
    let (end, seen) = followed(&long_story());
    let at_work = |when: &str| {
        // `wish-okay` has a test of its own.
        let words = ["taken", "wish-check", "wish-code", "run "];
        words.iter().any(|word| when.starts_with(word))
    };
    let seen: Vec<_> = seen
        .iter()
        .filter(|(when, _)| at_work(when))
        .map(|(when, look)| (when.as_str(), look.clone()))
        .collect();
    let expected = [
        ("taken", working(Doing::Nothing, 1)),
        ("wish-check 1", working(Doing::WritesTest, 1)),
        ("wish-check 2", working(Doing::WritesTest, 2)),
        // Without the wish, the test has to fail, twice.
        ("run 1", working(Doing::WritesTest, 2)),
        ("run 2", working(Doing::WritesTest, 2)),
        ("wish-code 1", working(Doing::WritesCode, 1)),
        ("run 3", working(Doing::RunsTest, 1)),
        ("wish-code 2", working(Doing::WritesCode, 2)),
        // With it, the test has to pass, twice. Then once more without each of the two parts.
        ("run 4", working(Doing::RunsTest, 2)),
        ("run 5", working(Doing::RunsTest, 2)),
        ("run 6", working(Doing::RunsTest, 2)),
        ("run 7", working(Doing::RunsTest, 2)),
    ];
    assert_eq!(seen, expected);
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
}

/// It is the last question about a wish, and a page has no words of its own for it. "It is built again" would be wrong.
#[test]
fn while_the_ai_says_what_it_decided_the_page_is_about_the_test() {
    let (_, seen) = followed(&long_story());
    let mut asked = seen
        .iter()
        .filter(|(when, _)| when.starts_with("wish-cards"));
    let expected = ("wish-cards 1".to_owned(), working(Doing::RunsTest, 2));
    assert_eq!(asked.next(), Some(&expected));
    assert_eq!(asked.next(), None);
}

/// How far a wish is: is it okay, the test, the code, the end. In each of the first three, the number of the try.
fn place(look: &Look) -> (&'static str, u8) {
    match look {
        Look::Working {
            doing, try_number, ..
        } => match format!("{doing:?}").as_str() {
            "Nothing" => ("nothing", *try_number),
            IS_IT_OKAY => ("okay", *try_number),
            "WritesTest" => ("test", *try_number),
            "WritesCode" | "RunsTest" => ("code", *try_number),
            other => panic!("{other}"),
        },
        Look::Ended(_) => ("end", 1),
    }
}

/// The first two answers to "Is it okay?" are none.
#[test]
fn a_page_says_that_we_ask_if_the_wish_is_okay() {
    let answers = vec![
        okay_says(1, "Sorry."),
        okay_says(2, "Sorry."),
        okay_says(3, r#"{"answer":"okay"}"#),
        check_says(1, r#"{"no":"scripts"}"#),
    ];
    let (end, seen) = followed(&Setup::new(app(), answers, honest));
    assert_eq!(end, Ok(End::No(No::Scripts)));
    let asked = seen.iter().filter(|(when, _)| when.starts_with("wish-"));
    let asked: Vec<_> = asked
        .map(|(when, look)| (when.as_str(), place(look)))
        .collect();
    let expected = [
        ("wish-okay 1", ("okay", 1)),
        ("wish-okay 2", ("okay", 2)),
        ("wish-okay 3", ("okay", 3)),
        // The tries of the test are its own.
        ("wish-check 1", ("test", 1)),
    ];
    assert_eq!(asked, expected);
}

/// Also in the short moments between two steps. A try that isn't needed any more is a step too, and "try 3 of
/// 3" would frighten somebody whose wish is as good as built.
#[test]
fn a_page_never_goes_back_and_names_no_try_that_there_was_not() {
    let bad = |says: fn(u8, &str) -> Recording| [1, 2, 3].map(|number| says(number, "Sorry."));
    let not_okay = Setup::new(app(), bad(okay_says).into(), honest);
    let no_test = Setup::new(app(), bad(check_says).into(), honest);
    let no_code = [&[check_says(1, CHECK)][..], &bad(code_says)].concat();
    let no_code = Setup::new(app(), no_code, honest);
    let (okay, test) = (("okay", 1), ("test", 1));
    let stories: [(Setup, &[(&str, u8)]); 4] = [
        (
            long_story(),
            &[okay, test, ("test", 2), ("code", 1), ("code", 2)],
        ),
        (not_okay, &[okay, ("okay", 2), ("okay", 3)]),
        (no_test, &[okay, test, ("test", 2), ("test", 3)]),
        (
            no_code,
            &[okay, test, ("code", 1), ("code", 2), ("code", 3)],
        ),
    ];
    for (setup, expected) in stories {
        let (_, seen) = followed(&setup);
        let mut places: Vec<_> = seen.iter().map(|(_, look)| place(look)).collect();
        places.dedup();
        let expected = [&[("nothing", 1)], expected, &[("end", 1)]].concat();
        assert_eq!(places, expected, "{seen:#?}");
        // Reading the app takes a while, and then somebody has begun.
        let begun = seen.iter().find(|(when, _)| when == "app Started");
        assert_eq!(place(&begun.unwrap().1), okay);
    }
}

#[test]
fn an_open_page_changes_nothing() {
    let (alone, watched) = (long_story(), long_story());
    let end = alone.start_with(sent_wish());
    let (seen_end, _) = followed(&watched);
    assert_eq!(seen_end, end);
    for setup in [&alone, &watched] {
        assert_eq!(setup.fakes.left(), NOTHING);
    }
    let bill = |setup: &Setup| {
        (
            setup.all_questions(),
            setup.fakes.model.spent_micro_dollars(),
        )
    };
    assert_eq!(bill(&watched), bill(&alone));

    // It writes nothing at all: these two failures wait for the next write.
    let faults = &watched.fakes.ledger.faults;
    faults.next(LedgerCall::Save, LedgerFault::Fails);
    faults.next(LedgerCall::SaveOperation, LedgerFault::Fails);
    let builder = watched.builder();
    assert_eq!(
        run(builder.look(&wish().version)),
        Ok(Look::Ended(end.unwrap()))
    );
    assert_eq!(faults.left(), 2);
}

#[test]
fn a_page_says_how_the_wish_ended() {
    let no = r#"{"no":"scripts"}"#;
    let bad = "Sorry.";
    let good = vec![check_says(1, CHECK), code_says(1, CODE)];
    let no_check = vec![check_says(1, bad), check_says(2, bad), check_says(3, bad)];
    let no_code = [
        vec![check_says(1, CHECK)],
        vec![code_says(1, bad), code_says(2, bad), code_says(3, bad)],
    ];
    for (answers, no) in [
        (good, None),
        (vec![check_says(1, no)], Some(No::Scripts)),
        (no_check, Some(No::NoCheck)),
        (no_code.concat(), Some(No::NoCode)),
    ] {
        let setup = Setup::new(app(), answers, honest);
        let builder = setup.builder();
        run(builder.take(sent_wish())).unwrap();
        let end = run(builder.go_on(&wish().version)).unwrap();
        match &no {
            Some(no) => assert_eq!(end, End::No(no.clone())),
            None => assert!(matches!(end, End::Checked(_)), "{end:?}"),
        }
        let ended = Ok(Look::Ended(end));
        assert_eq!(run(builder.look(&wish().version)), ended);
        // The trial and the answer to it change the row. They change nothing about how the wish was built.
        for state in [WishState::Trying, WishState::Accepted, WishState::Refused] {
            let row = VersionRecord {
                state,
                build: built("notes").build,
                ..setup.record(&wish().version)
            };
            run(setup.fakes.ledger.save_version(&row)).unwrap();
            assert_eq!(run(builder.look(&wish().version)), ended, "{state:?}");
        }
    }
}

/// After a crash or after trouble, nobody works on it for a while. The page still says how far it is.
#[test]
fn a_page_says_the_same_after_a_restart() {
    let crashed = long_story();
    // The code of the second try is in its first test.
    crashed.after_run(3, crash_in_a_world);
    assert_eq!(soon(crashed.builder().start(sent_wish())), None);
    let look = run(crashed.builder().look(&wish().version));
    assert_eq!(look, Ok(working(Doing::RunsTest, 2)));

    let waits = long_story();
    waits.after_run(3, |setup| {
        setup.fakes.model.faults.next((), ModelError::Busy);
    });
    let end = waits.start_with(sent_wish());
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    let look = run(waits.builder().look(&wish().version));
    assert_eq!(look, Ok(working(Doing::WritesCode, 2)));
}

#[test]
fn what_nobody_took_is_no_wish() {
    let setup = long_story();
    let builder = setup.builder();
    // An update made this version.
    run(setup.fakes.ledger.save_version(&built("again"))).unwrap();
    // Work of another kind is no wish, whatever its name is.
    let work = |id: &str, kind: &str, state| Operation {
        id: operation(id),
        kind: kind.to_owned(),
        input: json!({}),
        steps: vec![],
        state,
    };
    let other = work("fleet-7", "copy-world", OperationState::Open);
    // Somebody took it back by hand.
    let undone = work("undone", "build-wish", OperationState::Undone);
    for operation in [other, undone] {
        run(setup.fakes.ledger.add_operation(&operation)).unwrap();
    }
    for id in ["nobodys", "again", "fleet-7", "undone"] {
        let look = run(builder.look(&version(id)));
        assert_eq!(look, Err(NotYet::NoSuchWish), "{id}");
    }
}

/// "Nobody has begun" would be a guess, and "there is no such wish" would be one, too.
#[test]
fn trouble_is_never_told_as_a_state() {
    let setup = long_story();
    setup.after_run(3, crash_in_a_world);
    assert_eq!(soon(setup.builder().start(sent_wish())), None);
    let look = |setup: &Setup| run(setup.builder().look(&wish().version));
    let is_trouble =
        |look: &Result<Look, NotYet>| matches!(look, Err(NotYet::Ledger(_) | NotYet::Later { .. }));
    let faults = &setup.fakes.ledger.faults;
    // The row says if the code is written or tested, and the operation says all the rest.
    for call in [LedgerCall::Read, LedgerCall::ReadOperation] {
        for fault in [LedgerFault::Fails, LedgerFault::Damaged] {
            faults.next(call, fault);
            let seen = look(&setup);
            assert!(is_trouble(&seen), "{fault:?} at {call:?}: {seen:?}");
            assert_eq!(faults.left(), 0, "{fault:?} at {call:?}");
        }
    }
    assert_eq!(look(&setup), Ok(working(Doing::RunsTest, 2)));
    // A step that another program wrote in another form.
    let (id, other) = (operation("notes"), StepState::Done(json!({ "app": 7 })));
    run(setup.fakes.ledger.set_step(&id, 0, &other)).unwrap();
    let seen = look(&setup);
    assert!(is_trouble(&seen), "{seen:?}");
}

/// Another program than the one that works on it, such as one for the owner.
#[test]
fn a_second_program_sees_the_same() {
    let setup = long_story();
    let first = setup.builder_with(Arc::new(NoHook), settings());
    run(first.take(sent_wish())).unwrap();
    let seen = Arc::new(Mutex::new(vec![]));
    let sees = seen.clone();
    setup.after_run(3, move |setup| {
        let look = run(setup.builder().look(&wish().version));
        sees.lock().unwrap().push(look);
    });
    run(first.go_on(&wish().version)).unwrap();
    let expected = [Ok(working(Doing::RunsTest, 1))];
    assert_eq!(*seen.lock().unwrap(), expected);
}

/// The books of the runner. They answer only when they are let go.
struct SlowLog {
    ledger: Arc<FakeLedger>,
    turns: Turns,
}

impl OperationLog for SlowLog {
    fn add_operation<'a>(&'a self, operation: &'a Operation) -> Answer<'a, (), LedgerError> {
        self.ledger.add_operation(operation)
    }
    fn set_step<'a>(
        &'a self,
        operation: &'a OperationId,
        step: usize,
        state: &'a StepState,
    ) -> Answer<'a, (), LedgerError> {
        self.ledger.set_step(operation, step, state)
    }
    fn set_state<'a>(
        &'a self,
        operation: &'a OperationId,
        state: OperationState,
    ) -> Answer<'a, (), LedgerError> {
        self.ledger.set_state(operation, state)
    }
    fn operation<'a>(&'a self, id: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError> {
        Box::pin(async move {
            self.turns.turn("operation").await;
            self.ledger.operation(id).await
        })
    }
    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        self.ledger.open_operations()
    }
}

/// The trial asks the builder how the wish ended, and only one may ask that at a time. If a page did it too, the
/// trial would hear "running" now and then.
#[test]
fn an_open_page_is_in_nobodys_way() {
    let setup = long_story();
    let end = setup.start_with(sent_wish()).unwrap();
    let log = Arc::new(SlowLog {
        ledger: setup.fakes.ledger.clone(),
        turns: Turns::default(),
    });
    log.turns.hold(true);
    let ports = Ports {
        runner: Arc::new(Runner::new(log.clone(), Arc::new(NoHook))),
        ..setup.fakes.ports(setup.checks(), Arc::new(NoHook))
    };
    let builder = Builder::new(ports, settings()).unwrap();
    let id = wish().version;
    let mut trial = pin!(builder.go_on(&id));
    let mut context = Context::from_waker(Waker::noop());
    assert!(trial.as_mut().poll(&mut context).is_pending());
    let look = soon(builder.look(&id));
    assert_eq!(look, Some(Ok(Look::Ended(end.clone()))));
    log.turns.hold(false);
    assert_eq!(run(trial), Ok(end));
}
