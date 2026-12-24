//! The fakes that a builder works on, and a look at the questions that the AI got.

use crate::build::{Ports, Settings};
use crate::versions::Machines;
use std::sync::Arc;
use yours_core::formats::change::SourceFile;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{Hash, PersonId, PointId};
use yours_core::operation::{Hook, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::model::Question;
use yours_core::ports::versions::Checks;
use yours_testkit::build::{extra, file, person, release, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::{Extra, School};
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;

pub const NOTHING: [&str; 0] = [];

/// The family of the wish. It is no ID that stands anywhere else.
pub const FAMILY: &str = "f7c2";

pub fn settings() -> Settings {
    Settings {
        model: "a-model".to_owned(),
        max_answer_tokens: 16_000,
    }
}

/// The files of a small app.
pub fn app() -> Vec<SourceFile> {
    vec![
        file("pages/home.php", "home\n"),
        file("pages/tasks.php", "one\ntwo\n"),
    ]
}

/// What only the live database has. A test world that has it too was made from the wrong one.
pub fn live_only() -> (PersonId, ExtraRef) {
    (person("teacher-1"), extra("live-only", "mark"))
}

/// A clone is the same fakes.
#[derive(Clone)]
pub struct Fakes {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub clock: Arc<FakeClock>,
    pub fleet: Arc<FakeFleet>,
    /// What the builder gets as its fleet, and for the files in the machines.
    pub machines: Arc<Machines>,
    pub connections: Arc<FakeConnections>,
    pub model: Arc<FakeModel>,
    /// Empty at first: then nobody knows the owner's checks.
    pub releases: Arc<FakeReleases>,
    /// All that was there before the builder did something.
    before: Vec<String>,
}

impl Fakes {
    /// `release-1` is live, and `program` runs in its machines.
    pub fn new(
        program: Arc<dyn GuestApp>,
        files: Vec<SourceFile>,
        answers: Vec<Recording>,
    ) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let mut school = School::invented();
        let (person, record) = live_only();
        school.extras.push(Extra {
            family: record.family,
            person,
            key: record.key,
            value: serde_json::json!(true).try_into().unwrap(),
        });
        let live = Arc::new(FakeLive::new(school, release("release-1")));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let connections = FakeConnections::new(platform.clone(), live.clone());
        let mut fakes = Self {
            machines: Machines::new(&fleet, &platform, &ledger),
            connections: Arc::new(connections),
            platform,
            ledger,
            clock,
            fleet,
            live,
            model: Arc::new(FakeModel::new(answers)),
            releases: Arc::default(),
            before: vec![],
        };
        fakes.add_release("release-1", program, files);
        fakes
    }

    /// Returns the clean point of the release's main app. Its test school is its own.
    pub fn add_release(
        &mut self,
        id: &str,
        program: Arc<dyn GuestApp>,
        files: Vec<SourceFile>,
    ) -> PointId {
        let image = format!("app@sha256:{}", Hash::of(id.as_bytes()));
        let reference = ImageRef::new(image).unwrap();
        let source = AppSource::Image { reference };
        let files = files.into_iter().map(|file| (file.path, file.content));
        let inside = Inside {
            files: files.collect(),
            ..Inside::default()
        };
        self.fleet.add_app(&source, program, inside).unwrap();
        let release = release(id);
        let point = run(async {
            let school = self.fleet.capture_school(&release).await.unwrap();
            let base = self.fleet.build_base(&release, &source, &school).await;
            base.unwrap()
        });
        self.nothing_is_ours();
        point
    }

    /// What is there now does not count as left behind.
    pub fn nothing_is_ours(&mut self) {
        self.before = self.platform.everything();
    }

    /// Every machine, disk, network and point that the builder made and that is still there.
    pub fn left(&self) -> Vec<String> {
        let mut all = self.platform.everything();
        all.retain(|one| !self.before.contains(one));
        all
    }

    pub fn ports(&self, checks: Arc<dyn Checks>, hook: Arc<dyn Hook>) -> Ports {
        Ports {
            model: self.model.clone(),
            checks,
            fleet: self.machines.clone(),
            connections: self.connections.clone(),
            workspace: self.machines.clone(),
            dialer: self.platform.clone(),
            store: self.live.clone(),
            release: self.live.clone(),
            ledger: self.ledger.clone(),
            releases: self.releases.clone(),
            clock: self.clock.clone(),
            runner: Arc::new(Runner::new(self.ledger.clone(), hook)),
        }
    }
}

/// The parts of a question in their order, each with its name and its text.
pub fn parts(question: &Question) -> Vec<(String, String)> {
    let start = question.input.get(..21).unwrap();
    let mark = start
        .strip_prefix("=== ")
        .unwrap()
        .strip_suffix(' ')
        .unwrap();
    let is_hex = |c| matches!(c, '0'..='9' | 'a'..='f');
    assert!(mark.chars().all(is_hex), "{start:?} starts no part");
    let mut parts: Vec<(String, String)> = vec![];
    for line in question.input.split_inclusive('\n') {
        let name = line.strip_prefix(start);
        match name.and_then(|name| name.strip_suffix(" ===\n")) {
            Some(name) => parts.push((name.to_owned(), String::new())),
            None => parts.last_mut().unwrap().1.push_str(line),
        }
    }
    parts
}

pub fn names(question: &Question) -> Vec<String> {
    parts(question).into_iter().map(|(name, _)| name).collect()
}

/// The text of a part. `None` if the question does not have it.
pub fn part(question: &Question, name: &str) -> Option<String> {
    let mut parts = parts(question);
    parts.retain(|(this, _)| this == name);
    assert!(parts.len() <= 1, "{name} is there twice");
    parts.pop().map(|(_, text)| text)
}

/// A text as a part holds it: to the letter, and with a line break at its end.
pub fn as_part(text: &str) -> Option<String> {
    let end = if text.ends_with('\n') { "" } else { "\n" };
    Some(format!("{text}{end}"))
}
