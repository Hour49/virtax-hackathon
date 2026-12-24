//! Stands between the router and the fakes. It can hold a call back until the test lets it go, and it
//! writes down everything that is never right, whatever the test is about.

use control::router::{Ended, OpenPage, OurPage, OurPages, PassError, Passes, Saves, TO_THE_APP};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::Semaphore;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::release::{AppSource, Migration};
use yours_core::ids::{JobId, MachineId, PersonId, PointId, ReleaseId, RequestId, SaveStep};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{DialError, Dialer, Limits, Method, Page, PageRequest};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, ReleaseState, Saved,
    Session, StoreError, Switch, SwitchError,
};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::time::Time;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::live::FakeLive;
use yours_testkit::orders::Turns;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::system::FakeClock;

/// A request that reached a machine.
#[derive(Clone)]
pub struct Sent {
    pub serves: Serves,
    /// What the pass says, and what the router said about it.
    pub page: OpenPage,
    pub request: PageRequest,
    pub limits: Limits,
}

impl Sent {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.request.headers.iter();
        let found = headers.find(|(known, _)| known.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }
}

/// How the app answers at a path.
#[derive(Clone)]
pub enum Plan {
    Page(Page),
    Fails(DialError),
    Never,
    /// It answers when `Watch::stays` has a place.
    Stays,
    /// It saves in the middle of its work.
    Saves,
}

/// How the store answers when somebody asks for a session.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Sessions {
    #[default]
    Right,
    /// It never answers.
    Silent,
    /// It doesn't look at the time.
    AlsoOver,
}

#[derive(Default)]
struct State {
    plans: BTreeMap<String, Plan>,
    /// How long a machine takes to get ready.
    slow: Duration,
    leases: Vec<Serves>,
    runs: BTreeMap<MachineId, Serves>,
    sent: Vec<Sent>,
    /// By the value of `x-app-pass`.
    open: BTreeMap<String, OpenPage>,
    opened: Vec<RequestId>,
    said: Vec<OurPage>,
    /// How many requests were in machines when each pass was closed.
    closed_with: Vec<usize>,
    sessions: Sessions,
    /// How often somebody asked who uses what.
    asked_for_everyone: usize,
    everyone_is_silent: bool,
    /// The database gives no answer to saves.
    saves_are_uncertain: bool,
    /// Access gives up a read of every page.
    data_takes_too_long: bool,
    in_machines: usize,
    must_be_empty: bool,
    wrong: Vec<String>,
}

pub struct Watch {
    pub live: Arc<FakeLive>,
    pub platform: Arc<FakePlatform>,
    pub fleet: Arc<FakeFleet>,
    pub clock: Arc<FakeClock>,
    pub turns: Arc<Turns>,
    pub stays: Semaphore,
    state: Mutex<State>,
}

/// Somebody is in a machine, until the answer is there or the request is cancelled.
struct InMachine<'a>(&'a Watch);

impl Drop for InMachine<'_> {
    fn drop(&mut self) {
        self.0.state().in_machines -= 1;
    }
}

