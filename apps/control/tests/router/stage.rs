//! The fakes, a router on top of them, and a browser that only does what we tell it.

pub use crate::watch::{Plan, html};
use crate::watch::{Sent, Site, Watch};
use control::router::{OurPage, Outside, Router, Settings, Show, Typed, View, ViewError};
use http::{Request, Response};
use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Builder;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{BuildHash, Epoch, PersonId, PointId, UpdateId};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, Session, Switch};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{
    Approval, Candidate, Part, Sharing, TestedVersion, Tries, Try, UpdateState, UsedBefore,
    Verdict, VersionRecord,
};
use yours_testkit::build::{built, file, operation, person, release, school_time, version, wish};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::Inside;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::orders::Turns;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::plan::new_update;

pub const HOST: &str = "yours.test";
pub const ANA: &str = "pupil-1";
pub const BEN: &str = "pupil-2";
pub const ZOE: &str = "pupil-3";
/// Has no wish.
pub const NICO: &str = "pupil-4";
/// What the person typed into the form `text=hello`.
pub fn hello() -> Option<Typed> {
    Some(Typed(vec![("text".to_owned(), "hello".to_owned())]))
}

/// What our own pages begin with here.
pub const OURS: &str = "our page ";
const FORM: &str = "application/x-www-form-urlencoded";

/// Tokio's clock stands still. It jumps to the next wait when nothing else is left to do.
pub fn play<T>(test: impl Future<Output = T>) -> T {
    let mut builder = Builder::new_current_thread();
    let runtime = builder.enable_all().start_paused(true).build().unwrap();
    runtime.block_on(test)
}

/// Goes on when everybody else waits for something.
pub async fn settle() {
    tokio::time::sleep(Duration::from_millis(1)).await;
}

pub fn text(answer: &Response<Vec<u8>>) -> String {
    String::from_utf8_lossy(answer.body()).into_owned()
}

/// All values of a header, in order.
pub fn all<'a>(answer: &'a Response<Vec<u8>>, name: &str) -> Vec<&'a str> {
    let values = answer.headers().get_all(name).iter();
    values.map(|value| value.to_str().unwrap()).collect()
}

/// Two releases are built, `release-1` is live, and everyone is on the main app. The versions `steps`
/// and `colours` are built, and nobody uses them.
#[derive(Clone)]
pub struct Stage {
    pub live: Arc<FakeLive>,
    pub ledger: Arc<FakeLedger>,
    pub fleet: Arc<FakeFleet>,
    pub clock: Arc<FakeClock>,
    pub turns: Arc<Turns>,
    pub watch: Arc<Watch>,
    pub router: Arc<Router>,
    /// The addresses that this router gave our page for its frame, and that nobody has asked for yet.
    pub waiting: Arc<Mutex<BTreeSet<String>>>,
    outside: Outside,
}

