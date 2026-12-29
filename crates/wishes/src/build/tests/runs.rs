//! A wish with everything that it needs, and what each run of a check finds in its test world.

use super::support::{FAMILY, Fakes, live_only, settings};
use crate::build::{Builder, End, NewWish, NotYet, Settings};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::check::{
    Action, Check, Expectation, FailureReason, LinkTarget, Scene, Step,
};
use yours_core::ids::{FamilyId, PersonId, TestWorldId, VersionId};
use yours_core::machine::Purpose;
use yours_core::operation::{Hook, NoHook};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{
    CommandResult, DialError, Dialer, Limits, Method, Page, PageRequest,
};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{Gate, LiveStore, ReleaseState};
use yours_core::ports::model::Question;
use yours_core::ports::versions::{CheckError, CheckRun, Checks, StepRun, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::answers::{FakeChecks, check_run};
use yours_testkit::build::{family, person, school_time, version};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::model::Recording;
use yours_testkit::run;

/// Two teachers look for a new page behind a new link.
pub const CHECK: &str = r#"{"says":"The test opens My notes and looks for Hello.","check":{"version":1,
"names":{"links":["My notes"],"headings":["My notes"],"labels":[],"records":[]},"scenes":[
{"as":"teacher-1","steps":[{"open":"/"},{"follow":{"link":"My notes"}},
{"expect_text":{"target":{"heading":"My notes"},"contains":"Hello"}}]},
{"as":"teacher-2","steps":[{"open":"/"},{"follow":{"link":"My notes"}}]}]}}"#;

/// The answer to a question about the check.
pub fn check_says(try_number: u8, reply: &str) -> Recording {
    Recording::new("wish-check", reply).on_try(try_number)
}

/// The answer to "Is it okay?" (spec 11).
pub fn okay_says(try_number: u8, reply: &str) -> Recording {
    Recording::new("wish-okay", reply).on_try(try_number)
}

pub fn wish() -> NewWish {
    NewWish {
        version: version("notes"),
        family: family(FAMILY),
        author: person("teacher-1"),
        role: Role::Teacher,
        words: Text::new("Let me keep a short note for myself on each task.").unwrap(),
        parent: AppVersion::Main,
        at: school_time(),
    }
}

/// What a run found in its test world.
#[derive(Debug, Clone)]
pub struct Run {
    pub check: Check,
    pub family: Option<FamilyId>,
    pub world: TestWorldId,
    /// Every file of the app with its text.
    pub files: BTreeMap<String, String>,
    pub gate: Gate,
    /// Everybody in the check, with the version that they use in this world.
    pub people: Vec<(PersonId, Option<AppVersion>)>,
    /// The version for which the ledger has the machine.
    pub serves: Option<AppVersion>,
    /// How many machines there were, whoever knows them.
    pub machines: usize,
    pub has_live_data: bool,
    pub state: WishState,
}

impl Run {
    /// The world is the only one, saves are open, its people use the version that is in the machine,
    /// and its data is the test school.
    pub fn is_ready(&self) {
        assert_eq!(self.machines, 2, "one app and one database");
        assert_eq!(self.gate, Gate::Open);
        for (person, uses) in &self.people {
            assert_eq!(*uses, self.serves, "{person}");
        }
        assert!(!self.has_live_data);
    }
}

/// The scene, the step, and why it fails.
pub type Fails = Vec<(u64, u64, FailureReason)>;

/// How a run ends. It gets the number of the run, from 1, and what the run found.
type Judge = dyn Fn(usize, &Run) -> Result<Fails, CheckError> + Send + Sync;

/// Finds a link or a text only if one of the files has it. Everything else passes.
pub fn honest(_: usize, run: &Run) -> Result<Fails, CheckError> {
    let is_missing = |text: &str| !run.files.values().any(|file| file.contains(text));
    let mut fails = vec![];
    for (scene, Scene { steps, .. }) in (1..).zip(run.check.scenes.as_slice()) {
        for (number, step) in (1..).zip(steps.as_slice()) {
            if let Step::Do(Action::Follow(LinkTarget::Link { link, .. })) = step
                && is_missing(link.as_str())
            {
                fails.push((scene, number, FailureReason::NotFound));
            }
            if let Step::Expect(Expectation::ExpectText { contains, .. }) = step
                && is_missing(contains.as_str())
            {
                fails.push((scene, number, FailureReason::ExpectationFailed));
            }
        }
    }
    Ok(fails)
}

/// How the next apps with the files of a wish below answer `/health`, one after the other: with this status, or not at all.
/// After them, each one is fine.
type Health = Arc<Mutex<VecDeque<Result<u16, DialError>>>>;

/// The first wish of `on_two_wishes` has put it into a file. The main app has it in none.
const BELOW: &str = "first";

