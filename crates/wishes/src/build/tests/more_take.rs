//! What the tests of `take` and `look` leave open.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Run, Setup, check_says, honest, wish};
use super::support::{app, settings};
use super::trouble::At;
use crate::accept::tests::outside::{Outside, Through};
use crate::build::{Builder, Doing, End, Look, NewWish, No, NotYet, Ports};
use crate::owner::ForOwner;
use std::sync::{Arc, Mutex, OnceLock};
use yours_core::operation::{Go, Hook, Moment, NoHook};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::model::ModelError;
use yours_core::ports::versions::CheckError;
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_testkit::build::{built, operation, person, wish as version_of};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::run;

/// The first step of a wish writes its row again, so such a version would be gone with its build.
#[test]
fn a_version_that_is_there_is_never_written_over() {
    let asked_by = |author: &str| VersionRecord {
        state: WishState::Asked,
        author: person(author),
        build: None,
        ..built("notes")
    };
    let by_an_update = VersionRecord {
        author: wish().author,
        ..built("notes")
    };
    let is_taken = |there: &VersionRecord| {
        let setup = Setup::new(app(), vec![], honest);
        run(setup.fakes.ledger.save_version(there)).unwrap();
        let taken = run(setup.builder().take(wish()));
        let operation = run(setup.fakes.ledger.operation(&operation("notes"))).unwrap();
        assert_eq!(taken.is_ok(), operation.is_some());
        (taken, setup.record(&wish().version))
    };
    for there in [by_an_update, asked_by("pupil-1")] {
        let (taken, record) = is_taken(&there);
        assert!(matches!(taken, Err(NotYet::Later { .. })), "{taken:?}");
        assert_eq!(record, there);
    }
    // Half a wish of their own. They have changed their app since then, and send the same form again.
    let half = VersionRecord {
        parent: version_of("colours"),
        ..asked_by("teacher-1")
    };
    let (taken, record) = is_taken(&half);
    assert_eq!(taken, Ok(()));
    assert_eq!((record.parent, record.words), (wish().parent, wish().words));
}

/// Looks at the wish at every moment of the runner.
#[derive(Default)]
struct Page {
    program: OnceLock<Arc<Builder>>,
    seen: Mutex<Vec<Look>>,
}

impl Hook for Page {
    fn at(&self, _: &Moment<'_>) -> Go {
        let look = run(self.program.get().unwrap().look(&wish().version));
        self.seen.lock().unwrap().push(look.unwrap());
        Go::On
    }
}

/// What a page shows of a wish, without repeating, and how the wish ends. `None`: the page says that end.
fn shown(setup: &Setup) -> (Vec<Option<(String, u8)>>, End) {
    let page = Arc::<Page>::default();
    let program = Arc::new(setup.builder_with(page.clone(), settings()));
    assert!(page.program.set(program.clone()).is_ok());
    run(program.take(wish())).unwrap();
    let end = run(program.go_on(&wish().version)).unwrap();
    let seen = page.seen.lock().unwrap();
    let place = |look: &Look| match look {
        Look::Working {
            doing, try_number, ..
        } => Some((format!("{doing:?}"), *try_number)),
        Look::Ended(this) => {
            assert_eq!(*this, end);
            None
        }
    };
    let mut shown: Vec<_> = seen.iter().map(place).collect();
    shown.dedup();
    (shown, end)
}

