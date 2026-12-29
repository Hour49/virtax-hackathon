//! What the tests of #38 leave open: a wish that waits, one that somebody takes back, and what the writer
//! of the code learns after trouble with the check.

use super::steps::{Asked, plan};
use super::{Builder, End, Misses, NewWish, No, NotYet, OwnerChecks, Ports, Settings};
use crate::owner::ForOwner;
use crate::versions::Machines;
use serde_json::json;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::{Context, Waker};
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::check::Check;
use yours_core::formats::check::FailureReason::{AmbiguousTarget, NotFound, RequestFailed};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::MachineId;
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{
    NoHook, Operation, OperationState, Outcome, Resume, Runner, StepState,
};
use yours_core::ports::fleet::{Fleet, Retire, TestWorld};
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, PageRequest};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::StoreError;
use yours_core::ports::model::{ModelError, Question};
use yours_core::ports::updates::NewRelease;
use yours_core::ports::versions::{CheckError, CheckRun, StepRun, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{
    family, file, operation, person, release, school_time, version, wish as version_of,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, FleetCall, FleetFault};
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::FakeLive;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;

const CHECK: &str = r#"{"says":"It looks for a new page.","check":{"version":1,
"names":{"links":["My notes"],"headings":["My notes"],"labels":[],"records":[]},"scenes":[{"as":"teacher-1",
"steps":[{"open":"/"},{"follow":{"link":"My notes"}},{"expect_count":{"in":{"heading":"My notes"},"exactly":0}}]}]}}"#;

const CHANGE: &str = "CHANGE 1\nNEW pages/notes.php\nCONTENT\nMy notes\nEND\nDONE\n";

/// A builder and its fakes. An app with one page is live, and it has no link to the notes.
struct Setup {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    fleet: Arc<FakeFleet>,
    model: Arc<FakeModel>,
    dialer: Arc<CutOff>,
    releases: Arc<FakeReleases>,
    builder: Builder,
    /// All that was there before the first wish.
    before: Vec<String>,
}

fn setup() -> Setup {
    with_answers(&[("wish-check", 1, CHECK)])
}

/// The prompt, the try and the reply. The runs with the wish reach no step.
fn with_answers(answers: &[(&str, u8, &str)]) -> Setup {
    with_runs(answers, |number, check| {
        let mut run = without_the_wish(check)?;
        if number > 2 {
            run.steps.fill(StepRun::NotReached);
        }
        Ok(run)
    })
}

fn without_the_wish(check: &Check) -> Result<CheckRun, CheckError> {
    Ok(check_run(check, &[(1, 2, NotFound)]).unwrap())
}

fn passes(check: &Check) -> Result<CheckRun, CheckError> {
    Ok(check_run(check, &[]).unwrap())
}

/// `judge` gets the number of each run, from 1. The first two are the ones without the wish.
fn with_runs(
    answers: &[(&str, u8, &str)],
    judge: impl Fn(u8, &Check) -> Result<CheckRun, CheckError> + Send + Sync + 'static,
) -> Setup {
    with_worlds(answers, move |played| judge(played.number, played.check))
}

/// One run of a check.
struct Played<'a> {
    number: u8,
    check: &'a Check,
    world: &'a TestWorld,
    fleet: &'a FakeFleet,
    ledger: &'a FakeLedger,
    /// Somebody has asked for the code.
    is_with_the_wish: bool,
    is_of_the_owner: bool,
}

/// Our own side takes the world away.
impl Played<'_> {
    /// It has only begun. The machine still runs, and the data service refuses it already.
    fn begins_to_go(&self) {
        let row = run(self.ledger.machine(&self.world.app)).unwrap().unwrap();
        let state = MachineState::Retiring;
        run(self.ledger.save_machine(&MachineRecord { state, ..row })).unwrap();
    }

    fn goes(&self) {
        let world = Retire::World(self.world.id.clone());
        run(self.fleet.retire(&world)).unwrap();
    }
}

/// Passes on what the builder sends. So many times first, the machine goes away with its test world before the answer
/// is here.
struct CutOff {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    fleet: Arc<FakeFleet>,
    times: AtomicU8,
}

impl Dialer for CutOff {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let times = self.times.load(Ordering::Relaxed);
            if times == 0 {
                return self.platform.send(machine, request, limits).await;
            }
            self.times.store(times - 1, Ordering::Relaxed);
            let row = self.ledger.machine(machine).await.unwrap().unwrap();
            let World::Test(world) = row.world else {
                panic!("the builder asks the live machine {machine}")
            };
            let taken = self.fleet.retire(&Retire::World(world)).await;
            taken.unwrap();
            let why = "its machine is gone".to_owned();
            Err(DialError::NoAnswer { why })
        })
    }
}

