//! Five apps that answer as a test says, and a recorder that plays on them.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::future::poll_fn;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::journey::{Journey, JourneyId};
use yours_core::formats::release::{AppSource, ContractName, ImageRef, OperationKind};
use yours_core::formats::release::{OperationName, Release};
use yours_core::ids::{FormId, MachineId, PersonId, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{Method, Page, PageRequest};
use yours_core::ports::live::{Names, StoreError};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{Compared, FourWay, Itself, NewRelease, Twice, Worlds};
use yours_core::ports::versions::{
    CheckError, DataOperation, Observation, Observations, VisitError,
};
use yours_core::serves::World;
use yours_testkit::build::{label_rename, machine, person, release, school_time};
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_updates::compare::{
    CompareInput, Comparison, NoPage, RecordedStep, Run, RunState, StepKey, Verdict,
};
use yours_updates::record::{AppFacts, Limits, Outside, Recorder};

pub const A: usize = 0;
pub const A2: usize = 1;
pub const A_PLUS: usize = 2;
pub const B: usize = 3;
pub const B_PLUS: usize = 4;
pub const NAMES: [&str; 5] = ["A", "A2", "A+", "B", "B+"];

/// What an app answers to one request.
#[derive(Clone)]
pub struct Reply {
    result: Result<Observation, VisitError>,
    /// How long it takes.
    seconds: u64,
}

fn reply(status: u16, headers: &[(&str, &str)], body: impl Into<Vec<u8>>) -> Reply {
    let headers = headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
    let page = Page {
        status,
        headers: headers.collect(),
        body: body.into(),
    };
    let operations = vec![];
    Reply {
        result: Ok(Observation {
            page,
            operations,
            form_id: None,
        }),
        seconds: 0,
    }
}

/// A page with this in its `main`.
pub fn html(main: &str) -> Reply {
    with_status(200, main)
}

pub fn with_status(status: u16, main: &str) -> Reply {
    let page = format!(
        "<!doctype html><html><head><title>App</title></head><body><main>{main}</main></body></html>"
    );
    reply(
        status,
        &[("content-type", "text/html; charset=utf-8")],
        page,
    )
}

pub fn css(text: impl Into<Vec<u8>>) -> Reply {
    file(200, "text/css; charset=utf-8", text)
}

pub fn file(status: u16, kind: &str, text: impl Into<Vec<u8>>) -> Reply {
    reply(status, &[("content-type", kind)], text)
}

pub fn redirect(status: u16, to: &str) -> Reply {
    reply(status, &[("location", to)], "")
}

pub fn fails(error: impl Into<VisitError>) -> Reply {
    Reply {
        result: Err(error.into()),
        seconds: 0,
    }
}

impl Reply {
    /// The data operations of this one request, such as `messages.list`.
    pub fn with(self, operations: &[&str]) -> Self {
        self.with_operations(operations.iter().map(|name| operation(name)).collect())
    }

    pub fn with_operations(mut self, operations: Vec<DataOperation>) -> Self {
        self.result.as_mut().unwrap().operations = operations;
        self
    }

    /// The app was given this form ID with the request.
    pub fn given(mut self, form_id: &str) -> Self {
        self.result.as_mut().unwrap().form_id = Some(FormId::new(form_id).unwrap());
        self
    }

    pub fn takes(mut self, seconds: u64) -> Self {
        self.seconds = seconds;
        self
    }
}

pub fn operation(name: &str) -> DataOperation {
    DataOperation {
        contract: ContractName::new("class-app-v1").unwrap(),
        operation: OperationName::new(name).unwrap(),
        kind: OperationKind::Read,
        about: vec![],
        classes: vec![],
        content: BTreeMap::new(),
        // Refused ones count like all others.
        allowed: !name.ends_with("refused"),
    }
}

/// One request, as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub world: usize,
    pub person: String,
    /// Such as `GET /steps`.
    pub what: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// Seconds since the test began.
    pub at: u64,
}

type Everybody = Result<BTreeMap<PersonId, String>, StoreError>;