/// After a "no" and after the last try, the steps that are left have nothing to do. The page stays where it was, and
/// then it says the end.
#[test]
fn a_wish_that_comes_to_nothing_never_goes_back() {
    use Doing::{RunsTest, WritesCode};
    let bad = "Sorry.";
    // Texts, so that this can be built before the program has the step in the middle (spec 11).
    let begins = [
        ("Nothing", 1),
        ("AsksIfOkay", 1),
        ("WritesTest", 1),
        ("WritesTest", 2),
    ];
    let begins = begins.map(|(doing, number)| (doing.to_owned(), number));
    let is_shown = |setup: &Setup, code: &[(Doing, u8)], no: No| {
        let code = code
            .iter()
            .map(|(doing, number)| (format!("{doing:?}"), *number));
        let mut places: Vec<_> = begins.iter().cloned().chain(code).map(Some).collect();
        places.push(None);
        assert_eq!(shown(setup), (places, End::No(no)));
    };

    let answers = vec![check_says(1, bad), check_says(2, r#"{"no":"scripts"}"#)];
    is_shown(&Setup::new(app(), answers, honest), &[], No::Scripts);

    let with_code = |code: &str| {
        let test = [check_says(1, bad), check_says(2, CHECK)];
        let code = [code_says(1, bad), code_says(2, code)];
        [test, code].concat()
    };
    // The first run with the change refuses the test for good.
    let why = || "One label is set twice.".to_owned();
    let setup = Setup::new(app(), with_code(CODE), move |number, run| match number {
        1 | 2 => honest(number, run),
        _ => Err(CheckError::BadCheck { why: why() }),
    });
    let code = [(WritesCode, 1), (WritesCode, 2), (RunsTest, 2)];
    let reason = ForOwner::CheckNotUsable;
    is_shown(&setup, &code, No::Owner { reason, why: why() });

    // The answers are cut off, so nobody tests them.
    let setup = Setup::new(app(), with_code(bad), honest);
    setup.after_run(2, |setup| {
        for _ in 1..=3 {
            setup.fakes.model.faults.next((), ModelError::CutOff);
        }
    });
    let code = [(WritesCode, 1), (WritesCode, 2), (WritesCode, 3)];
    is_shown(&setup, &code, No::NoAnswer);
}

/// A wish can come to its end between the two reads of a page. The steps from before that would name another reason,
/// or none.
#[test]
fn a_wish_that_ends_while_somebody_looks_is_told_as_it_ended() {
    let is_refused = |number: usize, run: &Run| match run.files.contains_key("pages/notes.php") {
        true => Err(CheckError::BadCheck {
            why: "One label is set twice.".to_owned(),
        }),
        false => honest(number, run),
    };
    let story = || {
        let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
        Setup::new(app(), answers, is_refused)
    };
    let end = story().start().unwrap();
    assert!(matches!(end, End::No(No::Owner { .. })), "{end:?}");
    for number in 1.. {
        let setup = story();
        let stop = At::new(number, || Go::Stop);
        let _ = run(setup.builder_with(stop.clone(), settings()).start(wish()));
        if !stop.has_come() {
            assert!(number > 20, "only {number} moments");
            break;
        }
        let (outside, works) = (Arc::<Outside>::default(), setup.clone());
        outside.before(1, move || drop(works.go_on()));
        let ports = Ports {
            ledger: Arc::new(Through(setup.fakes.ledger.clone(), outside)),
            ..setup.fakes.ports(setup.checks(), Arc::new(NoHook))
        };
        let look = run(Builder::new(ports, settings())
            .unwrap()
            .look(&wish().version));
        assert_eq!(look, Ok(Look::Ended(end.clone())), "after moment {number}");
    }
}

/// Somebody can log a text by accident. The reason can quote a row, so it stands only in the value.
#[test]
fn no_text_repeats_a_reason() {
    let secret = || "what somebody wrote".to_owned();
    for not_yet in [
        NotYet::Later { why: secret() },
        LedgerError::Damaged { why: secret() }.into(),
        LedgerError::Failed { why: secret() }.into(),
    ] {
        assert!(format!("{not_yet:?}").contains(&secret()));
        assert!(!not_yet.to_string().contains(&secret()), "{not_yet}");
    }
}

/// `take` reads before it writes, so a failure can come between the two. Then nothing at all is written.
#[test]
fn who_cannot_read_writes_nothing() {
    for call in [LedgerCall::ReadOperation, LedgerCall::Read] {
        let setup = Setup::new(app(), vec![], honest);
        let ledger = &setup.fakes.ledger;
        ledger.faults.next(call, LedgerFault::Fails);
        let new = NewWish {
            parent: version_of("colours"),
            ..wish()
        };
        assert!(run(setup.builder().take(new)).is_err(), "{call:?}");
        assert_eq!(run(ledger.versions()), Ok(vec![]), "{call:?}");
        assert_eq!(run(ledger.open_operations()), Ok(vec![]), "{call:?}");
    }
}

/// The program, with every call to the ledger going through `outside`.
fn builder_through(setup: &Setup, outside: &Arc<Outside>) -> Builder {
    let ports = Ports {
        ledger: Arc::new(Through(setup.fakes.ledger.clone(), outside.clone())),
        ..setup.fakes.ports(setup.checks(), Arc::new(NoHook))
    };
    Builder::new(ports, settings()).unwrap()
}

/// The numbers of the calls that save the row while the wish is worked on.
fn saves(story: fn() -> Setup) -> Vec<usize> {
    let (setup, outside) = (story(), Arc::<Outside>::default());
    run(setup.builder().take(wish())).unwrap();
    run(builder_through(&setup, &outside).go_on(&wish().version)).unwrap();
    let calls = outside.calls().into_iter().enumerate();
    let saves = calls.filter(|(_, name)| *name == "replace_version");
    saves.map(|(number, _)| number).collect()
}

fn checked() -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
    Setup::new(app(), answers, honest)
}

fn changes(setup: &Setup, change: fn(&mut VersionRecord)) -> impl FnOnce() + Send + 'static {
    let ledger = setup.fakes.ledger.clone();
    move || {
        let mut row = run(ledger.version(&wish().version)).unwrap().unwrap();
        change(&mut row);
        run(ledger.save_version(&row)).unwrap();
    }
}