fn played_by(
    judge: impl Fn(&Played<'_>) -> Result<CheckRun, CheckError> + Send + Sync + 'static,
    fleet: &Arc<FakeFleet>,
    ledger: &Arc<FakeLedger>,
    model: &Arc<FakeModel>,
) -> FakeChecks {
    let runs = AtomicU8::new(1);
    let (fleet, ledger, model) = (fleet.clone(), ledger.clone(), model.clone());
    FakeChecks::new(move |check, family, world| {
        let mut asked = model.asked().into_iter();
        judge(&Played {
            number: runs.fetch_add(1, Ordering::Relaxed),
            check,
            world,
            fleet: &fleet,
            ledger: &ledger,
            is_with_the_wish: asked.any(|question| question.prompt == "wish-code"),
            // The check of a wish has a family.
            is_of_the_owner: family.is_none(),
        })
    })
}

fn with_worlds(
    answers: &[(&str, u8, &str)],
    judge: impl Fn(&Played<'_>) -> Result<CheckRun, CheckError> + Send + Sync + 'static,
) -> Setup {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let live = FakeLive::new(School::invented(), release("release-1"));
    let live = Arc::new(live);
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let fleet = Arc::new(fleet.with_live(live.clone()));
    let reference = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
    let source = AppSource::Image { reference };
    let page = file("pages/home.php", "home\n");
    let inside = Inside {
        files: [(page.path, page.content)].into(),
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(PlainApp), inside).unwrap();
    run(async {
        let release = release("release-1");
        let school = fleet.capture_school(&release).await.unwrap();
        let base = fleet.build_base(&release, &source, &school).await;
        base.unwrap();
    });
    let answers = answers.iter();
    let answers =
        answers.map(|(prompt, number, reply)| Recording::new(prompt, reply).on_try(*number));
    let answers = answers.chain([Recording::okay()]);
    let model = Arc::new(FakeModel::new(answers.collect()));
    let dialer = Arc::new(CutOff {
        platform: platform.clone(),
        ledger: ledger.clone(),
        fleet: fleet.clone(),
        times: AtomicU8::new(0),
    });
    let releases = Arc::new(FakeReleases::default());
    let ports = Ports {
        model: model.clone(),
        checks: Arc::new(played_by(judge, &fleet, &ledger, &model)),
        fleet: fleet.clone(),
        connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
        workspace: platform.clone(),
        dialer: dialer.clone(),
        store: live.clone(),
        release: live,
        ledger: ledger.clone(),
        releases: releases.clone(),
        clock,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
    };
    Setup {
        builder: Builder::new(ports, settings()).unwrap(),
        before: platform.everything(),
        platform,
        ledger,
        fleet,
        model,
        dialer,
        releases,
    }
}

fn settings() -> Settings {
    Settings {
        model: "a-model".to_owned(),
        max_answer_tokens: 16_000,
    }
}

fn wish() -> NewWish {
    NewWish {
        version: version("notes"),
        family: family("f7c2"),
        author: person("teacher-1"),
        role: Role::Teacher,
        words: Text::new("Let me keep notes.").unwrap(),
        parent: AppVersion::Main,
        at: school_time(),
    }
}

impl Setup {
    fn state(&self) -> WishState {
        let row = run(self.ledger.version(&wish().version));
        row.unwrap().unwrap().state
    }

    /// The questions that built the wish, without "Is it okay?" before them and the one about cards after them.
    fn asked(&self) -> Vec<Question> {
        let mut asked = self.model.asked();
        asked.retain(|question| !["wish-okay", "wish-cards"].contains(&question.prompt.as_str()));
        asked
    }

    /// The input of the last one of these.
    fn last_input(&self) -> String {
        self.asked().pop().unwrap().input
    }

    /// A version on top of another one, as it is after its wish was accepted.
    fn add_version(&self, id: &str, parent: AppVersion) -> VersionRecord {
        let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\nPage of {id}\nEND\nDONE");
        let machines = Machines::new(&self.fleet, &self.platform, &self.ledger);
        machines.add_version(id, parent, "release-1", &page)
    }

    /// The program ends in the middle of the first `copy_world`: one machine is there, and nobody has
    /// written it down.
    fn crash(&self) {
        let faults = &self.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::Crash);
        let start = pin!(self.builder.start(wish()));
        let mut context = Context::from_waker(Waker::noop());
        assert!(start.poll(&mut context).is_pending());
        assert_ne!(self.platform.everything(), self.before);
    }

    fn go_on(&self) -> String {
        match run(self.builder.go_on(&wish().version)) {
            Err(NotYet::Later { why }) => why,
            other => panic!("{other:?}"),
        }
    }
}

/// The wish may wait for hours, and two machines with it.
#[test]
fn trouble_after_a_crash_leaves_no_world_behind() {
    let setup = setup();
    setup.crash();
    // Now the row cannot be saved, long before the next world.
    let faults = &setup.ledger.faults;
    faults.next(LedgerCall::Save, LedgerFault::Fails);
    let why = "check-1: the ledger failed: a planned failure";
    assert_eq!(setup.go_on(), why);
    assert_eq!(setup.platform.everything(), setup.before);
}

#[test]
fn a_wish_that_waits_says_where_and_why() {
    let setup = setup();
    setup.model.faults.next((), ModelError::Busy);
    let start = setup.builder.start(wish());
    // It takes minutes, so a program has to be able to give it to another thread.
    fn can_move(_: &impl Send) {}
    can_move(&start);
    let why = "okay-1: the service is busy".to_owned();
    assert_eq!(run(start), Err(NotYet::Later { why }));
    assert_eq!(setup.state(), WishState::Asked);

    // A step that another program wrote in another form. Nobody pays for a question then.
    let asked = setup.model.asked();
    let other = StepState::Done(json!({ "app": 7 }));
    run(setup.ledger.set_step(&operation("notes"), 0, &other)).unwrap();
    let why = setup.go_on();
    assert!(why.starts_with("okay-1: app: "), "{why}");
    assert_eq!(setup.model.asked(), asked);
}

#[test]
fn a_wish_that_somebody_took_back_is_gone() {
    let setup = setup();
    setup.crash();
    let id = operation("notes");
    let asked = Asked {
        wish: wish(),
        settings: settings(),
    };
    let steps = plan(&setup.builder.tools, asked);
    let runner = &setup.builder.tools.ports.runner;
    let undone = run(runner.resume(&id, &steps, Resume::Undo));
    assert_eq!(undone, Ok(Outcome::Undone { why: None }));
    assert_eq!(setup.state(), WishState::NotBuilt);
    assert_eq!(setup.platform.everything(), setup.before);
    let gone = run(setup.builder.go_on(&wish().version));
    assert_eq!(gone, Err(NotYet::NoSuchWish));

    // Work of another kind is no wish, whatever its name is.
    let other = Operation {
        id: operation("fleet-7"),
        kind: "copy-world".to_owned(),
        input: json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(setup.ledger.add_operation(&other)).unwrap();
    let nobodys = run(setup.builder.go_on(&version("fleet-7")));
    assert_eq!(nobodys, Err(NotYet::NoSuchWish));
}

/// That is the runner's fault and not the wish's, so it costs no try.
#[test]
fn a_run_with_another_number_of_results_than_steps_counts_for_nothing() {
    for (wrong, results) in [(1, 2), (1, 4), (2, 2), (2, 4)] {
        let setup = with_runs(&[("wish-check", 1, CHECK)], move |number, check| {
            let mut run = without_the_wish(check)?;
            if number == wrong {
                run.steps.resize(results, StepRun::Passed);
            }
            Ok(run)
        });
        let why = format!("check-1: a run has {results} results for 3 steps");
        let end = run(setup.builder.start(wish()));
        assert_eq!(end, Err(NotYet::Later { why }), "run {wrong}");
        assert_eq!(setup.platform.everything(), setup.before);

        // The next runs are right. The same question gets the answer that was kept, and that one is good.
        let why = setup.go_on();
        assert!(why.starts_with("code-1: "), "{why}");
        let mut asked = setup.model.asked();
        asked.retain(|question| question.prompt == "wish-check");
        asked.dedup();
        assert_eq!(asked.len(), 1);
    }
}

/// It would tell the writer of the code what the check expects.
#[test]
fn what_was_wrong_with_a_check_is_in_no_question_about_the_code() {
    let expects = "I expect that Dorian is first.";
    let setup = with_answers(&[("wish-check", 1, expects), ("wish-check", 2, CHECK)]);
    let why = "code-1: the service refused: no recorded reply for the prompt `wish-code`, try 1";
    let later = NotYet::Later {
        why: why.to_owned(),
    };
    assert_eq!(run(setup.builder.start(wish())), Err(later));
    assert_eq!(setup.state(), WishState::Building);
    let input = setup.last_input();
    for text in [expects, "AN EARLIER CHANGE", "WHAT HAPPENED"] {
        assert!(!input.contains(text), "{text}");
    }
}

#[test]
fn a_try_ends_with_what_php_says_and_not_with_a_run_without_a_result() {
    // `php -l` says in both files that something is wrong.
    let two = "CHANGE 1\nNEW pages/a.php\nCONTENT\nSYNTAX ERROR\nEND\nNEW pages/b.php\nCONTENT\nb\nEND\nDONE\n";
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, two),
        ("wish-code", 2, CHANGE),
    ];
    let setup = with_answers(&answers);
    let why = "code-2: a run neither passed nor failed".to_owned();
    assert_eq!(run(setup.builder.start(wish())), Err(NotYet::Later { why }));
    let input = setup.last_input();
    let said = "syntax error in pages/a.php\n";
    let what = format!("WHAT HAPPENED ===\nThe app does not start with this change: {said}{said}");
    assert!(input.ends_with(&what), "{input}");
    assert_eq!(setup.platform.everything(), setup.before);
}

