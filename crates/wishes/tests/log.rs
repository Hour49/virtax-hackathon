//! What the builder leaves in the log: that the test of a wish ran with its change, and what it said. And when our own side
//! is in trouble: which wish, and what kind of trouble. Never the text of an error, because it can repeat a row, a page or
//! what the AI wrote. Only the one of a release is there: it is about the owner's own files. One test in a process of its
//! own: what `tracing` remembers of a line counts for all threads.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::json;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::formats::check::Check;
use yours_core::formats::check::FailureReason::NotFound;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{NoHook, Runner, StepState};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{CommandResult, DialError, Page};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::StoreError;
use yours_core::ports::model::ModelError;
use yours_core::ports::updates::ReleaseError;
use yours_core::ports::versions::{CheckError, CheckRun, VisitError};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{family, file, operation, person, release, school_time, version};
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault, FakeConnections};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::FakeLive;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;
use yours_wishes::build::{Builder, End, NewWish, NotYet, Ports, Settings};

/// The AI says that this is meant to do harm.
const HARM: &str = "Frighten them all.";
/// Stands in every error and in every answer of the AI here.
const PLANTED: &str = "Dorian at 10.0.0.7";
/// The reason that a fake gives when it fails.
const REASON: &str = "a planned";

const CHECK: &str = r#"{"says":"It looks for a new page.","check":{"version":1,
"names":{"links":["My notes"],"headings":["My notes"],"labels":[],"records":[]},"scenes":[{"as":"teacher-1",
"steps":[{"open":"/"},{"follow":{"link":"My notes"}},{"expect_count":{"in":{"heading":"My notes"},"exactly":0}}]}]}}"#;

const ONE: &str = "CHANGE 1\nNEW pages/a.php\nCONTENT\nDorian at 10.0.0.7\nEND\nDONE\n";
const TWO: &str =
    "CHANGE 1\nNEW pages/a.php\nCONTENT\na\nEND\nNEW pages/b.php\nCONTENT\nb\nEND\nDONE\n";
/// Then `/health` of the fake app says 500, and the file is in its answer.
const BROKEN: &str =
    "CHANGE 1\nNEW pages/a.php\nCONTENT\nSYNTAX ERROR Dorian at 10.0.0.7\nEND\nDONE\n";

/// What the AI says that it decided. The first one is shown. The second one has two lines, and names somebody.
const CARDS: &str = r#"{"cards":[
{"says":"Whoever is at 10.0.0.7 sees it.","scenes":[{"as":"teacher-1","steps":[{"open":"/"},{"expect_text":{"target":{"page":true},"contains":"Dorian"}}]}]},
{"says":"Dorian at 10.0.0.7\nsees it.","scenes":[{"as":"teacher-1","steps":[{"open":"/"},{"expect_text":{"target":{"page":true},"contains":"Dorian"}}]}]}]}"#;

/// Then `/health` gives no answer.
const HANGS: &str = "CHANGE 1\nNEW pages/a.php\nCONTENT\nHANGS\nEND\nDONE\n";

struct App;