impl Watch {
    pub fn new(
        live: Arc<FakeLive>,
        platform: Arc<FakePlatform>,
        fleet: Arc<FakeFleet>,
        clock: Arc<FakeClock>,
        turns: Arc<Turns>,
    ) -> Self {
        Self {
            live,
            platform,
            fleet,
            clock,
            turns,
            stays: Semaphore::new(0),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn plan(&self, path: &str, plan: Plan) {
        self.state().plans.insert(path.to_owned(), plan);
    }

    pub fn machines_take(&self, time: Duration) {
        self.state().slow = time;
    }

    /// Whether Access knows what became of the saves, from now on.
    pub fn saves_are(&self, saves: Saves) {
        self.state().saves_are_uncertain = saves == Saves::Uncertain;
    }

    /// Whether Access gives up a read of each page, from now on. The app hears only "refused".
    pub fn data_takes_too_long(&self, does: bool) {
        self.state().data_takes_too_long = does;
    }

    /// Every machine that was asked for, in order.
    pub fn leases(&self) -> Vec<Serves> {
        self.state().leases.clone()
    }

    pub fn sent(&self) -> Vec<Sent> {
        self.state().sent.clone()
    }

    #[allow(dead_code)] // The router's own tests don't need it, and neither the next one.
    pub fn asked_for_everyone(&self) -> usize {
        self.state().asked_for_everyone
    }

    /// The store never says who uses what.
    #[allow(dead_code)]
    pub fn everyone_is_silent(&self, is_silent: bool) {
        self.state().everyone_is_silent = is_silent;
    }

    async fn read_everyone(
        &self,
        world: &World,
    ) -> Result<Vec<(PersonId, PersonAccess)>, StoreError> {
        let is_silent = {
            let mut state = self.state();
            state.asked_for_everyone += 1;
            state.everyone_is_silent
        };
        if is_silent {
            std::future::pending::<()>().await;
        }
        self.live.everyone(world).await
    }

    pub fn sessions_are(&self, sessions: Sessions) {
        self.state().sessions = sessions;
    }

    pub fn closed_with(&self) -> Vec<usize> {
        self.state().closed_with.clone()
    }

    async fn find_session(
        &self,
        key: &Secret<String>,
        now: Time,
    ) -> Result<Option<Session>, StoreError> {
        let sessions = self.state().sessions;
        match sessions {
            Sessions::Right => self.live.session(key, now).await,
            Sessions::Silent => std::future::pending().await,
            Sessions::AlsoOver => {
                let long_ago = yours_testkit::build::school_time();
                self.live.session(key, long_ago).await
            }
        }
    }

    pub fn in_machines(&self) -> usize {
        self.state().in_machines
    }

    pub fn said(&self, number: usize) -> OurPage {
        self.state().said[number].clone()
    }

    pub fn last_said(&self) -> OurPage {
        self.state().said.last().unwrap().clone()
    }

    pub fn wrong(&self, what: impl Into<String>) {
        self.state().wrong.push(what.into());
    }

    /// Between the end of `close_gate` and `open_gate`, nobody may be in a machine.
    pub fn machines_must_be_empty(&self, must_be: bool) {
        let mut state = self.state();
        state.must_be_empty = must_be;
        if must_be && state.in_machines > 0 {
            let count = state.in_machines;
            let what = format!("the gate said closed with {count} requests in machines");
            state.wrong.push(what);
        }
    }

    /// Nothing happened that is never right, and nothing was left open.
    pub fn assert_clean(&self) {
        let state = self.state();
        assert!(state.wrong.is_empty(), "{:#?}", state.wrong);
        assert!(state.open.is_empty(), "passes are open: {:?}", state.open);
        for machine in state.runs.keys() {
            let open = self.fleet.open_leases(machine);
            assert_eq!(open, 0, "leases are open on {machine}");
        }
    }

    fn arrives(&self, machine: &MachineId, request: &PageRequest, limits: Limits) -> InMachine<'_> {
        let mut state = self.state();
        state.in_machines += 1;
        if state.must_be_empty {
            let what = format!("{} was sent while the gate was closed", request.path);
            state.wrong.push(what);
        }
        let token = |name: &str| {
            let mut headers = request.headers.iter();
            let found = headers.find(|(known, _)| known.eq_ignore_ascii_case(name));
            found.map(|(_, value)| value.clone())
        };
        let page = token("x-app-pass").and_then(|pass| state.open.get(&pass).cloned());
        let serves = state.runs.get(machine).cloned();
        if let (Some(page), Some(serves)) = (page, serves) {
            let form = token("x-app-form-id");
            let mut wrong = self.wrong_pass(machine, &serves, &page);
            wrong.extend(wrong_request(request, &page, form.as_deref()));
            state.wrong.extend(wrong);
            state.sent.push(Sent {
                serves,
                page,
                request: request.clone(),
                limits,
            });
        } else {
            let what = format!("{} came without an open pass or lease", request.path);
            state.wrong.push(what);
        }
        InMachine(self)
    }

    fn wrong_pass(&self, machine: &MachineId, serves: &Serves, page: &OpenPage) -> Vec<String> {
        let pass = &page.pass;
        let mut wrong = Vec::new();
        if pass.machine != *machine || pass.app_version != serves.app_version() {
            wrong.push(format!("{pass:?} was sent to {machine}, for {serves:?}"));
        }
        if let Serves::Private { person, epoch, .. } = serves
            && (pass.person != *person || pass.epoch != *epoch)
        {
            wrong.push(format!("{pass:?} was sent to the fork {serves:?}"));
        }
        if self.fleet.open_leases(machine) == 0 {
            wrong.push(format!("{machine} was used without a lease"));
        }
        if !pass.is_valid_at(self.clock.now()) {
            wrong.push(format!("{pass:?} was too old when it was sent"));
        }
        // A planned failure is for the router, so we don't ask then.
        if self.live.faults.left() == 0 {
            let live = run(ReleaseState::live(&*self.live, &World::Live)).unwrap();
            if pass.release != live.release {
                wrong.push(format!("{pass:?}, and {} is live", live.release));
            }
        }
        wrong
    }

    async fn dial(
        &self,
        machine: &MachineId,
        request: &PageRequest,
        limits: Limits,
    ) -> Result<Page, DialError> {
        self.turns.turn(format!("send {}", request.path)).await;
        let _in_machine = self.arrives(machine, request, limits);
        let answer = self.platform.send(machine, request, limits);
        let answer = tokio::time::timeout(limits.time, answer).await;
        let answer = answer.unwrap_or_else(|_| {
            let why = "it took too long".to_owned();
            Err(DialError::NoAnswer { why })
        });
        self.turns.turn(format!("answer {}", request.path)).await;
        answer
    }

    async fn lend(&self, world: &World, serves: &Serves) -> Result<Lease, FleetError> {
        self.turns.turn("lease").await;
        if *world != World::Live {
            self.wrong(format!("a lease in {world:?}"));
        }
        let slow = {
            let mut state = self.state();
            state.leases.push(serves.clone());
            state.slow
        };
        tokio::time::sleep(slow).await;
        let lease = self.fleet.lease(world, serves).await?;
        let mut state = self.state();
        state.runs.insert(lease.machine().clone(), serves.clone());
        Ok(lease)
    }

    async fn read_access(&self, person: &PersonId) -> Result<Option<PersonAccess>, StoreError> {
        self.turns.turn("read the version").await;
        self.live.access(&World::Live, person).await
    }

    async fn read_live(&self) -> Result<LiveRelease, StoreError> {
        self.turns.turn("read the release").await;
        ReleaseState::live(&*self.live, &World::Live).await
    }
}

/// True of every request to an app, whatever the browser sent.
fn wrong_request(request: &PageRequest, page: &OpenPage, form: Option<&str>) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut names: Vec<String> = request
        .headers
        .iter()
        .map(|(name, _)| name.to_lowercase())
        .collect();
    names.sort();
    let all = names.len();
    names.dedup();
    let allowed = |name: &String| {
        TO_THE_APP.contains(&name.as_str()) || name == "x-app-pass" || name == "x-app-form-id"
    };
    if names.len() != all || !names.iter().all(allowed) {
        wrong.push(format!("the app got the headers {names:?}"));
    }
    if !form.is_some_and(is_form_id) {
        wrong.push(format!("the app got the form ID {form:?}"));
    }
    let is_save = request.method == Method::Post;
    let known = page.form.as_ref().map(|form| form.as_str());
    if page.may_write != is_save || is_save && known != form {
        wrong.push(format!("{request:?} with {page:?}"));
    }
    if !is_save && !request.body.is_empty() {
        wrong.push("a page view with a body".to_owned());
    }
    wrong
}