fn app(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

impl Stage {
    pub async fn new() -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let platform = Arc::new(FakePlatform::default());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        // A test world needs data. Only the pages of wishes make one.
        let fleet = fleet.with_live(live.clone());
        let (fleet, turns) = (Arc::new(fleet), Arc::<Turns>::default());
        let watch = Arc::new(Watch::new(
            live.clone(),
            platform,
            fleet.clone(),
            clock.clone(),
            turns.clone(),
        ));
        let outside = Outside {
            live: watch.clone(),
            release: watch.clone(),
            ledger: ledger.clone(),
            fleet: watch.clone(),
            dialer: watch.clone(),
            passes: watch.clone(),
            pages: watch.clone(),
            clock: clock.clone(),
            ids: Arc::new(FakeIds::default()),
        };
        let settings = Settings::new("https", HOST);
        let stage = Self {
            live,
            ledger,
            fleet,
            clock,
            turns,
            watch,
            router: Arc::new(Router::start(outside.clone(), settings).await),
            waiting: Arc::default(),
            outside,
        };
        stage.build().await;
        stage
    }

    async fn build(&self) {
        let first = self.base("a", "release-1").await;
        self.base("b", "release-2").await;
        self.publish("steps", &first).await;
        self.publish("colours", &first).await;
    }

    async fn base(&self, letter: &str, id: &str) -> PointId {
        let who = file("pages/who.php", &format!("the main app of {id}"));
        let inside = Inside {
            files: [(who.path, who.content)].into(),
            ..Inside::default()
        };
        let watch = Arc::downgrade(&self.watch);
        let site = Arc::new(Site { watch });
        self.fleet.add_app(&app(letter), site, inside).unwrap();
        let id = release(id);
        let school = self.fleet.capture_school(&id).await.unwrap();
        let base = self.fleet.build_base(&id, &app(letter), &school).await;
        base.unwrap()
    }

    async fn publish(&self, id: &str, parent: &PointId) {
        let build = NewBuild {
            version: version(id),
            parent: parent.clone(),
            files: vec![file("pages/who.php", id)],
        };
        self.fleet.publish(&build).await.unwrap();
        self.ledger.save_version(&built(id)).await.unwrap();
    }

    /// The program ended and starts again. Views, forms and the gate are only in its memory.
    pub async fn restart(&mut self) {
        self.restart_with(|_, _| {}).await;
    }

    /// The same, with other settings or other parts outside.
    pub async fn restart_with(&mut self, change: impl FnOnce(&mut Settings, &mut Outside)) {
        let (mut settings, mut outside) = (Settings::new("https", HOST), self.outside.clone());
        change(&mut settings, &mut outside);
        self.router = Arc::new(Router::start(outside, settings).await);
        self.waiting = Arc::default();
    }

    pub fn hash(id: &str) -> BuildHash {
        built(id).build.unwrap().hash
    }

    /// The owner said yes to this build.
    pub async fn share(&self, id: &str) {
        self.change_version(id, |record| record.sharing = Sharing::Shared)
            .await;
        let approval = Approval {
            build: Self::hash(id),
            by: person("owner-1"),
            at: self.clock.now(),
            taken_back: None,
        };
        self.ledger.approve(&approval).await.unwrap();
    }

    pub async fn change_version(&self, id: &str, change: impl FnOnce(&mut VersionRecord)) {
        let record = self.ledger.version(&version(id)).await.unwrap();
        let mut record = record.unwrap();
        change(&mut record);
        self.ledger.save_version(&record).await.unwrap();
    }

    pub async fn change(&self, name: &str, change: AccessChange) -> Epoch {
        let (person, now) = (person(name), self.clock.now());
        let changed = self.live.change_access(&World::Live, &person, &change, now);
        changed.await.unwrap().last_epoch()
    }

    /// The person uses this version from now on. The answer is its epoch.
    pub async fn moves_to(&self, name: &str, id: &str) -> Epoch {
        self.change(name, AccessChange::MoveTo(wish(id))).await
    }

    /// For an hour.
    pub async fn tries(&self, name: &str, id: &str) -> Epoch {
        let change = AccessChange::StartTrial {
            version: version(id),
            until: self.clock.now().plus(3600),
            copies: None,
        };
        self.change(name, change).await
    }

    /// In the database: everyone keeps their version, on `release-2`.
    pub async fn switch(&self) {
        let everyone = self.live.everyone(&World::Live).await.unwrap();
        let people = everyone.into_iter();
        let switch = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: people
                .map(|(person, access)| (person, access.version().clone()))
                .collect(),
        };
        self.does(&switch).await;
    }

    async fn does(&self, switch: &Switch) {
        self.live.close_gate(&World::Live).await.unwrap();
        self.live.switch(&World::Live, switch).await.unwrap();
        self.live.open_gate(&World::Live).await.unwrap();
    }

    /// One more wish, built on this release.
    pub async fn adds(&self, id: &str, on: &str) {
        let base = self.ledger.base(&release(on)).await.unwrap().unwrap();
        self.publish(id, &base.point).await;
        self.change_version(id, |record| {
            record.build.as_mut().unwrap().release = release(on);
        })
        .await;
    }

    /// A whole update to `release-2`, as the ledger and the live database have it afterwards. Whoever used
    /// "steps" has its new build "steps-2". Whoever used "colours" keeps it, because no try passed. The
    /// people of every other version are on the main app, for the same reason.
    pub async fn updates(&self) {
        self.adds("steps-2", "release-2").await;
        let everyone = self.live.everyone(&World::Live).await.unwrap();
        let id = UpdateId::new("the-update").unwrap();
        let mut update = new_update(id, release("release-1"), release("release-2"));
        let mut people = vec![];
        for (person, access) in everyone {
            let mut to = AppVersion::Main;
            if let AppVersion::Wish(old) = access.version() {
                let last = match old.as_str() {
                    "steps" => {
                        to = wish("steps-2");
                        Try::Built(passed("steps-2", &person))
                    }
                    "colours" => {
                        to = wish("colours");
                        Try::NotUsable
                    }
                    _ => Try::NotUsable,
                };
                update.versions.insert(old.clone(), tried(last));
                let before = UsedBefore {
                    version: old.clone(),
                    last_epoch: access.last_epoch(),
                };
                update.used_before.insert(person.clone(), before);
            }
            people.push((person, to));
        }
        let switch = Switch {
            operation: operation("the-update"),
            from: release("release-1"),
            to: release("release-2"),
            people,
        };
        self.does(&switch).await;
        update.state = UpdateState::Done;
        update.cleared_up = true;
        self.ledger.save_update(&update).await.unwrap();
    }

    /// A new session of this person, for a week.
    pub async fn signs_in(&self, name: &str, key: &str) -> Secret<String> {
        let session = Session {
            key: Secret::new(key.to_owned()),
            person: person(name),
            until: self.clock.now().plus(7 * 24 * 3600),
        };
        self.live.add_session(&session).await.unwrap();
        session.key
    }

    /// The key now belongs to another person. No sign-in does that: a key is random and used once.
    pub async fn gives_the_key_to(&self, key: &Secret<String>, name: &str) {
        self.live.end_session(key).await.unwrap();
        self.signs_in(name, key.expose()).await;
    }

    /// Signs in and asks for a view.
    pub async fn view(&self, name: &str, show: Show) -> Result<View, ViewError> {
        let key = self.signs_in(name, &format!("the session of {name}")).await;
        self.router.view(&key, show).await
    }

    /// Our page has opened its frame, and nothing was asked for in it yet.
    pub async fn opens(&self, name: &str, show: Show) -> Tab {
        let view = self.view(name, show).await.unwrap();
        self.enter(view).await
    }

    pub async fn enter(&self, view: View) -> Tab {
        let answer = self.ask(enter(&view)).await;
        assert_eq!(answer.status(), 303, "{}", text(&answer));
        let cookies = all(&answer, "set-cookie");
        let cookie = cookies[0].split(';').next().unwrap().to_owned();
        Tab {
            stage: self.clone(),
            view,
            cookie,
        }
    }

    /// Whatever the answer is, it protects the browser.
    pub async fn ask(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        if let Some(Ok(host)) = request.headers().get("host").map(|host| host.to_str()) {
            self.waiting.lock().unwrap().remove(host);
        }
        let answer = self.router.answer(request).await;
        assert_ne!(answer.status(), 501, "{}", text(&answer));
        crate::headers::assert_protected(&answer);
        answer
    }

    /// The page that we show in place of the app.
    pub fn ours(&self, answer: &Response<Vec<u8>>) -> OurPage {
        let text = text(answer);
        let number = text.strip_prefix(OURS);
        let Some(number) = number.and_then(|number| number.parse().ok()) else {
            panic!("this is not our page: {} {text}", answer.status());
        };
        let page = self.watch.said(number);
        assert_eq!(answer.status(), page.status(), "{page:?}");
        page
    }

    pub fn last_sent(&self) -> Sent {
        self.watch.sent().pop().unwrap()
    }

    pub async fn epoch(&self, name: &str) -> Epoch {
        let access = self.live.access(&World::Live, &person(name)).await;
        access.unwrap().unwrap().epoch()
    }

    pub async fn back_to_main(&self, name: &str) -> Epoch {
        self.change(name, AccessChange::MoveTo(AppVersion::Main))
            .await
    }
}