impl GuestApp for App {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        let files = visit.inside.lock().unwrap().files.clone();
        let hangs = files.values().any(|text| text.starts_with(b"HANGS"));
        if hangs && visit.request.path == "/health" {
            let why = PLANTED.to_owned();
            return Box::pin(async { Err(DialError::NoAnswer { why }) });
        }
        PlainApp.answer(visit)
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

type Broken = Option<(RangeInclusive<u8>, VisitError)>;

struct Setup {
    ledger: Arc<FakeLedger>,
    model: Arc<FakeModel>,
    connections: Arc<FakeConnections>,
    /// Nobody has written the live one down.
    releases: Arc<FakeReleases>,
    builder: Builder,
}

/// The AI's answers about the code, and the runs of a check that end with an error. It gives none about cards.
fn setup(codes: &[&str], broken: Broken) -> Setup {
    // The first two runs are without the wish.
    setup_with(codes, broken, 2)
}

/// The link is missing in the first `without` runs.
fn setup_with(codes: &[&str], broken: Broken, without: u8) -> Setup {
    setup_and_cards(codes, broken, without, None)
}

fn setup_and_cards(codes: &[&str], broken: Broken, without: u8, cards: Option<&str>) -> Setup {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let fleet = Arc::new(fleet.with_live(live.clone()));
    let reference = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
    let source = AppSource::Image { reference };
    let page = file("pages/home.php", "home\n");
    let inside = Inside {
        files: [(page.path, page.content)].into(),
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(App), inside).unwrap();
    run(async {
        let release = release("release-1");
        let school = fleet.capture_school(&release).await.unwrap();
        let base = fleet.build_base(&release, &source, &school).await;
        base.unwrap();
    });
    let codes = (1..).zip(codes);
    let codes = codes.map(|(number, code)| Recording::new("wish-code", code).on_try(number));
    let mut answers = vec![Recording::new("wish-okay", r#"{"answer":"harms"}"#).about(HARM)];
    answers.push(Recording::okay());
    answers.push(Recording::new("wish-check", CHECK).on_try(1));
    answers.extend(codes);
    answers.extend(cards.map(|cards| Recording::new("wish-cards", cards)));
    let model = Arc::new(FakeModel::new(answers));
    let runs = AtomicU8::new(1);
    let checks = FakeChecks::new(move |check, _, _| {
        let number = runs.fetch_add(1, Ordering::Relaxed);
        judge(number, &broken, without, check)
    });
    let connections = Arc::new(FakeConnections::new(platform.clone(), live.clone()));
    let releases = Arc::<FakeReleases>::default();
    let ports = Ports {
        model: model.clone(),
        checks: Arc::new(checks),
        fleet,
        connections: connections.clone(),
        workspace: platform.clone(),
        dialer: platform,
        store: live.clone(),
        release: live,
        ledger: ledger.clone(),
        releases: releases.clone(),
        clock,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
    };
    let settings = Settings {
        model: "a-model".to_owned(),
        max_answer_tokens: 16_000,
    };
    Setup {
        ledger,
        model,
        connections,
        releases,
        builder: Builder::new(ports, settings).unwrap(),
    }
}

fn judge(number: u8, broken: &Broken, without: u8, check: &Check) -> Result<CheckRun, CheckError> {
    if let Some((runs, error)) = broken
        && runs.contains(&number)
    {
        return Err(error.clone().into());
    }
    let fails: &[_] = if number <= without {
        &[(1, 2, NotFound)]
    } else {
        &[]
    };
    Ok(check_run(check, fails).unwrap())
}

impl Setup {
    fn start(&self, id: &str) -> Result<End, NotYet> {
        self.start_saying(id, PLANTED)
    }

    fn start_saying(&self, id: &str, words: &str) -> Result<End, NotYet> {
        run(self.builder.start(NewWish {
            version: version(id),
            family: family("f7c2"),
            author: person("teacher-1"),
            role: Role::Teacher,
            words: Text::new(words).unwrap(),
            parent: AppVersion::Main,
            at: school_time(),
        }))
    }

    fn waits(&self, id: &str) {
        let end = self.start(id);
        assert!(matches!(end, Err(NotYet::Later { .. })), "{id}: {end:?}");
    }

    fn is_built(&self, id: &str) {
        let end = self.start(id);
        assert!(matches!(end, Ok(End::Checked(_))), "{id}: {end:?}");
    }
}

/// Each wish has the name of what goes wrong with it.
fn all_that_can_go_wrong() {
    let refused = setup(&[ONE], None);
    let why = PLANTED.to_owned();
    refused.model.faults.next((), ModelError::Refused { why });
    refused.waits("ai-refuses");

    // The wish waits until the owner has repaired it, so somebody has to read what is wrong.
    let damaged = setup(&[ONE], None);
    let why = "checks/pages.json is not there".to_owned();
    let faults = &damaged.releases.faults;
    faults.next((), ReleaseError::Damaged { why });
    damaged.waits("release-damaged");

    // The database of the test world, before a run and after it.
    for (id, call) in [
        ("no-database", ConnectionsCall::Connect),
        ("not-let-go", ConnectionsCall::Disconnect),
    ] {
        let setup = setup(&[ONE], None);
        setup.connections.faults.next(call, ConnectionsFault::Fails);
        setup.waits(id);
    }

    // `/health` ran the change, so both of these use up a try.
    setup(&[BROKEN, ONE], None).is_built("health-500");
    setup(&[HANGS, ONE], None).is_built("health-silent");

    // Four runs, and then the ones without a block. Nobody has to know what they would have shown.
    let why = PLANTED.to_owned();
    let failed = StoreError::Failed { why }.into();
    setup(&[TWO], Some((5..=7, failed))).is_built("block-broken");

    // The first change doesn't bring the link, the second one does.
    setup_with(&[ONE, ONE], None, 3).is_built("fails-once");

    // The three runs with the first change. It uses up a try, and it can be our own trouble all the same.
    let why = PLANTED.to_owned();
    let silent = DialError::NoAnswer { why }.into();
    setup(&[ONE, ONE], Some((3..=5, silent))).is_built("runs-silent");

    setup_and_cards(&[ONE], None, 2, Some(CARDS)).is_built("two-cards");

    // A row that another program wrote in another form. The wish waits until somebody looks at it.
    let unread = setup(&[ONE], None);
    let why = PLANTED.to_owned();
    unread.model.faults.next((), ModelError::Refused { why });
    unread.waits("step-unread");
    let other = StepState::Done(json!({ "app": PLANTED }));
    run(unread.ledger.set_step(&operation("step-unread"), 0, &other)).unwrap();
    let end = run(unread.builder.go_on(&version("step-unread")));
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    let look = run(unread.builder.look(&version("step-unread")));
    assert!(matches!(look, Err(NotYet::Later { .. })), "{look:?}");

    // Whoever calls the builder has the error of the ledger, and logs its kind.
    let faults = &unread.ledger.faults;
    for (fault, kind) in [
        (LedgerFault::Fails, "ledger: failed"),
        (LedgerFault::Damaged, "ledger: a row can't be read"),
    ] {
        faults.next(LedgerCall::ReadOperation, fault);
        let end = run(unread.builder.go_on(&version("step-unread")));
        assert_eq!(end.unwrap_err().kind(), kind);
    }
}

/// Every line that this leaves in the log.
fn log_of(what: fn()) -> String {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, what);
    String::from_utf8(log.0.lock().unwrap().clone()).unwrap()
}

/// Which reason it was, once, and never the words of the person (spec 11).
#[test]
fn the_log_says_why_a_wish_is_not_okay_and_not_what_it_said() {
    let log = log_of(|| {
        let end = setup(&[ONE], None).start_saying("not-okay", HARM);
        assert!(matches!(end, Ok(End::No(_))), "{end:?}");
    });
    let lines = log.lines().filter(|line| line.contains("wish=not-okay"));
    let lines = lines.filter(|line| line.to_lowercase().contains("harms"));
    assert_eq!(lines.count(), 1, "{log}");
    assert!(!log.contains(HARM), "{log}");
}

#[test]
fn the_log_says_what_kind_of_trouble_it_was_and_nothing_of_its_text() {
    let log = log_of(all_that_can_go_wrong);
    // Nothing else keeps that the test of a wish ran with its change, and what it said.
    let runs = log.lines().filter(|line| line.contains("wish=fails-once"));
    let runs = runs.filter_map(|line| line.split_once("a test ran with the change "));
    let runs: Vec<_> = runs.map(|(_, said)| said).collect();
    let wanted = [
        "wish=fails-once try_number=1 own=true steps=3 passed=false",
        "wish=fails-once try_number=2 own=true steps=3 passed=true",
        "wish=fails-once try_number=2 own=true steps=3 passed=true",
    ];
    assert_eq!(runs, wanted, "{log}");
    for parts in [
        [
            "wish=ai-refuses",
            "step=\"okay-1\"",
            "AI: refused the question",
        ],
        [
            "WARN",
            "release=release-1",
            "the release cannot be used: checks/pages.json is not there",
        ],
        [
            "wish=release-damaged",
            "step=\"check-1\"",
            "release: can't be used",
        ],
        ["wish=no-database", "step=\"check-1\"", "database: failed"],
        ["wish=not-let-go", "step=\"check-1\"", "database: failed"],
        ["wish=health-500", "status=500", "not healthy"],
        ["wish=health-silent", "app: no whole answer", "not healthy"],
        // The first block has it, and then nobody looks at the others.
        ["wish=block-broken", "block=1", "database: failed"],
        ["wish=runs-silent", "in any run", "app: no whole answer"],
        // How many cards there are, and why the others are missing. No other wish here has an answer about them.
        ["wish=two-cards", "shown=1", "missing=[Bad(2)]"],
        [
            "INFO",
            "wish=runs-silent shown=0 missing=[NoAnswer]",
            "trouble=\"AI: refused the question\"",
        ],
        [
            "wish=step-unread",
            "step=\"okay-1\"",
            "what the steps say can't be read",
        ],
        // From the page, which only looks.
        [
            "wish=step-unread",
            "our own side",
            "what a step says has another form",
        ],
    ] {
        let has_all = |line: &&str| parts.iter().all(|part| line.contains(part));
        let lines = log.lines().filter(has_all).count();
        assert_eq!(lines, 1, "{parts:?}:\n{log}");
    }
    // For a first release that is as it should be. After an update, it says why a wish hears an old label.
    let not_there = "INFO yours_wishes::build::steps: nobody has written this release down, so a wish hears the names of \
                     the first one release=release-1";
    assert!(log.contains(not_there), "{log}");
    for text in [PLANTED, "Dorian", "10.0.0.7", REASON] {
        assert!(!log.contains(text), "{text:?} is in the log:\n{log}");
    }
}
