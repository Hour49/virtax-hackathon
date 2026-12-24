//! A small site for the runner to visit, and short ways to write a check and to read its run.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use yours_checks::run::Runner;
use yours_core::Answer;
use yours_core::formats::check::{Check, Failure};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{FamilyId, MachineId, PersonId, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{DialError, Method, Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, Observation, Observations, StepRun, VisitError,
};
use yours_testkit::build::{family, machine};

pub type Reply = Result<Page, VisitError>;

/// One request, as text, so that a failed test can be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub machine: String,
    pub person: String,
    /// Such as `GET /assignments`.
    pub what: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// It gives the answers of a test and writes down every question.
pub struct Site {
    replies: Mutex<BTreeMap<String, VecDeque<Reply>>>,
    record: Result<Option<Value>, StoreError>,
    visits: Mutex<Vec<Visit>>,
    reads: Mutex<Vec<(TestWorldId, PersonId, ExtraRef)>>,
}

impl Site {
    pub fn new() -> Self {
        Self {
            replies: Mutex::default(),
            record: Ok(None),
            visits: Mutex::default(),
            reads: Mutex::default(),
        }
    }

    /// The answer to a request such as `POST /steps`. The next one for the same request comes after
    /// it, and the last one repeats. What has no answer is a page with the status 404.
    pub fn on(self, what: &str, reply: Reply) -> Self {
        let mut replies = self.replies.lock().unwrap();
        replies.entry(what.to_owned()).or_default().push_back(reply);
        drop(replies);
        self
    }

    /// A page of the app with this in its `main`.
    pub fn page(self, path: &str, main: &str) -> Self {
        self.on(&format!("GET {path}"), page(200, in_the_app(main)))
    }

    /// The answer to every question about a record.
    pub fn record(mut self, record: Result<Option<Value>, StoreError>) -> Self {
        self.record = record;
        self
    }

    pub fn visits(&self) -> Vec<Visit> {
        self.visits.lock().unwrap().clone()
    }

    /// Every request, such as `GET /assignments`.
    pub fn asked(&self) -> Vec<String> {
        self.visits().into_iter().map(|visit| visit.what).collect()
    }

    pub fn posts(&self) -> Vec<Visit> {
        let mut visits = self.visits();
        visits.retain(|visit| visit.what.starts_with("POST "));
        visits
    }

    pub fn reads(&self) -> Vec<(TestWorldId, PersonId, ExtraRef)> {
        self.reads.lock().unwrap().clone()
    }
}

impl Observations for Site {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        let method = match request.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        let what = format!("{method} {}", request.path);
        let mut replies = self.replies.lock().unwrap();
        let reply = match replies.get_mut(&what) {
            Some(replies) if replies.len() > 1 => replies.pop_front().unwrap(),
            Some(replies) => replies[0].clone(),
            None => page(404, in_the_app("<h1>Page not found</h1>")),
        };
        self.visits.lock().unwrap().push(Visit {
            machine: machine.to_string(),
            person: person.to_string(),
            what,
            headers: request.headers.clone(),
            body: String::from_utf8(request.body.clone()).unwrap(),
        });
        let operations = Vec::new();
        Box::pin(async {
            reply.map(|page| Observation {
                page,
                operations,
                form_id: None,
            })
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        let read = (world.clone(), person.clone(), record.clone());
        self.reads.lock().unwrap().push(read);
        let answer = self.record.clone();
        Box::pin(async { answer })
    }
}

pub fn page(status: u16, html: impl AsRef<[u8]>) -> Reply {
    Ok(Page {
        status,
        headers: vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
        body: html.as_ref().to_vec(),
    })
}

pub fn redirect(status: u16, to: &str) -> Reply {
    Ok(Page {
        status,
        headers: vec![("location".into(), to.into())],
        body: Vec::new(),
    })
}

/// The request arrived, and no whole answer came back.
pub fn lost() -> Reply {
    let why = "the connection was cut".to_owned();
    Err(DialError::NoAnswer { why }.into())
}

/// A whole page as the class app sends it.
pub fn in_the_app(main: &str) -> String {
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Classroom</title>
<link rel="stylesheet" href="/app.css">
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="top"><a class="brand" href="/">Classroom</a></header>
<nav aria-label="Main">
<a href="/assignments">Assignments</a>
<a href="/messages">Messages</a>
</nav>
<main id="main" tabindex="-1">
{main}
</main>
<footer>One place for schoolwork and conversations.</footer>
</body>
</html>
"##
    )
}

/// A document with these scenes. Every link, heading, label and button in them is declared.
pub fn document(scenes: Value) -> Value {
    let mut names = BTreeMap::from([
        ("links", BTreeSet::new()),
        ("headings", BTreeSet::new()),
        ("labels", BTreeSet::new()),
    ]);
    declare(&scenes, &mut names);
    json!({
        "version": 1,
        "names": {
            "links": names["links"],
            "headings": names["headings"],
            "labels": names["labels"],
            "records": [{
                "name": "step",
                "key_pattern": "assignment-{assignment}.step-{n}",
                "meaning": "Whether this pupil has ticked this step.",
                "example": {"done": false},
            }],
        },
        "scenes": scenes,
    })
}

fn declare(part: &Value, names: &mut BTreeMap<&str, BTreeSet<String>>) {
    match part {
        Value::Object(fields) => {
            for (key, value) in fields {
                let list = match key.as_str() {
                    "link" => "links",
                    "heading" => "headings",
                    "label" | "button" => "labels",
                    _ => {
                        declare(value, names);
                        continue;
                    }
                };
                let name = value.as_str().unwrap().to_owned();
                names.get_mut(list).unwrap().insert(name);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| declare(item, names)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

pub fn read(document: Value) -> Check {
    serde_json::from_value(document).unwrap()
}

/// A check with one scene of `pupil-1`.
pub fn check(steps: Value) -> Check {
    read(document(json!([{"as": "pupil-1", "steps": steps}])))
}

pub fn world() -> TestWorld {
    TestWorld {
        beside: None,
        id: TestWorldId::new("world-1").unwrap(),
        app: machine("app-1"),
        database: machine("database-1"),
    }
}

/// Runs the check of the wish `family-steps`.
pub fn run(site: &Arc<Site>, check: &Check) -> Result<CheckRun, CheckError> {
    run_for(Some(&family("family-steps")), site, check)
}

pub fn run_for(
    wish: Option<&FamilyId>,
    site: &Arc<Site>,
    check: &Check,
) -> Result<CheckRun, CheckError> {
    let runner = Runner::new(site.clone()).unwrap();
    yours_testkit::run(runner.run(check, wish, &world()))
}

/// A word for each step: `ok`, the reason why it failed, or `-` if it was not reached.
pub fn outcomes(run: &CheckRun) -> Vec<String> {
    let word = |step: &StepRun| match step {
        StepRun::Passed => "ok".to_owned(),
        StepRun::Failed(failure) => reason(failure),
        StepRun::NotReached => "-".to_owned(),
    };
    run.steps.iter().map(word).collect()
}

fn reason(failure: &Failure) -> String {
    let reason = serde_json::to_value(failure.reason).unwrap();
    reason.as_str().unwrap().to_owned()
}

/// Runs these steps on a site and gives a word for each. One of them must expect something.
pub fn steps(site: Site, steps: Value) -> (Vec<String>, Arc<Site>) {
    let site = Arc::new(site);
    let run = run(&site, &check(steps)).unwrap();
    (outcomes(&run), site)
}

/// Opens a page with this in its `main` and does one step there. It gives the word for this step, and
/// what was asked after the first page.
pub fn step(main: &str, step: Value) -> (String, Vec<Visit>) {
    let site = Site::new().page("/", main);
    let (mut words, site) = steps(site, json!([{"open": "/"}, {"expect_status": 200}, step]));
    assert_eq!(words[..2], ["ok", "ok"]);
    (words.remove(2), site.visits().split_off(1))
}