/// Without that check, a change that breaks the earlier wish would count as one that works.
#[test]
fn a_wish_needs_the_check_of_every_earlier_one() {
    let setup = setup();
    let first = setup.add_version("first", AppVersion::Main);
    let second = setup.add_version("second", version_of("first"));
    let retired = |row: &VersionRecord| {
        let row = VersionRecord {
            build: None,
            ..row.clone()
        };
        run(setup.ledger.save_version(&row)).unwrap();
    };
    let on_second = |id: &str| NewWish {
        version: version(id),
        parent: version_of("second"),
        ..wish()
    };
    // The parent goes away while the wish waits for its code: that is an update.
    let waits = run(setup.builder.start(on_second("early")));
    assert!(matches!(waits, Err(NotYet::Later { .. })), "{waits:?}");
    retired(&second);
    let end = run(setup.builder.go_on(&version("early")));
    assert_eq!(end, Ok(End::No(No::Updated)));

    // An older one is gone for good. Nobody pays for a question that leads nowhere.
    run(setup.ledger.save_version(&second)).unwrap();
    retired(&first);
    let asked = setup.model.asked().len();
    let end = run(setup.builder.start(on_second("late")));
    let reason = ForOwner::EarlierCheck;
    let why = "The check of the earlier wish first is gone.".to_owned();
    assert_eq!(end, Ok(End::No(No::Owner { reason, why })));
    assert_eq!(setup.model.asked().len(), asked);
}