/// Right before the builder writes, and once more before it tries again.
#[test]
fn what_others_change_in_the_row_of_a_wish_in_work_stays() {
    let saves = saves(checked);
    assert!(saves.len() >= 4, "{saves:?}");
    for number in saves {
        let (setup, outside) = (checked(), Arc::<Outside>::default());
        run(setup.builder().take(wish())).unwrap();
        outside.before(
            number,
            changes(&setup, |row| row.sharing = Sharing::OwnerRefused),
        );
        outside.before(number + 2, changes(&setup, |row| row.cannot_start = true));
        let end = run(builder_through(&setup, &outside).go_on(&wish().version));
        assert!(matches!(end, Ok(End::Checked(_))), "{number}: {end:?}");
        let row = setup.record(&wish().version);
        let says = (row.state, row.sharing, row.cannot_start);
        let all = (WishState::Checking, Sharing::OwnerRefused, true);
        assert_eq!(says, all, "{number}");
    }
}

#[test]
fn the_builder_never_takes_the_build_out_of_a_version() {
    for number in saves(checked) {
        let (setup, outside) = (checked(), Arc::<Outside>::default());
        run(setup.builder().take(wish())).unwrap();
        let is_built = |row: &mut VersionRecord| {
            *row = VersionRecord {
                author: wish().author,
                ..built("notes")
            }
        };
        outside.before(number, changes(&setup, is_built));
        let end = run(builder_through(&setup, &outside).go_on(&wish().version));
        assert!(end.is_err(), "{number}: {end:?}");
        assert!(setup.record(&wish().version).build.is_some(), "{number}");
    }
}

/// Two forms with one ID at the same moment: the second one has looked, and found nothing, before the first one
/// was written.
#[test]
fn of_two_wishes_with_one_id_only_one_is_taken() {
    let undisturbed = (checked(), Arc::<Outside>::default());
    run(builder_through(&undisturbed.0, &undisturbed.1).take(wish())).unwrap();
    let calls = undisturbed.1.calls();
    let save = calls.iter().position(|one| *one == "replace_version");
    let (setup, outside) = (checked(), Arc::<Outside>::default());
    let first = setup.builder();
    outside.before(save.unwrap(), move || run(first.take(wish())).unwrap());
    let second = NewWish {
        parent: version_of("colours"),
        ..wish()
    };
    let told = run(builder_through(&setup, &outside).take(second));
    assert_eq!(told, Err(NotYet::Ledger(LedgerError::Changed)));
    assert_eq!(setup.record(&wish().version).parent, wish().parent);
    assert_eq!(run(setup.builder().waiting()), Ok(vec![wish().version]));
}