pub struct Site {
    clock: Arc<FakeClock>,
    replies: Mutex<BTreeMap<(usize, String), Reply>>,
    seen: Mutex<Vec<Seen>>,
    busy: Mutex<BTreeSet<usize>>,
    /// Who is in the school of each world.
    people: Mutex<BTreeMap<World, Everybody>>,
    /// Which world was asked for them, and how many visits there were before.
    asked_for_names: Mutex<Vec<(World, usize)>>,
}

impl Site {
    fn new() -> Self {
        Self {
            clock: Arc::new(FakeClock::new(school_time())),
            replies: Mutex::default(),
            seen: Mutex::default(),
            busy: Mutex::default(),
            people: Mutex::default(),
            asked_for_names: Mutex::default(),
        }
    }

    fn answer(&self, world: usize, person: &PersonId, request: &PageRequest) -> Reply {
        let method = match request.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        let what = format!("{method} {}", request.path);
        self.seen.lock().unwrap().push(Seen {
            world,
            person: person.to_string(),
            what: what.clone(),
            headers: request.headers.clone(),
            body: String::from_utf8(request.body.clone()).unwrap(),
            at: self.clock.now().since(school_time()),
        });
        let planned = self.replies.lock().unwrap().get(&(world, what)).cloned();
        planned.unwrap_or_else(|| with_status(404, "There is no such page"))
    }
}

/// Every test world here is called after its place in the list.
pub fn world_of(world: usize) -> World {
    World::Test(TestWorldId::new(format!("world-{world}")).unwrap())
}

pub fn people(all: &[(&str, &str)]) -> BTreeMap<PersonId, String> {
    let all = all.iter();
    all.map(|(id, name)| (person(id), (*name).to_owned()))
        .collect()
}

/// The invented school, if the test says nothing else.
impl Names for Site {
    fn names<'a>(&'a self, world: &'a World) -> Answer<'a, BTreeMap<PersonId, String>, StoreError> {
        Box::pin(async move {
            let before = self.seen.lock().unwrap().len();
            let mut asked = self.asked_for_names.lock().unwrap();
            asked.push((world.clone(), before));
            let planned = self.people.lock().unwrap().get(world).cloned();
            planned.unwrap_or_else(|| {
                let school = School::invented().people.into_iter();
                Ok(school.map(|one| (one.id, one.name)).collect())
            })
        })
    }
}

fn app_of(world: usize) -> MachineId {
    machine(["app-a", "app-a2", "app-a-plus", "app-b", "app-b-plus"][world])
}

impl Observations for Site {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            let world = (0..5).find(|world| app_of(*world) == *machine).unwrap();
            let is_free = self.busy.lock().unwrap().insert(world);
            assert!(is_free, "two requests at once in {}", NAMES[world]);
            let reply = self.answer(world, person, request);
            // It gives way once, so that visits side by side really overlap.
            let mut waited = false;
            poll_fn(|context| {
                if std::mem::replace(&mut waited, true) {
                    return Poll::Ready(());
                }
                context.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            self.clock.pass(reply.seconds);
            self.busy.lock().unwrap().remove(&world);
            reply.result
        })
    }

    fn record<'a>(
        &'a self,
        _: &'a TestWorldId,
        _: &'a PersonId,
        _: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        panic!("the check looks at records, and not the recorder")
    }
}

/// A comparison that says "the same" to everything.
pub fn all_same(input: &CompareInput) -> Comparison {
    Comparison {
        steps: input
            .steps
            .iter()
            .map(|step| (step.clone(), Verdict::Same))
            .collect(),
        overall: Verdict::Same,
        unreached: BTreeSet::new(),
    }
}

/// Everything around the recorder. A test changes what it is about.
pub struct Stage {
    site: Arc<Site>,
    pub check: Check,
    /// For the two new worlds. `None`: the same.
    pub new_check: Option<Check>,
    /// Whoever made the wish. `None`: somebody in the check.
    pub author: Option<PersonId>,
    /// Of the new release.
    pub owner_checks: Vec<Check>,
    pub app: AppFacts,
    pub limits: Limits,
    pub compare: fn(&CompareInput) -> Comparison,
    /// Which app each world has.
    pub apps: [usize; 5],
}