/// Somebody did look: without this block, the check cannot even run.
#[test]
fn a_block_that_the_check_cannot_run_without_was_looked_at() {
    let two =
        "CHANGE 1\nNEW pages/a.php\nCONTENT\na\nEND\nNEW pages/b.php\nCONTENT\nb\nEND\nDONE\n";
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, two)];
    let why = "One label is set twice.".to_owned();
    for refused in [CheckError::BadCheck { why }, not_typed()] {
        let setup = with_runs(&answers, move |number, check| match number {
            1 | 2 => without_the_wish(check),
            3 | 4 => passes(check),
            _ => Err(refused.clone()),
        });
        let end = run(setup.builder.start(wish()));
        let Ok(End::Checked(made)) = end else {
            panic!("{end:?}")
        };
        assert_eq!((made.not_noticed, made.not_looked_at), (vec![], vec![]));
    }
}

const NOT_TYPED: &str =
    "Scene 2, step 2: the link is neither in names nor typed by an earlier step.";

fn not_typed() -> CheckError {
    let why = NOT_TYPED.to_owned();
    CheckError::NotTyped { why }
}

/// The change built a field as a list, and the check has to type into it. Other code can repair that, so it costs a try
/// and not the wish. Every other refusal ends the wish: `a_frozen_check_stays_the_same`.
#[test]
fn a_field_that_takes_no_text_uses_up_the_try() {
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, CHANGE),
        ("wish-code", 2, CHANGE),
        ("wish-code", 3, CHANGE),
    ];
    // One run for each try, from run 3 on.
    let refused_until = |last: u8| {
        let setup = with_runs(&answers, move |number, check| match number {
            1 | 2 => without_the_wish(check),
            number if number <= last => Err(not_typed()),
            _ => passes(check),
        });
        let end = run(setup.builder.start(wish()));
        assert_eq!(setup.platform.everything(), setup.before);
        assert_eq!(setup.asked().len(), 4);
        (end, setup)
    };
    let (end, setup) = refused_until(4);
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
    // The runner's words would tell the writer of the code what the check does.
    let what = "WHAT HAPPENED ===\nA field in which people type has to be a text field, and not a list, a box or a \
                group of radio buttons.\n";
    assert!(setup.last_input().ends_with(what), "{}", setup.last_input());

    // No other try comes, so the owner has to see that the check was refused.
    let (end, setup) = refused_until(5);
    let reason = ForOwner::NoTextField;
    let why = NOT_TYPED.to_owned();
    assert_eq!(end, Ok(End::No(No::Owner { reason, why })));
    assert_eq!(setup.state(), WishState::NotBuilt);
}