fn is_form_id(text: &str) -> bool {
    text.len() == 32 && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

impl Passes for Watch {
    fn open(&self, page: &OpenPage) -> Result<Secret<String>, PassError> {
        let mut state = self.state();
        if state.opened.contains(&page.pass.request) {
            let what = format!("{} was used twice", page.pass.request);
            state.wrong.push(what);
        }
        state.opened.push(page.pass.request.clone());
        let token = format!("pass-{}", state.opened.len());
        state.open.insert(token.clone(), page.clone());
        Ok(Secret::new(token))
    }

    fn close(&self, request: &RequestId) -> Ended {
        let mut state = self.state();
        let in_machines = state.in_machines;
        state.closed_with.push(in_machines);
        let mut wrote = false;
        state.open.retain(|_, page| {
            let is_it = page.pass.request == *request;
            wrote |= is_it && page.may_write;
            !is_it
        });
        let saves = if wrote && state.saves_are_uncertain {
            Saves::Uncertain
        } else {
            Saves::Known
        };
        Ended {
            saves,
            data_took_too_long: state.data_takes_too_long,
        }
    }
}

impl OurPages for Watch {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        let mut state = self.state();
        state.said.push(page.clone());
        format!("{}{}", super::stage::OURS, state.said.len() - 1).into_bytes()
    }
}

/// The app in every machine. A page shows the file `pages/who.php`, so a test sees whose it is.
pub struct Site {
    pub watch: std::sync::Weak<Watch>,
}

