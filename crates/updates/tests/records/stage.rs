//! One person with small records in two test worlds, and an app in each.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::formats::class_app_v1::ExtraValue;
use yours_core::ids::{ExtraKey, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::DialError;
use yours_core::ports::updates::{OnePerson, RecordsOfPeople};
use yours_core::ports::versions::{CheckError, Observation, VisitError};
use yours_core::serves::World;
use yours_core::version::Verdict;
use yours_testkit::answers::{FakeApp, asks_for, html};
use yours_testkit::build::{family, machine, person, release, school_time};
use yours_testkit::live::FakeLive;
use yours_testkit::run;
use yours_testkit::school::{Extra, School};
use yours_testkit::system::FakeClock;
use yours_updates::records::Records;

pub const PERSON: &str = "pupil-1";
pub const FAMILY: &str = "reading-steps";

type Answer = Result<Observation, VisitError>;

/// The pages of an app. Every other address is a page with 404.
pub struct App {
    pages: BTreeMap<String, Answer>,
    /// Each of them is there once, before the page.
    at_first: Mutex<BTreeMap<String, Answer>>,
}

impl App {
    pub fn new<P: Into<String>>(pages: impl IntoIterator<Item = (P, Answer)>) -> Self {
        let pages = pages.into_iter();
        Self {
            pages: pages.map(|(path, page)| (path.into(), page)).collect(),
            at_first: Mutex::default(),
        }
    }

    /// The first visit of this address gets this answer.
    pub fn at_first(self, path: &str, answer: Answer) -> Self {
        let mut first = self.at_first.lock().unwrap();
        first.insert(path.to_owned(), answer);
        drop(first);
        self
    }

    fn answer(&self, path: &str) -> Answer {
        let first = self.at_first.lock().unwrap().remove(path);
        let page = first.or_else(|| self.pages.get(path).cloned());
        page.unwrap_or_else(|| Ok(html(404, "There is no such page")))
    }
}

/// A page that asks for these records of the person, with links to these addresses.
pub fn page(keys: &[&str], links: &[&str]) -> Answer {
    let links = links
        .iter()
        .map(|to| format!("<a href=\"{to}\">A link</a>"));
    let mut page = html(200, &links.collect::<String>());
    page.operations = keys.iter().map(|key| asks_for(FAMILY, key)).collect();
    Ok(page)
}

/// An app with one page.
pub fn asks(keys: &[&str]) -> App {
    App::new([("/", page(keys, &[]))])
}

pub fn html_of(body: &str) -> Vec<u8> {
    body.as_bytes().to_vec()
}

pub fn no_answer() -> VisitError {
    let why = "the app hung up".to_owned();
    DialError::NoAnswer { why }.into()
}

pub struct Stage {
    pub live: Arc<FakeLive>,
    pub app: Arc<FakeApp>,
    new_world: TestWorld,
    endless_pages: Vec<String>,
}

fn world(name: &str) -> TestWorld {
    TestWorld {
        id: TestWorldId::new(name).unwrap(),
        app: machine(&format!("app-of-{name}")),
        database: machine(&format!("database-of-{name}")),
        beside: None,
    }
}

/// The person has these records. Somebody else has one of the same wish, and the person one of another
/// wish.
fn school(keys: &[&str]) -> School {
    let extra = |family_id: &str, who: &str, key: &str| Extra {
        family: family(family_id),
        person: person(who),
        key: ExtraKey::new(key).unwrap(),
        value: ExtraValue::try_from(serde_json::json!({ "done": true })).unwrap(),
    };
    let mut school = School::invented();
    school.extras = keys.iter().map(|key| extra(FAMILY, PERSON, key)).collect();
    school
        .extras
        .push(extra(FAMILY, "pupil-2", "of-somebody-else"));
    school
        .extras
        .push(extra("another-wish", PERSON, "of-another-wish"));
    school
}

impl Stage {
    /// Which keys the store of each world has, and what each version does.
    pub fn new(old_keys: &[&str], new_keys: &[&str], old: App, new: App) -> Self {
        let live = Arc::new(FakeLive::default());
        for (name, keys, of) in [
            ("old", old_keys, "release-1"),
            ("new", new_keys, "release-2"),
        ] {
            let id = World::Test(world(name).id);
            live.add_world(id, school(keys), release(of));
        }
        let app = FakeApp::new(move |asked| {
            let pages = if asked.machine == world("old").app {
                &old
            } else {
                assert_eq!(asked.machine, world("new").app);
                &new
            };
            pages.answer(&asked.request.path)
        });
        Self {
            live,
            app: Arc::new(app),
            new_world: world("new"),
            endless_pages: vec![],
        }
    }

    pub fn named_endless(mut self, page: &str) -> Self {
        self.endless_pages.push(page.to_owned());
        self
    }

    /// Its database is gone, and the app still answers.
    pub fn without_the_new_store(mut self) -> Self {
        self.new_world.id = TestWorldId::new("nowhere").unwrap();
        self
    }

    pub fn are_found(&self) -> Result<Verdict, CheckError> {
        let records = Records {
            live: self.live.clone(),
            observations: self.app.clone(),
            clock: Arc::new(FakeClock::new(school_time())),
        };
        run(records.are_found(&OnePerson {
            person: &person(PERSON),
            family: &family(FAMILY),
            endless_pages: &self.endless_pages.iter().cloned().collect(),
            old_with_wish: &world("old"),
            new_with_wish: &self.new_world,
        }))
    }
}