/// Then the field is one of the app, and the check is wrong. Its writer may read the runner's words.
#[test]
fn a_check_that_types_into_a_list_of_the_app_is_written_again() {
    let answers = [("wish-check", 1, CHECK), ("wish-check", 2, CHECK)];
    let setup = with_runs(&answers, |number, check| match number {
        1 => Err(not_typed()),
        _ => without_the_wish(check),
    });
    let end = run(setup.builder.start(wish()));
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    assert_eq!(setup.state(), WishState::Building);
    let input = &setup.asked()[1].input;
    let what = format!("WHY IT CANNOT BE USED ===\n{NOT_TYPED}\n");
    assert!(input.ends_with(&what), "{input}");
}

const SILENT: &str = "WHAT HAPPENED ===\nWith this change, a request of the test got no whole answer, or one that is \
                      too large. The test ran 3 times.\n";

/// A version can hang up on purpose, or end its own web server, again and again. As our own trouble, that would keep
/// its wish waiting for ever.
#[test]
fn a_change_that_gives_no_answer_uses_its_try() {
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, CHANGE),
        ("wish-code", 2, CHANGE),
    ];
    // The runs from this one on end with these errors. The change is in the app from run 3 on, and `/health` was fine.
    let broken = |first: usize, errors: &[&VisitError]| {
        let errors: Vec<_> = errors.iter().copied().cloned().collect();
        let setup = with_runs(&answers, move |number, check| {
            let at = usize::from(number).checked_sub(first);
            match at.and_then(|at| errors.get(at)) {
                Some(error) => Err(error.clone().into()),
                None if number < 3 => without_the_wish(check),
                None => passes(check),
            }
        });
        let end = run(setup.builder.start(wish()));
        assert_eq!(setup.platform.everything(), setup.before);
        (end, setup.asked().len(), setup)
    };
    let hung_up = DialError::NoAnswer {
        why: "it hung up at Dorian".to_owned(),
    };
    let gone = DialError::NotReached {
        why: "nothing listens after Dorian".to_owned(),
    };
    let silent = [hung_up, gone, DialError::TooLarge].map(VisitError::from);
    let store = VisitError::from(StoreError::Failed {
        why: "the disk is full".to_owned(),
    });

    let [hung_up, gone, too_large] = &silent;
    for errors in [
        [hung_up; 3],
        [gone; 3],
        [too_large; 3],
        [gone, hung_up, too_large],
    ] {
        let (end, asked, setup) = broken(3, &errors);
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        assert_eq!(asked, 3);
        assert!(
            setup.last_input().ends_with(SILENT),
            "{}",
            setup.last_input()
        );
    }

    let waits = |first, errors: [&VisitError; 3], questions| {
        let (end, asked, _) = broken(first, &errors);
        assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
        assert_eq!(asked, questions);
    };
    for error in &silent {
        // It can be our own trouble too, so the same run gets two more chances.
        let (end, asked, _) = broken(3, &[error, error]);
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        assert_eq!(asked, 2);
        // With our own trouble in between, it did not have all of them.
        waits(3, [&store, error, error], 2);
        waits(3, [error, &store, error], 2);
        waits(3, [error, error, &store], 2);
        // Without the change, the app is one that people use.
        waits(1, [error; 3], 1);
    }
    waits(3, [&store; 3], 2);
}

/// The app answered, so this is no hiccup, and one run is enough. Without the change it says nothing about a
/// change.
#[test]
fn a_change_whose_answer_nobody_would_see_uses_its_try() {
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, CHANGE),
        ("wish-code", 2, CHANGE),
    ];
    let not_shown_in = |runs: std::ops::RangeInclusive<u8>| {
        let setup = with_runs(&answers, move |number, check| {
            if runs.contains(&number) {
                let why = "a redirect leaves this view".to_owned();
                return Err(VisitError::NotShown { why }.into());
            }
            if number < 3 {
                without_the_wish(check)
            } else {
                passes(check)
            }
        });
        (run(setup.builder.start(wish())), setup)
    };
    let (end, setup) = not_shown_in(3..=3);
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
    assert_eq!(setup.asked().len(), 3);
    let input = setup.last_input();
    let what = "WHAT HAPPENED ===\nWith this change, nobody would see this answer: a redirect leaves this view\n";
    assert!(input.ends_with(what), "{input}");

    let (end, setup) = not_shown_in(1..=3);
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    assert_eq!(setup.asked().len(), 1);
}

/// Nothing of the version has run before `/health`, so it is not at fault, however often that happens.
#[test]
fn a_change_whose_machine_was_never_there_waits() {
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    let setup = with_runs(&answers, |number, check| match number {
        1 | 2 => without_the_wish(check),
        _ => passes(check),
    });
    for _ in 0..3 {
        let faults = &setup.platform.faults;
        faults.next(PlatformCall::Send, PlatformFault::NotNow);
    }
    let end = run(setup.builder.start(wish()));
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    for _ in 1..3 {
        let why = setup.go_on();
        assert!(why.contains("could not be reached"), "{why}");
        assert_eq!(setup.platform.everything(), setup.before);
    }
    let end = run(setup.builder.go_on(&wish().version));
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
}