impl Site {
    async fn page(&self, visit: Visit<'_>) -> Result<Page, DialError> {
        let who = {
            let inside = visit.inside.lock().unwrap();
            let mut files = inside.files.iter();
            let who = files.find(|(path, _)| path.as_str() == "pages/who.php");
            who.map(|(_, text)| text.clone()).unwrap_or_default()
        };
        // Without a watch, the stage is being built.
        let watch = self.watch.upgrade();
        let plan = watch.as_ref().and_then(|watch| {
            let state = watch.state();
            state.plans.get(&visit.request.path).cloned()
        });
        match (plan, watch) {
            (Some(Plan::Page(page)), _) => return Ok(page),
            (Some(Plan::Fails(error)), _) => return Err(error),
            (Some(Plan::Never), _) => std::future::pending().await,
            (Some(Plan::Stays), Some(watch)) => watch.stays.acquire().await.unwrap().forget(),
            (Some(Plan::Saves), Some(watch)) => {
                watch.turns.turn("save").await;
                let gate = watch.live.gate(&World::Live).await;
                if gate != Ok(Gate::Open) {
                    watch.wrong("a running page could not save");
                }
            }
            (Some(Plan::Saves | Plan::Stays) | None, _) => {}
        }
        Ok(html(200, who))
    }
}

pub fn html(status: u16, body: impl Into<Vec<u8>>) -> Page {
    Page {
        status,
        headers: vec![("content-type".to_owned(), "text/html".to_owned())],
        body: body.into(),
    }
}

impl GuestApp for Site {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(self.page(visit))
    }

    fn command(
        &self,
        inside: &mut Inside,
        command: &[String],
    ) -> yours_core::ports::guest::CommandResult {
        PlainApp.command(inside, command)
    }
}

impl Dialer for Watch {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(self.dial(machine, request, limits))
    }
}

/// The methods of a port that the router has no special test for go straight to the fake.
macro_rules! passes_on {
    ($port:ident to $fake:ident { $(
        $name:ident($($arg:ident: $kind:ty),*) -> $ok:ty, $error:ty;
    )* } $($own:tt)*) => {
        impl $port for Watch {
            $(fn $name<'a>(&'a self, $($arg: $kind),*) -> Answer<'a, $ok, $error> {
                $port::$name(&*self.$fake, $($arg),*)
            })*
            $($own)*
        }
    };
}

passes_on! { Fleet to fleet {
    build_base(release: &'a ReleaseId, app: &'a AppSource, school: &'a PointId) -> PointId, FleetError;
    workspace(from: &'a PointId) -> Lease, FleetError;
    publish(build: &'a NewBuild) -> PointId, FleetError;
    copy_world(copy: &'a WorldCopy) -> TestWorld, FleetError;
    free_room() -> FreeRoom, FleetError;
    retire(what: &'a Retire) -> (), FleetError;
    }
    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.lend(world, serves))
    }
}

passes_on! { LiveStore to live {
    read(from: &'a Arrived, read: &'a Read, now: Time) -> serde_json::Value, DataError;
    read_v2(from: &'a Arrived, read: &'a Read, now: Time) -> serde_json::Value, DataError;
    save_v2(from: &'a Arrived, step: SaveStep, write: &'a yours_core::formats::class_app_v2::Write, now: Time) -> Saved, DataError;
    save(from: &'a Arrived, step: SaveStep, write: &'a Write, now: Time) -> Saved, DataError;
    records(world: &'a World, person: &'a PersonId, family: &'a yours_core::ids::FamilyId)
        -> Vec<yours_core::ids::ExtraKey>, StoreError;
    record(world: &'a World, person: &'a PersonId, record: &'a ExtraRef)
        -> Option<serde_json::Value>, StoreError;
    role(world: &'a World, person: &'a PersonId) -> Option<Role>, StoreError;
    change_access(world: &'a World, person: &'a PersonId, change: &'a AccessChange, now: Time)
        -> PersonAccess, ChangeError;
    add_session(session: &'a Session) -> (), StoreError;
    end_session(key: &'a Secret<String>) -> (), StoreError;
    add_job(job: &'a Job) -> (), StoreError;
    waiting_jobs() -> Vec<Job>, StoreError;
    finish_job(job: &'a JobId) -> (), StoreError;
    }
    fn access<'a>(
        &'a self,
        _: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError> {
        Box::pin(self.read_access(person))
    }
    fn everyone<'a>(
        &'a self,
        world: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError> {
        Box::pin(self.read_everyone(world))
    }
    fn session<'a>(
        &'a self,
        key: &'a Secret<String>,
        now: Time,
    ) -> Answer<'a, Option<Session>, StoreError> {
        Box::pin(self.find_session(key, now))
    }
}

passes_on! { ReleaseState to live {
    gate(world: &'a World) -> Gate, StoreError;
    close_gate(world: &'a World) -> (), StoreError;
    open_gate(world: &'a World) -> (), StoreError;
    migrate(world: &'a World, migrations: &'a [Migration]) -> (), StoreError;
    switch(world: &'a World, switch: &'a Switch) -> (), SwitchError;
    }
    fn live<'a>(&'a self, _: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        Box::pin(self.read_live())
    }
}