/// Only the owner of a check cares about its names here, so it has none.
fn names() -> Value {
    json!({ "links": [], "headings": [], "labels": [], "records": [] })
}

/// A check of these scenes. Each ends with an expectation, which is no step of a journey.
pub fn check(scenes: &[(&str, Value)]) -> Check {
    let scenes = scenes.iter().map(|(who, steps)| {
        let mut steps = steps.as_array().unwrap().clone();
        steps.push(json!({ "expect_status": 200 }));
        json!({ "as": who, "steps": steps })
    });
    let scenes: Vec<_> = scenes.collect();
    let check = json!({ "version": 1, "names": names(), "scenes": scenes });
    serde_json::from_value(check).unwrap()
}

pub fn journey(id: &str, scenes: &[(&str, Value)]) -> Journey {
    let scenes = scenes
        .iter()
        .map(|(who, steps)| json!({ "as": who, "steps": steps }));
    let scenes: Vec<_> = scenes.collect();
    let journey = json!({
        "version": 1, "id": id, "now": "2026-12-23T12:00:00Z", "source": { "kind": "seed" },
        "names": names(), "scenes": scenes,
    });
    serde_json::from_value(journey).unwrap()
}

/// One pupil does this.
pub fn stage(steps: Value) -> Stage {
    Stage {
        site: Arc::new(Site::new()),
        check: check(&[("pupil-1", steps)]),
        new_check: None,
        author: None,
        owner_checks: vec![],
        app: AppFacts::default(),
        limits: Limits::default(),
        compare: all_same,
        apps: [A, A2, A_PLUS, B, B_PLUS],
    }
}

/// The new release, with a rename. It calls the label "Colour" now "Shade".
pub fn new_release() -> NewRelease {
    let example = "../../contracts/release/examples/valid-renamed-fields.json";
    let example: Release = serde_json::from_slice(&std::fs::read(example).unwrap()).unwrap();
    let reference = ImageRef::new(format!("app@sha256:{}", "b".repeat(64))).unwrap();
    NewRelease {
        id: release("release-2"),
        previous: Some(release("release-1")),
        app: AppSource::Image { reference },
        migrations: vec![],
        owner_checks: vec![],
        contract: example.data_contract.version,
        keeps: example.data_contract.keeps.as_slice().to_vec(),
        renames: Vec::from(example.operation_renames)
            .into_iter()
            .map(Into::into)
            .collect(),
        label_renames: vec![label_rename("Colour", "Shade")],
        endless_pages: [].into(),
    }
}

impl Stage {
    /// The same answer in all worlds.
    pub fn all(&self, what: &str, reply: Reply) {
        for world in 0..5 {
            self.at(world, what, reply.clone());
        }
    }

    /// This world answers in this way from now on.
    pub fn at(&self, world: usize, what: &str, reply: Reply) {
        let place = (world, what.to_owned());
        self.site.replies.lock().unwrap().insert(place, reply);
    }

    /// Who is in the school of this world, or how the question ends.
    pub fn school_of(&self, world: usize, everybody: Everybody) {
        let mut people = self.site.people.lock().unwrap();
        people.insert(world_of(world), everybody);
    }

    pub fn asked_for_names(&self) -> Vec<(World, usize)> {
        self.site.asked_for_names.lock().unwrap().clone()
    }

    pub fn recorder(&self) -> Recorder {
        let outside = Outside {
            observations: self.site.clone(),
            names: self.site.clone(),
            clock: self.site.clock.clone(),
            compare: self.compare,
        };
        Recorder::new(outside, self.app.clone(), self.limits.clone()).unwrap()
    }