/// All that has a result passed. The step without one failed before the wish, so nobody knows if it works now.
#[test]
fn a_run_with_the_wish_needs_a_result_for_every_step() {
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    // With the change, the check runs twice.
    for (wrong, results) in [(3, 2), (3, 4), (4, 2), (4, 4)] {
        let setup = with_runs(&answers, move |number, check| {
            if number < 3 {
                return without_the_wish(check);
            }
            let mut run = passes(check)?;
            if number == wrong {
                run.steps.resize(results, StepRun::Passed);
            }
            Ok(run)
        });
        let why = format!("code-1: a run has {results} results for 3 steps");
        let end = run(setup.builder.start(wish()));
        assert_eq!(end, Err(NotYet::Later { why }), "run {wrong}");
        assert_eq!(setup.platform.everything(), setup.before);
        // No try is used up: the same change is good for the next runs.
        let end = run(setup.builder.go_on(&wish().version));
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
    }
}

/// Each of these counts as paid. As our own trouble, it would be paid again each time that the wish goes on.
#[test]
fn a_paid_question_without_an_answer_uses_up_its_try() {
    // The AI reads none of these words.
    let why = "status 500, words of the service".to_owned();
    for error in [
        ModelError::NoText,
        ModelError::TimedOut,
        ModelError::Lost { why },
    ] {
        let gives_nothing = |setup: &Setup| {
            for _ in 0..3 {
                setup.model.faults.next((), error.clone());
            }
        };
        let [check, code] = [with_runs(&[], |_, check| without_the_wish(check)), setup()];
        // The question about the test has no recorded answer, so this wish waits until then. It is okay already.
        let end = run(check.builder.start(wish()));
        assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
        assert_eq!(check.asked().len(), 1, "{error}");
        gives_nothing(&check);
        let end = run(check.builder.go_on(&wish().version));
        assert_eq!(end, Ok(End::No(No::NoAnswer)), "{error}");
        assert_eq!(check.asked().len(), 1 + 3, "{error}");
        let what = "WHY IT CANNOT BE USED ===\nThere was no answer.\n";
        assert!(check.last_input().ends_with(what), "{}", check.last_input());

        // The question about the code has no recorded answer, so this wish waits until then.
        let end = run(code.builder.start(wish()));
        assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
        let asked = code.model.asked().len();
        gives_nothing(&code);
        let end = run(code.builder.go_on(&wish().version));
        assert_eq!(end, Ok(End::No(No::NoAnswer)), "{error}");
        assert_eq!(code.model.asked().len(), asked + 3, "{error}");
        let what = "WHAT HAPPENED ===\nThere was no answer.\n";
        assert!(code.last_input().ends_with(what), "{}", code.last_input());
    }
}

/// `/health` ran the change, so a machine that is too busy for `php -l`, or has ended, can be its doing.
#[test]
fn a_change_that_keeps_php_from_answering_uses_its_try() {
    let broken = "CHANGE 1\nNEW pages/a.php\nCONTENT\nSYNTAX ERROR\nEND\nDONE\n";
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, broken),
        ("wish-code", 2, CHANGE),
    ];
    let fails = |fault, times| {
        let setup = with_runs(&answers, |number, check| match number {
            1 | 2 => without_the_wish(check),
            _ => passes(check),
        });
        for _ in 0..times {
            setup.platform.faults.next(PlatformCall::Command, fault);
        }
        let end = run(setup.builder.start(wish()));
        assert_eq!(setup.platform.everything(), setup.before);
        (end, setup)
    };
    for fault in [PlatformFault::Lost, PlatformFault::NotNow] {
        let (end, setup) = fails(fault, 3);
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        assert!(
            setup.last_input().ends_with(SILENT),
            "{}",
            setup.last_input()
        );
        // The third run can still say what is wrong.
        let (end, setup) = fails(fault, 2);
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        let said = "The app does not start with this change: syntax error in pages/a.php\n";
        assert!(setup.last_input().ends_with(said), "{}", setup.last_input());
    }
    // Then our own request is wrong.
    let (end, _) = fails(PlatformFault::Refused, 1);
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
}