fn tried(last: Try) -> TestedVersion {
    let tries = Tries {
        parent: None,
        number: 3,
        last,
    };
    TestedVersion {
        tries: Some(tries),
        ..TestedVersion::default()
    }
}

fn passed(id: &str, person: &PersonId) -> Candidate {
    let parts = [Part::OwnCheck, Part::OwnerChecks, Part::Comparison];
    Candidate {
        version: version(id),
        build: Stage::hash(id),
        how: None,
        found: parts.map(|part| (part, Verdict::Passed)).into(),
        records_of: [(person.clone(), Verdict::Passed)].into(),
        had_in_the_copy: [].into(),
        owner: None,
        not_seen: Default::default(),
    }
}

pub fn enter(view: &View) -> Request<Vec<u8>> {
    let request = Request::get(view.enter.expose().as_str());
    let request = request.header("host", &view.address);
    request
        .header("sec-fetch-dest", "iframe")
        .body(vec![])
        .unwrap()
}

/// The frame with one view, in a browser.
#[derive(Clone)]
pub struct Tab {
    pub stage: Stage,
    pub view: View,
    /// `name=value`
    pub cookie: String,
}

impl Tab {
    pub fn page(&self, path: &str) -> Request<Vec<u8>> {
        let request = Request::get(path).header("host", &self.view.address);
        let request = request.header("cookie", &self.cookie);
        let request = request.header("sec-fetch-dest", "iframe");
        request.body(vec![]).unwrap()
    }

    pub fn save(&self, path: &str, body: &str) -> Request<Vec<u8>> {
        let mut request = self.page(path);
        *request.method_mut() = http::Method::POST;
        *request.body_mut() = body.as_bytes().to_vec();
        let origin = format!("https://{}", self.view.address);
        let headers = request.headers_mut();
        headers.insert("origin", origin.parse().unwrap());
        headers.insert("content-type", FORM.parse().unwrap());
        request
    }

    pub async fn get(&self, path: &str) -> Response<Vec<u8>> {
        self.stage.ask(self.page(path)).await
    }

    pub async fn post(&self, path: &str, body: &str) -> Response<Vec<u8>> {
        self.stage.ask(self.save(path, body)).await
    }

    /// Opens a page, and says which form ID the app got for it.
    pub async fn form(&self) -> String {
        let answer = self.get("/form").await;
        assert_eq!(answer.status(), 200, "{}", text(&answer));
        let sent = self.stage.last_sent();
        sent.header("x-app-form-id").unwrap().to_owned()
    }

    /// Shows a page of the app, and nothing else.
    pub async fn shows(&self, path: &str) -> String {
        let answer = self.get(path).await;
        assert_eq!(answer.status(), 200, "{}", text(&answer));
        text(&answer)
    }
}