/// `PlainApp`, with more ways to be broken: each is a word in one of the files.
#[derive(Default)]
struct App {
    was_unplugged: AtomicBool,
    health: Health,
}

impl GuestApp for App {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        let files: BTreeMap<String, String> = {
            let inside = visit.inside.lock().unwrap();
            let text = |text: &Vec<u8>| String::from_utf8_lossy(text).into_owned();
            let files = inside.files.iter();
            files
                .map(|(path, content)| (path.to_string(), text(content)))
                .collect()
        };
        let has = |word: &str| files.values().any(|text| text.contains(word));
        let page = |status, body| {
            Ok(Page {
                status,
                headers: vec![],
                body,
            })
        };
        let is_below = visit.request.path == "/health" && has(BELOW);
        let planned = is_below.then(|| self.health.lock().unwrap().pop_front());
        let answer = if let Some(planned) = planned.flatten() {
            planned.and_then(|status| page(status, vec![]))
        } else if visit.request.path == "/files" {
            page(200, serde_json::to_vec(&files).unwrap())
        } else if has("HANGS") {
            Err(DialError::NoAnswer {
                why: "too slow".to_owned(),
            })
        } else if has("DECLARED TWICE") {
            page(500, vec![])
        } else if has("UNPLUGGED") && !self.was_unplugged.swap(true, Ordering::Relaxed) {
            // Only once, and it is not the app's fault.
            Err(DialError::NotReached {
                why: "no way there".to_owned(),
            })
        } else {
            return PlainApp.answer(visit);
        };
        Box::pin(async move { answer })
    }

    /// `php -l` on one file. It says where the mistake is and shows the file.
    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        assert_eq!(command[..2], ["php", "-l"]);
        let file = FilePath::new(command[2].as_str()).unwrap();
        let text = String::from_utf8_lossy(&inside.files[&file]);
        let is_wrong = text.contains("SYNTAX ERROR");
        CommandResult {
            exit_code: if is_wrong { 255 } else { 0 },
            output: format!("In {file}: {}", text.trim()).into_bytes(),
            truncated: false,
        }
    }
}

type Act = Box<dyn FnOnce(&Setup) + Send>;

#[derive(Default)]
struct Seen {
    runs: Vec<Run>,
    /// What happens at the end of a run, by its number.
    acts: BTreeMap<usize, Vec<Act>>,
    /// How the next runs end, whatever is in their worlds.
    ends: VecDeque<CheckError>,
}

/// One wish and its surroundings. A clone is the same one.
#[derive(Clone)]
pub struct Setup {
    pub fakes: Fakes,
    /// What a step that fails shows, in place of the usual text.
    pub page: Arc<Mutex<Option<String>>>,
    health: Health,
    judge: Arc<Judge>,
    seen: Arc<Mutex<Seen>>,
}

impl Setup {
    /// The wish is okay if no answer says something else about that.
    pub fn new(
        files: Vec<SourceFile>,
        mut answers: Vec<Recording>,
        judge: impl Fn(usize, &Run) -> Result<Fails, CheckError> + Send + Sync + 'static,
    ) -> Self {
        if !answers.iter().any(|one| one.prompt == "wish-okay") {
            answers.push(Recording::okay());
        }
        let app = App::default();
        Self {
            health: app.health.clone(),
            fakes: Fakes::new(Arc::new(app), files, answers),
            page: Arc::default(),
            judge: Arc::new(judge),
            seen: Arc::default(),
        }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }

    /// Something happens at the end of this run, or now if the number is 0. Trouble that is planned
    /// there hits the next call of its kind.
    pub fn after_run(&self, number: usize, act: impl FnOnce(&Setup) + Send + 'static) {
        if number == 0 {
            act(self);
        } else {
            let mut seen = self.seen();
            seen.acts.entry(number).or_default().push(Box::new(act));
        }
    }

    /// The next runs cannot reach the app, and that is our own fault.
    pub fn break_runs(&self, how_many: usize) {
        self.end_runs((0..how_many).map(|_| VisitError::NotATest.into()));
    }

    /// The next runs end like this, whatever is in their worlds.
    pub fn end_runs(&self, with: impl IntoIterator<Item = CheckError>) {
        self.seen().ends = with.into_iter().collect();
    }

    /// How the next apps with the files of a wish below answer `/health`.
    pub fn next_health(&self, next: impl IntoIterator<Item = Result<u16, DialError>>) {
        self.health.lock().unwrap().extend(next);
    }

    /// How many of those nobody has asked for yet.
    pub fn health_left(&self) -> usize {
        self.health.lock().unwrap().len()
    }

    pub fn runs(&self) -> Vec<Run> {
        self.seen().runs.clone()
    }

    pub fn checks(&self) -> Arc<FakeChecks> {
        let setup = self.clone();
        Arc::new(FakeChecks::new(move |check, family, world| {
            setup.run(check, family, world)
        }))
    }

