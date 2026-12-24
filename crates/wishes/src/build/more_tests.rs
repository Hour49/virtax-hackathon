//! What the tests of #38 leave open: a wish that waits, and one that somebody takes back.

use super::steps::{Asked, plan};
use super::{Builder, NewWish, NotYet, Ports, Role, Settings};
use serde_json::json;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::{Context, Waker};
use yours_core::formats::check::{Check, FailureReason::NotFound};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{
    NoHook, Operation, OperationState, Outcome, Resume, Runner, StepState,
};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::model::ModelError;
use yours_core::ports::versions::{CheckError, CheckRun, StepRun};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::WishState;
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{family, file, operation, person, release, school_time, version};
use yours_testkit::fleet::{FakeFleet, FleetCall, FleetFault};
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::FakeLive;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

const CHECK: &str = r#"{"says":"It looks for a new page.","check":{"version":1,
"names":{"links":["My notes"],"headings":["My notes"],"labels":[],"records":[]},"scenes":[{"as":"teacher-1",
"steps":[{"open":"/"},{"follow":{"link":"My notes"}},{"expect_count":{"in":{"heading":"My notes"},"exactly":0}}]}]}}"#;

/// A builder and its fakes. An app with one page is live, and it has no link to the notes.
struct Setup {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    fleet: Arc<FakeFleet>,
    model: Arc<FakeModel>,
    builder: Builder,
    /// All that was there before the first wish.
    before: Vec<String>,
}

fn setup() -> Setup {
    with_runs(&[("wish-check", 1, CHECK)], |_, check| {
        without_the_wish(check)
    })
}

fn without_the_wish(check: &Check) -> Result<CheckRun, CheckError> {
    Ok(check_run(check, &[(1, 2, NotFound)]).unwrap())
}

/// `judge` gets the number of each run, from 1. The first two are the ones without the wish.
fn with_runs(
    answers: &[(&str, u8, &str)],
    judge: impl Fn(u8, &Check) -> Result<CheckRun, CheckError> + Send + Sync + 'static,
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
    let model = Arc::new(FakeModel::new(answers.collect()));
    let runs = AtomicU8::new(1);
    let checks =
        FakeChecks::new(move |check, _, _| judge(runs.fetch_add(1, Ordering::Relaxed), check));
    let ports = Ports {
        model: model.clone(),
        checks: Arc::new(checks),
        fleet: fleet.clone(),
        workspace: platform.clone(),
        dialer: platform.clone(),
        store: live.clone(),
        release: live,
        ledger: ledger.clone(),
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
    }
}

impl Setup {
    fn state(&self) -> WishState {
        let row = run(self.ledger.version(&wish().version));
        row.unwrap().unwrap().state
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
    let why = "check-1: the service is busy".to_owned();
    assert_eq!(run(start), Err(NotYet::Later { why }));
    assert_eq!(setup.state(), WishState::Asked);

    // A step that another program wrote in another form. Nobody pays for a question then.
    let asked = setup.model.asked();
    let other = StepState::Done(json!({ "app": 7 }));
    run(setup.ledger.set_step(&operation("notes"), 0, &other)).unwrap();
    let why = setup.go_on();
    assert!(why.starts_with("check-1: app: "), "{why}");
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
