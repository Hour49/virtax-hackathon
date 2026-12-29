//! Two test worlds and the live one, each with the version `steps` in a machine, and an app that does
//! what the test says.

use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::site::Site;
use control::visits::{Outside, Settings, Visits};
use http::{Request, Response};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tokio::sync::Notify;
use yours_access::Access;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{ExtraKey, FamilyId, JobId, MachineId, PersonId, SaveStep, TestWorldId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::guest::{CommandResult, DialError, Method, Page, PageRequest};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Job, LiveStore, Saved, Session, StoreError,
};
use yours_core::ports::platform::{Machines, Networks, Size, Tag};
use yours_core::ports::versions::{Observation, Observations, VisitError};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::time::Time;
use yours_core::version::VersionRecord;
use yours_testkit::build::{
    built, extra, family, operation, person, release, school_time, version, wish,
};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

pub const ANA: &str = "pupil-1";
pub const BEN: &str = "pupil-2";
pub const PASS_KEY: [u8; 32] = [3; 32];
/// Synthetic, for tests only.
const DOORMAN: &str = "synthetic-doorman-key-for-tests-0001";
/// The wish that the version `steps` is.
pub const FAMILY: &str = "family-steps";

/// Tokio's clock stands still. It jumps to the next wait when nothing else is left to do.
pub fn play<T>(test: impl Future<Output = T>) -> T {
    let mut builder = Builder::new_current_thread();
    let runtime = builder.enable_all().start_paused(true).build().unwrap();
    runtime.block_on(test)
}

pub async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(1)).await;
}

/// The store, which can hold back whoever asks for assignments.
pub struct Slow {
    live: Arc<FakeLive>,
    pub holds: AtomicBool,
    pub go: Notify,
}

macro_rules! passed_on {
    ($($name:ident($($arg:ident: $kind:ty),*) -> $ok:ty, $error:ty;)*) => {$(
        fn $name<'a>(&'a self, $($arg: $kind),*) -> Answer<'a, $ok, $error> {
            self.live.$name($($arg),*)
        }
    )*};
}