    fn with_worlds<T>(&self, act: impl FnOnce(&Worlds<'_>) -> T) -> T {
        let worlds = self.apps.map(|app| TestWorld {
            id: TestWorldId::new(format!("world-{app}")).unwrap(),
            app: app_of(app),
            database: machine(&format!("database-{app}")),
            beside: None,
        });
        let [old, old_again, old_with_wish, new, new_with_wish] = &worlds;
        let scenes = self.check.scenes.as_slice().iter();
        let mut people: Vec<_> = scenes.map(|scene| scene.person.clone()).collect();
        people.extend(self.author.clone());
        act(&Worlds {
            old_check: &self.check,
            new_check: self.new_check.as_ref().unwrap_or(&self.check),
            people: &people,
            release: &new_release(),
            old,
            old_again,
            old_with_wish,
            new,
            new_with_wish,
        })
    }

    pub fn tries(&self) -> Result<CompareInput, CheckError> {
        let input = self.with_worlds(|worlds| run(self.recorder().record(worlds)))?;
        for (name, run) in NAMES.iter().zip(five(&input)) {
            let all = run.steps.len() == input.steps.len();
            assert!(run.steps.keys().all(|key| input.steps.contains(key)));
            // Whoever compares sees at once if something is missing.
            assert_eq!(
                run.state == RunState::Complete,
                all,
                "{name}: {:?}",
                run.state
            );
            assert_eq!(
                run.state == RunState::Missing,
                run.steps.is_empty(),
                "{name}"
            );
        }
        Ok(input)
    }

    pub fn records(&self) -> CompareInput {
        self.tries().unwrap()
    }

    pub fn compares(&self) -> Result<Compared, CheckError> {
        self.with_worlds(|worlds| run(self.recorder().compare(worlds)))
    }

    /// The plain new app in the worlds B and B+, next to itself.
    fn with_two<T>(&self, act: impl FnOnce(&Twice<'_>) -> T) -> T {
        let [one, other] = [self.apps[B], self.apps[B_PLUS]].map(|app| TestWorld {
            id: TestWorldId::new(format!("world-{app}")).unwrap(),
            app: app_of(app),
            database: machine(&format!("database-{app}")),
            beside: None,
        });
        let release = NewRelease {
            owner_checks: self.owner_checks.clone(),
            ..new_release()
        };
        act(&Twice {
            release: &release,
            one: &one,
            other: &other,
        })
    }

    pub fn tries_twice(&self) -> Result<CompareInput, CheckError> {
        self.with_two(|two| run(self.recorder().record_twice(two)))
    }

    pub fn compares_with_itself(&self) -> Result<Itself, CheckError> {
        self.with_two(|two| run(self.recorder().with_itself(two)))
    }

    /// Every request, in the order in which they began.
    pub fn seen(&self) -> Vec<Seen> {
        self.site.seen.lock().unwrap().clone()
    }

    /// The requests to one world.
    pub fn asked(&self, world: usize) -> Vec<String> {
        let seen = self.seen().into_iter().filter(|seen| seen.world == world);
        seen.map(|seen| seen.what).collect()
    }
}

pub fn five(input: &CompareInput) -> [&Run; 5] {
    [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus]
}

pub fn key(journey: &str, step: u16, who: &str) -> StepKey {
    StepKey {
        journey: JourneyId::new(journey).unwrap(),
        step,
        person: person(who),
    }
}

/// A step of the check, by `pupil-1`.
pub fn step(run: &Run, number: u16) -> &RecordedStep {
    &run.steps[&key("check", number, "pupil-1")]
}

/// The page as text.
pub fn text(step: &RecordedStep) -> String {
    let page = step.page.as_ref().unwrap();
    String::from_utf8(page.body.clone()).unwrap()
}

pub fn operations(step: &RecordedStep) -> Vec<&str> {
    step.operations
        .iter()
        .map(|one| one.operation.as_str())
        .collect()
}

/// It has a page, and the reader of pages gives up on it.
pub fn is_too_much(step: &RecordedStep) -> bool {
    let page = step.page.as_ref();
    page.is_ok_and(|page| yours_pages::read(&page.body).is_err())
}

pub fn no_page(step: &RecordedStep) -> Option<NoPage> {
    step.page.as_ref().err().copied()
}

/// For a recorder that a test makes itself.
impl Stage {
    pub fn observations(&self) -> Arc<dyn Observations> {
        self.site.clone()
    }

    pub fn names(&self) -> Arc<dyn Names> {
        self.site.clone()
    }

    pub fn clock(&self) -> Arc<dyn Clock> {
        self.site.clock.clone()
    }
}