    fn run(
        &self,
        check: &Check,
        family: Option<&FamilyId>,
        world: &TestWorld,
    ) -> Result<CheckRun, CheckError> {
        let found = self.look(check, family, world);
        let (number, acts, ends) = {
            let mut seen = self.seen();
            seen.runs.push(found.clone());
            let number = seen.runs.len();
            let ends = seen.ends.pop_front();
            (number, seen.acts.remove(&number), ends)
        };
        acts.into_iter().flatten().for_each(|act| act(self));
        if let Some(error) = ends {
            return Err(error);
        }
        let mut run = check_run(check, &(self.judge)(number, &found)?).unwrap();
        // Every run shows another text, so no two runs are the same to the letter.
        let usual = format!("What the page showed in run {number}.");
        let page = self.page.lock().unwrap().clone().unwrap_or(usual);
        for step in &mut run.steps {
            if let StepRun::Failed(failure) = step {
                failure.observed.text.clone_from(&page);
            }
        }
        Ok(run)
    }

    fn look(&self, check: &Check, family: Option<&FamilyId>, world: &TestWorld) -> Run {
        let Fakes {
            platform,
            ledger,
            live,
            ..
        } = &self.fakes;
        // The same rows without the planned failures: those are for the builder.
        let ledger = ledger.open_again();
        let here = World::Test(world.id.clone());
        let request = PageRequest {
            method: Method::Get,
            path: "/files".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let limits = Limits {
            time: Duration::from_secs(1),
            bytes: 1 << 20,
        };
        let page = run(platform.send(&world.app, &request, limits)).unwrap();
        let uses = |person: &PersonId| {
            let row = run(live.access(&here, person)).unwrap();
            (person.clone(), row.map(|row| row.version().clone()))
        };
        let machine = run(ledger.machine(&world.app)).unwrap().unwrap();
        let everything = platform.everything();
        let (person, record) = live_only();
        Run {
            check: check.clone(),
            family: family.cloned(),
            world: world.id.clone(),
            files: serde_json::from_slice(&page.body).unwrap(),
            gate: run(live.gate(&here)).unwrap(),
            people: check
                .scenes
                .as_slice()
                .iter()
                .map(|scene| uses(&scene.person))
                .collect(),
            serves: match machine.purpose {
                Purpose::App(serves) => Some(serves.app_version()),
                Purpose::Database | Purpose::Workspace { .. } => None,
            },
            machines: everything
                .iter()
                .filter(|id| id.starts_with("machine-"))
                .count(),
            has_live_data: run(live.record(&here, &person, &record)).unwrap().is_some(),
            state: run(ledger.version(&wish().version)).unwrap().unwrap().state,
        }
    }

    /// Every new one is the program after a restart.
    pub fn builder(&self) -> Builder {
        self.builder_with(Arc::new(NoHook), settings())
    }

    pub fn builder_with(&self, hook: Arc<dyn Hook>, settings: Settings) -> Builder {
        Builder::new(self.fakes.ports(self.checks(), hook), settings).unwrap()
    }

    /// The program with other runs than `checks`.
    pub fn builder_over(&self, checks: Arc<dyn Checks>) -> Builder {
        Builder::new(self.fakes.ports(checks, Arc::new(NoHook)), settings()).unwrap()
    }

    pub fn start(&self) -> Result<End, NotYet> {
        self.start_with(wish())
    }

    pub fn start_with(&self, wish: NewWish) -> Result<End, NotYet> {
        run(self.builder().start(wish))
    }

    pub fn go_on(&self) -> Result<End, NotYet> {
        run(self.builder().go_on(&wish().version))
    }

    /// Every question but the first one, "Is it okay?". The tests in `okay` are about that one.
    pub fn questions(&self) -> Vec<Question> {
        let mut questions = self.all_questions();
        questions.retain(|asked| asked.prompt != "wish-okay");
        questions
    }

    pub fn all_questions(&self) -> Vec<Question> {
        self.fakes.model.asked()
    }

    /// Every question so far that built the wish, such as `wish-code 2` for the second try. The one after that,
    /// about cards, is in `questions`.
    pub fn asked(&self) -> Vec<String> {
        let mut questions = self.questions();
        questions.retain(|asked| asked.prompt != "wish-cards");
        let questions = questions.into_iter();
        questions
            .map(|asked| format!("{} {}", asked.prompt, asked.try_number))
            .collect()
    }

    /// The row of a version in the ledger.
    pub fn record(&self, version: &VersionId) -> VersionRecord {
        run(self.fakes.ledger.version(version)).unwrap().unwrap()
    }

    /// How many test worlds were ever made. Each has one database.
    pub fn worlds(&self) -> usize {
        let machines = run(self.fakes.ledger.machines()).unwrap();
        machines
            .iter()
            .filter(|machine| machine.purpose == Purpose::Database)
            .count()
    }
}
