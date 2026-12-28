//! The only door into this crate.

use crate::document::{self, Known, Problem, Stop};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::check::{
    Action, Check, Count, ExpectCount, Expectation, Failure, FailureReason, Observed, Scene,
    SceneNumber, Status, Step, StepKind, StepNumber,
};
use yours_core::formats::{FormatOne, Route};
use yours_core::ids::{FamilyId, PersonId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{self, DialError, Method, PageRequest};
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, Observations, StepRun, VisitError,
};
use yours_pages::{Page, TooMuch};
use yours_steps::address::destination;
use yours_steps::find::{self, Found};
use yours_steps::form;

const MAX_REDIRECTS: usize = 5;
/// The most characters of a page that a failure shows.
const MAX_SHOWN: usize = 4096;

/// Runs checks through `Observations`. It holds no session, pass, clock or network code, and logs
/// nothing.
pub struct Runner {
    known: Known,
    observations: Arc<dyn Observations>,
}

impl Runner {
    /// Reads the app's names and the test people from `contracts/`. Both files are built in.
    pub fn new(observations: Arc<dyn Observations>) -> Result<Self, serde_json::Error> {
        let known = Known::read()?;
        Ok(Self {
            known,
            observations,
        })
    }

    /// For the app of a package: the names that it keeps, as documents like `contracts/check/app-names.json`, one for each
    /// of its contracts, and the people of its test data. Nothing of the class app is known then.
    pub fn of<'a>(
        names: impl IntoIterator<Item = &'a str>,
        people: impl IntoIterator<Item = PersonId>,
        observations: Arc<dyn Observations>,
    ) -> Result<Self, serde_json::Error> {
        let known = Known::of(names, people)?;
        Ok(Self {
            known,
            observations,
        })
    }
}

impl Checks for Runner {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            self.known.accept(check, wish)?;
            let mut steps = Vec::new();
            let mut typed = BTreeSet::new();
            for (number, scene) in (1..).zip(check.scenes.as_slice()) {
                let play = Play {
                    known: &self.known,
                    observations: &*self.observations,
                    check,
                    wish,
                    world,
                    scene,
                };
                steps.extend(play.run(number, &mut typed).await?);
            }
            Ok(CheckRun { steps })
        })
    }
}

/// What a person has in front of them.
struct Screen {
    path: Route,
    /// `None` until the first page is here.
    status: Option<Status>,
    page: Page,
}

impl Screen {
    /// Where an address on this page leads. We follow none on a page that moves them with a `base`.
    fn destination(&self, address: &str) -> Found<Route> {
        let mut elements = self.page.elements().iter();
        let moved =
            elements.any(|element| element.name() == "base" && element.attribute("href").is_some());
        let to = if moved {
            None
        } else {
            destination(&self.path, address)
        };
        to.ok_or(FailureReason::RequestFailed)
    }

    /// From 500 on, the router shows people our own page, so nobody ever sees this one.
    fn is_seen(&self) -> bool {
        self.status.is_none_or(|status| u64::from(status) < 500)
    }
}

/// One request. Every address is a `Route`, so none leaves the app. It is not `Clone`, and sending uses
/// it up, so a form cannot go out twice.
enum Request {
    Get(Route),
    Post(Route, String),
}

/// One scene of a check.
struct Play<'a> {
    known: &'a Known,
    observations: &'a dyn Observations,
    check: &'a Check,
    wish: Option<&'a FamilyId>,
    world: &'a TestWorld,
    scene: &'a Scene<Step>,
}