impl LiveStore for Slow {
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            if matches!(read, Read::Assignments { .. }) && self.holds.load(Ordering::SeqCst) {
                self.go.notified().await;
            }
            self.live.read(from, read, now).await
        })
    }

    fn save<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            if self.holds.load(Ordering::SeqCst) {
                self.go.notified().await;
            }
            self.live.save(from, step, write, now).await
        })
    }

    passed_on! {
        read_v2(from: &'a Arrived, read: &'a Read, now: Time) -> Value, DataError;
        save_v2(from: &'a Arrived, step: SaveStep, write: &'a class_app_v2::Write, now: Time)
            -> Saved, DataError;
        record(world: &'a World, person: &'a PersonId, record: &'a ExtraRef) -> Option<Value>, StoreError;
        records(world: &'a World, person: &'a PersonId, family: &'a FamilyId) -> Vec<ExtraKey>, StoreError;
        role(world: &'a World, person: &'a PersonId) -> Option<Role>, StoreError;
        access(world: &'a World, person: &'a PersonId) -> Option<PersonAccess>, StoreError;
        everyone(world: &'a World) -> Vec<(PersonId, PersonAccess)>, StoreError;
        change_access(world: &'a World, person: &'a PersonId, change: &'a AccessChange, now: Time)
            -> PersonAccess, ChangeError;
        add_session(session: &'a Session) -> (), StoreError;
        session(key: &'a Secret<String>, now: Time) -> Option<Session>, StoreError;
        end_session(key: &'a Secret<String>) -> (), StoreError;
        add_job(job: &'a Job) -> (), StoreError;
        finish_job(job: &'a JobId) -> (), StoreError;
    }

    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        self.live.waiting_jobs()
    }
}

type Reply = Result<Page, DialError>;
type Script = Arc<dyn Fn(Call) -> Pin<Box<dyn Future<Output = Reply> + Send>> + Send + Sync>;

/// One page request, as the app has it.
#[derive(Clone)]
pub struct Call {
    pub machine: MachineId,
    pub request: PageRequest,
    data: Arc<DataEndpoint>,
}

impl Call {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.request.headers.iter();
        let found = headers.find(|(key, _)| key.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }

    pub fn pass(&self) -> String {
        self.header("x-app-pass").unwrap().to_owned()
    }

    pub fn form(&self) -> String {
        self.header("x-app-form-id").unwrap().to_owned()
    }

    /// The status, and the answer as JSON.
    pub async fn get(&self, path: &str) -> (u16, Value) {
        self.get_with(Some(&self.pass()), path).await
    }

    pub async fn get_with(&self, pass: Option<&str>, path: &str) -> (u16, Value) {
        self.ask(pass, Request::get(path), None).await
    }

    /// The first save of this page.
    pub async fn put(&self, key: &str, value: Value) -> u16 {
        let path = format!("/v1/extras/{FAMILY}/{key}");
        let request = Request::put(path);
        let body = Some(json!({ "value": value }));
        self.ask(Some(&self.pass()), request, body).await.0
    }

    pub async fn ask(
        &self,
        pass: Option<&str>,
        mut request: http::request::Builder,
        body: Option<Value>,
    ) -> (u16, Value) {
        request = request.header(KEY_HEADER, DOORMAN);
        request = request.header(MACHINE_HEADER, self.machine.as_str());
        if let Some(pass) = pass {
            request = request.header("x-app-pass", pass);
        }
        if body.is_some() {
            request = request.header("content-type", "application/json; charset=utf-8");
            request = request.header("x-app-step", "1");
            request = request.header("x-app-form-id", self.form());
        }
        let body = body.map(|body| body.to_string().into_bytes());
        let request = request.body(body.unwrap_or_default()).unwrap();
        let answer: Response<Vec<u8>> = self.data.answer(request).await;
        let value = serde_json::from_slice(answer.body()).unwrap_or_default();
        (answer.status().as_u16(), value)
    }

    pub fn page(&self, text: &str) -> Reply {
        page(200, &[("content-type", "text/html")], text)
    }
}

pub fn page(status: u16, headers: &[(&str, &str)], text: &str) -> Reply {
    let headers = headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()));
    Ok(Page {
        status,
        headers: headers.collect(),
        body: text.as_bytes().to_vec(),
    })
}

/// Does what the test wrote for the path. It remembers every request that came in.
#[derive(Default)]
pub struct App {
    scripts: Mutex<BTreeMap<String, Script>>,
    data: Mutex<Option<Arc<DataEndpoint>>>,
    came: Mutex<Vec<Call>>,
}

impl GuestApp for App {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let call = Call {
                machine: visit.machine.clone(),
                request: visit.request.clone(),
                data: self.data.lock().unwrap().clone().unwrap(),
            };
            self.came.lock().unwrap().push(call.clone());
            let path = call.request.path.split('?').next().unwrap().to_owned();
            let script = self.scripts.lock().unwrap().get(&path).cloned();
            match script {
                Some(script) => script(call).await,
                None => call.page("an empty page"),
            }
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

pub struct Stage {
    pub visits: Arc<Visits>,
    pub live: Arc<FakeLive>,
    pub slow: Arc<Slow>,
    pub ledger: Arc<FakeLedger>,
    pub platform: Arc<FakePlatform>,
    pub clock: Arc<FakeClock>,
    guest: Arc<App>,
    pub world: TestWorldId,
    pub other_world: TestWorldId,
    /// The apps of the two test worlds, and one of the live world.
    pub app: MachineId,
    pub other_app: MachineId,
    pub live_app: MachineId,
    /// The database of the first test world.
    pub database: MachineId,
}

impl Stage {
    pub async fn new() -> Self {
        Self::with(|_| {}).await
    }

    /// The clock of the program is a day behind the time that test worlds have.
    pub async fn with(change: impl FnOnce(&mut Settings)) -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(now()));
        let platform = Arc::new(FakePlatform::default());
        let guest = Arc::new(App::default());
        let image = ImageRef::new(format!("app@sha256:{}", "a".repeat(64))).unwrap();
        platform.add_image(&image, guest.clone(), Inside::default());
        ledger.save_version(&the_wish()).await.unwrap();
        let [world, other_world] = ["world-1", "world-2"].map(|id| TestWorldId::new(id).unwrap());
        prepare(&live, [&world, &other_world]).await;
        let steps = Purpose::App(Serves::Shared {
            version: version("steps"),
        });
        let start = async |world: World, purpose: Purpose| {
            machine(&platform, &ledger, &image, world, purpose).await
        };
        let test = World::Test(world.clone());
        let app = start(test.clone(), steps.clone()).await;
        let other_app = start(World::Test(other_world.clone()), steps.clone()).await;
        let live_app = start(World::Live, steps).await;
        let database = start(test, Purpose::Database).await;
        let slow = Arc::new(Slow {
            live: live.clone(),
            holds: AtomicBool::new(false),
            go: Notify::new(),
        });
        let key = Secret::new(PASS_KEY);
        let (store, books) = (slow.clone(), ledger.clone());
        let access = Arc::new(Access::new(key, clock.clone(), books, store, vec![]));
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone(), None);
        *guest.data.lock().unwrap() = Some(Arc::new(endpoint));
        let mut settings = Settings::new(school_time());
        change(&mut settings);
        let outside = Outside {
            live: slow.clone(),
            release: live.clone(),
            ledger: ledger.clone(),
            access,
            dialer: platform.clone(),
            clock: clock.clone(),
            ids: Arc::new(FakeIds::default()),
        };
        Self {
            visits: Arc::new(Visits::new(outside, settings)),
            live,
            slow,
            ledger,
            platform,
            clock,
            guest,
            world,
            other_world,
            app,
            other_app,
            live_app,
            database,
        }
    }

    pub fn on<F>(&self, path: &str, script: impl Fn(Call) -> F + Send + Sync + 'static)
    where
        F: Future<Output = Reply> + Send + 'static,
    {
        let script: Script = Arc::new(move |call| Box::pin(script(call)));
        let mut scripts = self.guest.scripts.lock().unwrap();
        scripts.insert(path.to_owned(), script);
    }

    /// Every request that reached an app.
    pub fn came(&self) -> Vec<Call> {
        self.guest.came.lock().unwrap().clone()
    }

    pub async fn visit(&self, name: &str, request: PageRequest) -> Result<Observation, VisitError> {
        self.visits.visit(&self.app, &person(name), &request).await
    }

    /// The form ID of a new page of this person.
    pub async fn form(&self, name: &str) -> String {
        self.visit(name, get("/a-form")).await.unwrap();
        self.came().last().unwrap().form()
    }

    /// The person has the record `a`, saved with a form of the app.
    pub async fn has_record(&self, world: &TestWorldId, name: &str, done: bool) {
        let world = World::Test(world.clone());
        let app = if world == World::Test(self.world.clone()) {
            &self.app
        } else {
            &self.other_app
        };
        self.on("/save-the-record", move |call: Call| async move {
            assert_eq!(call.put("a", json!({ "done": done })).await, 200);
            call.page("saved")
        });
        let person = person(name);
        let opened = self.visits.visit(app, &person, &get("/a-form")).await;
        opened.unwrap();
        let form = self.came().last().unwrap().form();
        let request = post("/save-the-record", &format!("_form_id={form}"));
        self.visits.visit(app, &person, &request).await.unwrap();
    }

    pub async fn record(&self, name: &str, key: &str) -> Result<Option<Value>, StoreError> {
        let (person, record) = (person(name), extra(FAMILY, key));
        self.visits.record(&self.world, &person, &record).await
    }
}

fn the_wish() -> VersionRecord {
    VersionRecord {
        family: family(FAMILY),
        ..built("steps")
    }
}

/// As whoever makes a test world does it: the people use the version there.
async fn prepare(live: &FakeLive, worlds: [&TestWorldId; 2]) {
    for id in worlds {
        let world = World::Test(id.clone());
        live.add_world(world.clone(), School::invented(), release("release-1"));
        for name in [ANA, BEN] {
            moves_to_steps(live, &world, name).await;
        }
    }
    moves_to_steps(live, &World::Live, ANA).await;
}

/// The real time. A pass has this one.
pub fn now() -> Time {
    Time::from_seconds(school_time().seconds() - 24 * 3600).unwrap()
}

pub async fn moves_to_steps(live: &FakeLive, world: &World, name: &str) {
    let change = AccessChange::MoveTo(wish("steps"));
    let changed = live
        .change_access(world, &person(name), &change, now())
        .await;
    changed.unwrap();
}

async fn machine(
    platform: &FakePlatform,
    ledger: &FakeLedger,
    image: &ImageRef,
    world: World,
    purpose: Purpose,
) -> MachineId {
    let made_by = operation("made-by-hand");
    let tag = Tag {
        operation: made_by.clone(),
        step: 0,
    };
    let size = Size {
        processors: 1,
        memory_bytes: 256 << 20,
    };
    let network = Networks::create(platform, &tag).await.unwrap();
    let id = Machines::create(platform, image, size, &network, &tag).await;
    let id = id.unwrap();
    platform.arrived(&id).await.unwrap();
    let row = MachineRecord {
        id: id.clone(),
        world,
        purpose,
        state: MachineState::Running,
        operation: made_by,
        disk: platform.disk(&id).unwrap(),
        network,
        last_used: now(),
        sleeps: 0,
    };
    ledger.save_machine(&row).await.unwrap();
    id
}

pub fn get(path: &str) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: vec![],
        body: vec![],
    }
}

pub fn post(path: &str, body: &str) -> PageRequest {
    let kind = "application/x-www-form-urlencoded".to_owned();
    PageRequest {
        method: Method::Post,
        path: path.to_owned(),
        headers: vec![("content-type".to_owned(), kind)],
        body: body.as_bytes().to_vec(),
    }
}