/// The check can be at fault: without the wish, a missing link hid the step.
#[test]
fn a_person_looks_at_a_target_that_is_still_ambiguous_after_the_last_try() {
    let answers = [
        ("wish-check", 1, CHECK),
        ("wish-code", 1, CHANGE),
        ("wish-code", 2, CHANGE),
        ("wish-code", 3, CHANGE),
    ];
    let setup = with_runs(&answers, |number, check| match number {
        1 | 2 => without_the_wish(check),
        _ => Ok(check_run(check, &[(1, 2, AmbiguousTarget)]).unwrap()),
    });
    let end = run(setup.builder.start(wish()));
    let reason = ForOwner::MoreThanOneFits;
    let why = "Scene 1, step 2: more than one thing on the page fits.".to_owned();
    assert_eq!(end, Ok(End::No(No::Owner { reason, why })));
    // Until then, the writer of the code had its three tries.
    assert_eq!(setup.asked().len(), 4);
    assert_eq!(setup.state(), WishState::NotBuilt);
}

/// It has a link in it, say, or a file of another kind. That stays so until a person changes the app.
#[test]
fn an_app_that_cannot_be_read_is_for_the_owner() {
    let setup = setup();
    let faults = &setup.platform.faults;
    faults.next(PlatformCall::Files, PlatformFault::Refused);
    let end = run(setup.builder.start(wish()));
    assert!(matches!(end, Ok(End::No(No::Owner { .. }))), "{end:?}");
    assert_eq!(setup.state(), WishState::NotBuilt);
    assert_eq!(setup.model.asked(), []);
    assert_eq!(setup.platform.everything(), setup.before);
}

/// Nothing of any wish is in it yet. So this is about us: virtax has called its start off, say, or doesn't take our key.
/// As for the owner, it would end every new wish for as long as it lasts.
#[test]
fn a_main_app_whose_start_is_refused_only_delays_a_new_wish() {
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    for call in [PlatformCall::Fork, PlatformCall::Arrived] {
        let setup = with_runs(&answers, |number, check| match number {
            1 | 2 => without_the_wish(check),
            _ => passes(check),
        });
        setup.platform.faults.next(call, PlatformFault::Refused);
        let end = run(setup.builder.start(wish()));
        assert!(
            matches!(end, Err(NotYet::Later { .. })),
            "{call:?}: {end:?}"
        );
        assert_eq!(setup.model.asked(), [], "{call:?}");
        assert_eq!(setup.platform.everything(), setup.before, "{call:?}");
        let end = run(setup.builder.go_on(&wish().version));
        assert!(matches!(end, Ok(End::Checked(_))), "{call:?}: {end:?}");
    }
}

/// It can be our key or a full disk, and then nobody has to look for a large file.
#[test]
fn a_refusal_of_virtax_is_no_fault_of_the_files() {
    let refused = |call| {
        let setup = setup();
        setup.platform.faults.next(call, PlatformFault::Refused);
        run(setup.builder.start(wish()))
    };
    // No machine starts, so the wish waits.
    let end = refused(PlatformCall::Fork);
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    // It runs, and its files can't be read.
    let end = refused(PlatformCall::Files);
    let Ok(End::No(No::Owner { reason, .. })) = end else {
        panic!("{end:?}")
    };
    assert_eq!(reason, ForOwner::AppNotRead);
}

/// Its code is for the older release, and the test school is the one of the live release.
#[test]
fn a_wish_on_a_version_for_an_older_release_ends_before_the_first_question() {
    let setup = setup();
    let mut parent = setup.add_version("first", AppVersion::Main);
    parent.build.as_mut().unwrap().release = release("release-0");
    run(setup.ledger.save_version(&parent)).unwrap();
    let before = setup.platform.everything();
    let faults = &setup.fleet.faults;
    faults.next(FleetCall::CopyWorld, FleetFault::Full);
    let parent = version_of("first");
    let end = run(setup.builder.start(NewWish { parent, ..wish() }));
    assert_eq!(end, Ok(End::No(No::WaitsForUpdate)));
    assert_eq!(
        No::WaitsForUpdate.to_string(),
        "The app was updated before we could begin with your wish."
    );
    assert_eq!(setup.state(), WishState::NotBuilt);
    assert_eq!(setup.model.asked(), []);
    assert_eq!(setup.platform.everything(), before);
    // Nobody asked for a test world.
    assert_eq!(faults.left(), 1);
}