impl<'a> Play<'a> {
    /// `typed` has the texts that the steps before typed, or that they may have typed.
    async fn run(
        &self,
        number: u64,
        typed: &mut BTreeSet<&'a str>,
    ) -> Result<Vec<StepRun>, CheckError> {
        let start = document::start(self.scene).map_err(|problem| problem.at(number, 1))?;
        // A new person sees nothing yet, and never the page of the scene before.
        let mut screen = Screen {
            path: start.clone(),
            status: None,
            page: Page::default(),
        };
        let mut runs = Vec::new();
        let mut ended = false;
        for (step_number, step) in (1..).zip(self.scene.steps.as_slice()) {
            if ended {
                typed.extend(document::texts(step));
                runs.push(StepRun::NotReached);
                continue;
            }
            let result = self.step(&mut screen, step, typed).await;
            let bad = |problem: Problem<'_>| problem.at(number, step_number);
            runs.push(match result {
                Ok(()) => StepRun::Passed,
                Err(Stop::Failed(reason)) => {
                    ended = matches!(step, Step::Do(_));
                    let failure = failure((number, step_number), kind(step), reason, &screen);
                    StepRun::Failed(failure.map_err(bad)?)
                }
                // Before the run, the link was fine: an earlier step sets its text. Only the page shows that
                // the field takes none.
                Err(Stop::BadCheck(problem @ Problem::NoSuchLink)) => {
                    let why = problem.place(number, step_number);
                    return Err(CheckError::NotTyped { why });
                }
                Err(Stop::BadCheck(problem)) => return Err(bad(problem)),
                Err(Stop::Visit(error)) => return Err(error.into()),
            });
        }
        Ok(runs)
    }

    async fn step(
        &self,
        screen: &mut Screen,
        step: &'a Step,
        typed: &mut BTreeSet<&'a str>,
    ) -> Result<(), Stop<'a>> {
        // Checked before the run, too. By now the pages have shown what was only chosen from a list.
        self.known.names(self.check, step, typed)?;
        match step {
            Step::Do(action) => *screen = self.act(screen, action, typed).await?,
            Step::Expect(expectation) => self.expect(screen, expectation).await?,
        }
        Ok(())
    }

    /// The page after it.
    async fn act(
        &self,
        screen: &Screen,
        action: &'a Action,
        typed: &mut BTreeSet<&'a str>,
    ) -> Result<Screen, Stop<'a>> {
        let request = match action {
            Action::Open(path) => Request::Get(path.clone()),
            Action::Follow(link) => {
                let address = find::address(&screen.page, link)?;
                Request::Get(screen.destination(address)?)
            }
            Action::Submit(submit) => {
                let mut chosen = Vec::new();
                let form = form::fill(&screen.page, submit, &mut chosen);
                let fields = submit.fields.as_slice().iter();
                let fields = fields.filter(|field| !chosen.contains(field));
                typed.extend(fields.map(|field| &*field.value));
                let form = form?;
                Request::Post(screen.destination(form.address)?, form.body)
            }
        };
        // Nobody can click on a page that they never see.
        if !matches!(action, Action::Open(_)) && !screen.is_seen() {
            return Err(FailureReason::ExpectationFailed.into());
        }
        self.go(request).await
    }

    /// Follows every redirect with a GET.
    async fn go(&self, mut request: Request) -> Result<Screen, Stop<'a>> {
        for _ in 0..=MAX_REDIRECTS {
            let is_form = matches!(request, Request::Post(..));
            let (path, answer) = self.send(request).await?;
            let status = Status::try_from(u64::from(answer.status));
            let status = status.map_err(|_| FailureReason::RequestFailed)?;
            let mut headers = answer.headers.iter();
            let to = headers.find(|(name, _)| name.eq_ignore_ascii_case("location"));
            let (Some((_, to)), 301 | 302 | 303 | 307 | 308) = (to, answer.status) else {
                let page = yours_pages::read(&answer.body);
                return Ok(Screen {
                    path,
                    status: Some(status),
                    page: page.map_err(|TooMuch| FailureReason::PageTooLarge)?,
                });
            };
            // These two ask to send the form again.
            if is_form && matches!(answer.status, 307 | 308) {
                break;
            }
            let to = destination(&path, to).ok_or(FailureReason::RequestFailed)?;
            request = Request::Get(to);
        }
        Err(FailureReason::RequestFailed.into())
    }

    /// Sends it once, whatever comes back.
    async fn send(&self, request: Request) -> Result<(Route, guest::Page), Stop<'a>> {
        let (method, path, headers, body) = match request {
            Request::Get(path) => (Method::Get, path, vec![], String::new()),
            Request::Post(path, body) => {
                let encoding = "application/x-www-form-urlencoded".to_owned();
                (
                    Method::Post,
                    path,
                    vec![("content-type".to_owned(), encoding)],
                    body,
                )
            }
        };
        let request = PageRequest {
            method,
            path: path.to_string(),
            headers,
            body: body.into_bytes(),
        };
        let person = &self.scene.person;
        match self
            .observations
            .visit(&self.world.app, person, &request)
            .await
        {
            Ok(observation) => Ok((path, observation.page)),
            Err(VisitError::Dial(DialError::TooLarge)) => Err(FailureReason::PageTooLarge.into()),
            Err(VisitError::NotShown { .. } | VisitError::Dial(DialError::NoAnswer { .. })) => {
                Err(FailureReason::RequestFailed.into())
            }
            Err(
                error @ (VisitError::NotATest
                | VisitError::Dial(DialError::NotReached { .. })
                | VisitError::Store(_)),
            ) => Err(Stop::Visit(error)),
        }
    }

    async fn expect(&self, screen: &Screen, expected: &'a Expectation) -> Result<(), Stop<'a>> {
        let page = &screen.page;
        let holds = match expected {
            Expectation::ExpectStatus(status) => screen.status == Some(*status),
            Expectation::ExpectText { target, contains } => {
                form::text(page, target)?.contains(contains.as_str())
            }
            Expectation::ExpectAbsent { target, text } => {
                !form::text(page, target)?.contains(text.as_str())
            }
            Expectation::ExpectCount(ExpectCount { place, count }) => {
                let items = find::items(page, place)?.len();
                match count {
                    Count::Exactly(number) => items == usize::from(*number),
                    Count::AtLeast(number) => items >= usize::from(*number),
                    Count::AtMost(number) => items <= usize::from(*number),
                }
            }
            Expectation::ExpectOrder { place, texts } => {
                let items = find::items(page, place)?;
                let texts = texts.as_slice();
                let mut both = items.iter().zip(texts);
                items.len() == texts.len()
                    && both.all(|(item, text)| page.text_of(item).contains(text.as_str()))
            }
            Expectation::ExpectField(field) => form::holds(page, field)?,
            Expectation::ExpectRecord {
                record,
                parameters,
                equals,
            } => {
                let extra = document::extra(&self.check.names, self.wish, record, parameters)?;
                let (world, person) = (&self.world.id, &self.scene.person);
                let saved = self.observations.record(world, person, &extra).await;
                let saved = saved.map_err(|error| Stop::Visit(error.into()))?;
                saved.ok_or(FailureReason::RecordNotFound)? == *equals.as_json()
            }
        };
        // Nothing counts on a page that nobody sees, also not that something is missing.
        let asks_elsewhere = matches!(
            expected,
            Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }
        );
        if holds && (screen.is_seen() || asks_elsewhere) {
            Ok(())
        } else {
            Err(FailureReason::ExpectationFailed.into())
        }
    }
}