/// After a crash nobody else knows them, and only the builder removes their test worlds.
#[test]
fn the_wishes_that_wait_can_be_found() {
    let setup = setup();
    let waiting = || run(setup.builder.waiting());
    assert_eq!(waiting(), Ok(vec![]));
    setup.crash();
    // Work of another kind is no wish.
    let other = Operation {
        id: operation("fleet-7"),
        kind: "copy-world".to_owned(),
        input: json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(setup.ledger.add_operation(&other)).unwrap();
    assert_eq!(waiting(), Ok(vec![wish().version]));

    // One that has ended waits no more. Its check was paid for before the crash, so the code is next.
    for _ in 0..3 {
        setup.model.faults.next((), ModelError::NoText);
    }
    let end = run(setup.builder.go_on(&wish().version));
    assert_eq!(end, Ok(End::No(No::NoAnswer)));
    // Only a question about the code has this part.
    let what = "WHAT HAPPENED ===\nThere was no answer.\n";
    assert!(setup.last_input().ends_with(what), "{}", setup.last_input());
    assert_eq!(waiting(), Ok(vec![]));
}

/// Without the wish the check fails, and with it the check passes.
fn as_it_should(played: &Played<'_>) -> Result<CheckRun, CheckError> {
    if played.is_with_the_wish {
        passes(played.check)
    } else {
        without_the_wish(played.check)
    }
}

/// It waits after each of the three times, so it doesn't take the room again at once. Then it is built with the first
/// answers.
fn waits_three_times_and_is_built(setup: &Setup, name: &str) {
    let mut end = run(setup.builder.start(wish()));
    for time in 1..=3 {
        let waits = matches!(end, Err(NotYet::Later { .. }));
        assert!(waits, "{name}, time {time}: {end:?}");
        let there = setup.platform.everything();
        assert_eq!(there, setup.before, "{name}, time {time}");
        end = run(setup.builder.go_on(&wish().version));
    }
    assert!(matches!(end, Ok(End::Checked(_))), "{name}: {end:?}");
    let mut asked = setup.asked();
    asked.dedup();
    let tries: Vec<_> = asked.iter().map(|question| question.try_number).collect();
    assert_eq!(tries, [1, 1], "{name}: a try is used up");
}

/// The live database can need the room of a test world, and then our own side takes the world away in the middle
/// (`yours_updates::switch`). Whatever the test says then, it is no word about the wish.
#[test]
fn a_test_whose_world_is_taken_away_uses_no_try() {
    type Says = fn(&Played<'_>) -> Result<CheckRun, CheckError>;
    let ways: [(&str, Says); 4] = [
        ("its data was refused", |played| {
            played.begins_to_go();
            without_the_wish(played.check)
        }),
        ("a page was cut off", |played| {
            played.goes();
            Ok(check_run(played.check, &[(1, 1, RequestFailed)]).unwrap())
        }),
        ("the next page has no machine", |played| {
            played.goes();
            Err(VisitError::NotATest.into())
        }),
        ("a request got no answer", |played| {
            played.goes();
            let why = "its machine is gone".to_owned();
            Err(VisitError::from(DialError::NoAnswer { why }).into())
        }),
    ];
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    for (name, says) in ways {
        // Two runs without the wish, and then two with it.
        for first in 1..=4 {
            let setup = with_worlds(&answers, move |played| {
                if (first..first + 3).contains(&played.number) {
                    says(played)
                } else {
                    as_it_should(played)
                }
            });
            waits_three_times_and_is_built(&setup, &format!("{name}, run {first}"));
        }
    }
}

/// The same while the app starts with the change in it.
#[test]
fn an_app_whose_world_is_taken_away_while_it_starts_uses_no_try() {
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    let setup = with_worlds(&answers, as_it_should);
    setup.dialer.times.store(3, Ordering::Relaxed);
    waits_three_times_and_is_built(&setup, "at the start");
}

/// The live release has the check of the wish as one of the owner. In the app with the wish it finds nothing, and in the
/// normal app it passes.
fn says_of_the_owners_check(is_taken: bool) -> OwnerChecks {
    let answers = [("wish-check", 1, CHECK), ("wish-code", 1, CHANGE)];
    let runs = AtomicU8::new(0);
    let setup = with_worlds(&answers, move |played| {
        if !played.is_of_the_owner || runs.fetch_add(1, Ordering::Relaxed) > 0 {
            return as_it_should(played);
        }
        if is_taken {
            played.begins_to_go();
        }
        without_the_wish(played.check)
    });
    let answer: serde_json::Value = serde_json::from_str(CHECK).unwrap();
    let check = serde_json::from_value(answer["check"].clone()).unwrap();
    let reference = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
    setup.releases.add(NewRelease {
        id: release("release-1"),
        previous: None,
        app: AppSource::Image { reference },
        migrations: vec![],
        owner_checks: vec![check],
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    });
    match run(setup.builder.start(wish())) {
        Ok(End::Checked(made)) => made.owner_checks,
        other => panic!("{other:?}"),
    }
}

/// Its person would read that the next update won't bring this version along, and nobody has seen that.
#[test]
fn an_owners_check_whose_world_is_taken_away_says_nothing() {
    let fails = OwnerChecks::Fails {
        role: Role::Teacher,
        misses: Misses::Link(Label::new("My notes").unwrap()),
    };
    assert_eq!(says_of_the_owners_check(false), fails);
    assert_eq!(says_of_the_owners_check(true), OwnerChecks::NotTried);
}