fn kind(step: &Step) -> StepKind {
    match step {
        Step::Do(Action::Open(_)) => StepKind::Open,
        Step::Do(Action::Follow(_)) => StepKind::Follow,
        Step::Do(Action::Submit(_)) => StepKind::Submit,
        Step::Expect(Expectation::ExpectStatus(_)) => StepKind::ExpectStatus,
        Step::Expect(Expectation::ExpectText { .. }) => StepKind::ExpectText,
        Step::Expect(Expectation::ExpectCount(_)) => StepKind::ExpectCount,
        Step::Expect(Expectation::ExpectOrder { .. }) => StepKind::ExpectOrder,
        Step::Expect(Expectation::ExpectAbsent { .. }) => StepKind::ExpectAbsent,
        Step::Expect(Expectation::ExpectRecord { .. }) => StepKind::ExpectRecord,
        Step::Expect(Expectation::ExpectField(_)) => StepKind::ExpectField,
    }
}

/// Makes every failure. It gets the kind of the step and never the step, so nothing that was expected
/// can get in.
fn failure<'a>(
    (scene, step): (u64, u64),
    operation: StepKind,
    reason: FailureReason,
    screen: &Screen,
) -> Result<Failure, Problem<'a>> {
    let text = screen.page.text();
    let end = text.char_indices().nth(MAX_SHOWN).map(|(end, _)| end);
    let shown = end.and_then(|end| text.get(..end)).unwrap_or(text);
    Ok(Failure {
        version: FormatOne,
        scene: SceneNumber::try_from(scene).map_err(|_| Problem::TooManySteps)?,
        step: StepNumber::try_from(step).map_err(|_| Problem::TooManySteps)?,
        operation,
        reason,
        observed: Observed {
            path: screen.path.clone(),
            status: screen.status,
            text: shown.to_owned(),
            truncated: end.is_some(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};
    use yours_core::ids::TestWorldId;
    use yours_core::ports::versions::Observation;
    use yours_testkit::answers::FakeObservations;
    use yours_testkit::build::{machine, person};

    /// The home page, and what `/a` answers with. The steps use only names of the app.
    fn run_on(
        home: &str,
        (status, answer): (u16, &str),
        steps: serde_json::Value,
    ) -> (Check, CheckRun) {
        let check = json!({
            "version": 1,
            "names": {"links": [], "headings": [], "labels": [], "records": []},
            "scenes": [{"as": "pupil-1", "steps": steps}],
        });
        let check: Check = from_value(check).unwrap();
        let world = TestWorld {
            beside: None,
            id: TestWorldId::new("world-1").unwrap(),
            app: machine("app-1"),
            database: machine("database-1"),
        };
        let site = FakeObservations::default();
        for (path, status, body) in [("/", 200, home), ("/a", status, answer)] {
            let page = guest::Page {
                status,
                headers: vec![],
                body: body.into(),
            };
            let operations = vec![];
            let shown = Observation {
                page,
                operations,
                form_id: None,
            };
            site.shows(&world.app, &person("pupil-1"), path, shown);
        }
        let runner = Runner::new(Arc::new(site)).unwrap();
        let run = yours_testkit::run(runner.run(&check, None, &world));
        (check, run.unwrap())
    }

    /// Without an address there is nowhere to send the form again, so nothing is refused.
    #[test]
    fn a_form_may_answer_with_307_that_leads_nowhere() {
        let steps = json!([
            {"open": "/"},
            {"submit": {"form": {"label": "Send message"}, "fields": []}},
            {"expect_text": {"target": {"page": true}, "contains": "Saved"}},
        ]);
        let form = "<form method=\"post\" action=\"/a\"><button>Send message</button></form>";
        let (check, run) = run_on(form, (307, "<main>Saved</main>"), steps);
        assert!(run.passed(&check));
    }

    /// The page that refuses a form shows it again, with all that was typed. That doesn't prove that
    /// anything was saved, and no failure may repeat it.
    #[test]
    fn what_stands_in_a_field_is_no_page_text() {
        let form = |typed: &str, chosen: &str| {
            format!(
                "<main><form method=\"post\" action=\"/a\">\
                 <label>Message <textarea name=\"m\">{typed}</textarea></label>\
                 <label>Recipient <select name=\"r\"><option>Nobody</option>\
                 <option{chosen}>Mira</option></select></label>\
                 <button>Send message</button></form></main>"
            )
        };
        let fields = json!([
            {"label": "Message", "value": "kestrel"}, {"label": "Recipient", "value": "Mira"},
        ]);
        let sees = |text| json!({"expect_text": {"target": {"page": true}, "contains": text}});
        let steps = json!([
            {"open": "/"},
            {"submit": {"form": {"label": "Send message"}, "fields": fields}},
            {"expect_field": fields[0]},
            {"expect_field": fields[1]},
            sees("kestrel"),
            sees("Mira"),
        ]);
        let refused = form("kestrel", " selected");
        let (_, run) = run_on(&form("", ""), (422, &refused), steps);
        assert_eq!(run.steps[..4], [const { StepRun::Passed }; 4]);
        for step in &run.steps[4..] {
            let StepRun::Failed(failure) = step else {
                panic!("a form that was refused proves something: {step:?}")
            };
            assert_eq!(failure.observed.text, "Message Recipient Send message");
        }
    }

    /// A list that got longer than the failure document allows must not end in a wrong number.
    #[test]
    fn a_failure_has_no_wrong_number() {
        let screen = Screen {
            path: Route::new("/").unwrap(),
            status: None,
            page: Page::default(),
        };
        let at = |place| failure(place, StepKind::Open, FailureReason::NotFound, &screen).is_ok();
        assert!(at((10, 50)) && !at((11, 1)) && !at((1, 51)));
    }
}
