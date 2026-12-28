//! The whole program with a school that uses it, and the run of an update beside it.

use crate::app::{App, BROKEN, wish_file};
use crate::held::Held;
use crate::outside::{FakeSchools, NoLimit, Seam};
use crate::shell::{DOORMAN, Street, door, status};
use control::frame::SESSION_COOKIE;
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::Public;
use control::wiring::{Mounted, Ports, mount};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use yours_checks::run::Runner as CheckRunner;
use yours_core::Answer;
use yours_core::formats::Route;
use yours_core::formats::change::Block;
use yours_core::formats::check::Check;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{Hash, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::kept_pages::{Differs, KeptPage, PagePair};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{
    AccessChange, Gate, LiveRelease, LiveStore, ReleaseState, Session, StoreError, Switch,
    SwitchError,
};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::updates::{BuildAgain, Compared, NewRelease};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::text::Few;
use yours_core::version::{NotSeen, OldVersionSafety, Verdict};
use yours_testkit::build::{built, extra, file, person, release, school_time, version, wish};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::Inside;
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::{
    FakeBuildAgain, FakeFourWay, FakeOldWithNew, FakeOpenYeses, FakeRecords, FakeReleases, Makes,
};
use yours_updates::copy::{self, Copier};
use yours_updates::pause::OnePause;
use yours_updates::rebuild::{self, Rebuilder};
use yours_updates::run::{Parts, Updates};
use yours_updates::switch::{self, Switcher};

const HOST: &str = "localhost:8080";
pub const ANA: &str = "pupil-1";
pub const BEN: &str = "pupil-2";
pub const ZOE: &str = "pupil-3";
/// Has no wish.
pub const VISITOR: &str = "pupil-4";
/// Has no wish either, and is the owner.
pub const OWNER: &str = "teacher-1";
/// The checks are about this one, who has no wish either.
const TESTER: &str = "pupil-6";

pub struct Town {
    pub updates: Arc<Updates>,
    pub live: Arc<FakeLive>,
    /// The same school, as the apps ask for it.
    pub data: Arc<Held<FakeLive>>,
    pub ledger: Arc<FakeLedger>,
    pub clock: Arc<FakeClock>,
    pub fleet: Arc<FakeFleet>,
    /// For so many requests of the apps, the doorman gives up before `control` has them.
    pub gives_up: Arc<AtomicU8>,
    /// Which apps `uses_the_app` has met.
    pub seen: Mutex<BTreeSet<&'static str>>,
    public: Street,
    _shell: Shell,
}

/// The live database takes a moment for each call, so that people come in between.
struct Slowly(Arc<FakeLive>);

async fn a_moment() {
    sleep(Duration::from_millis(2)).await;
}

macro_rules! slowly {
    ($($name:ident($($arg:ident: $type:ty),*) -> $ok:ty, $error:ty;)*) => {
        impl ReleaseState for Slowly {
            $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, $error> {
                Box::pin(async move {
                    a_moment().await;
                    let answer = ReleaseState::$name(&*self.0, $($arg),*).await;
                    a_moment().await;
                    answer
                })
            })*
        }
    };
}
slowly! {
    live(world: &'a World) -> LiveRelease, StoreError;
    gate(world: &'a World) -> Gate, StoreError;
    close_gate(world: &'a World) -> (), StoreError;
    open_gate(world: &'a World) -> (), StoreError;
    migrate(world: &'a World, all: &'a [Migration]) -> (), StoreError;
    switch(world: &'a World, switch: &'a Switch) -> (), SwitchError;
}

/// virtax takes a moment to say which test worlds are left. Each piece of the run begins with that question, also the
/// look after an answer of the owner.
struct SlowFleet(Arc<FakeFleet>);

impl Fleet for SlowFleet {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.0.build_base(release, app, school)
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        self.0.workspace(from)
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        self.0.publish(build)
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.0.lease(world, serves)
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        self.0.copy_world(copy)
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.0.free_room()
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(async move {
            a_moment().await;
            self.0.retire(what).await
        })
    }
}

fn image(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

fn migrations() -> Vec<Migration> {
    let sha256 = Hash::of(b"an invented change");
    let change = json!({ "id": "invented", "path": "migrations/001.sql", "sha256": sha256 });
    vec![serde_json::from_value(change).unwrap()]
}

/// The first step that no world could do.
pub const NOT_REACHED: &str = "journey check, step 2, on /assignments";

/// Opens the first page and looks for this text.
fn check_for(text: &str) -> Check {
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": TESTER, "steps": [
            { "open": "/" },
            { "expect_status": 200 },
            { "expect_text": { "target": { "page": true }, "contains": text } },
        ] }],
    });
    serde_json::from_value(check).unwrap()
}

/// As in the profiles.
const LIMITS: Limits = Limits {
    request_time: Duration::from_secs(10),
    stop_time: Duration::from_secs(20),
    restarts: Restarts {
        most: 5,
        within: Duration::from_secs(60),
    },
};

/// Who builds the wishes again.
#[derive(PartialEq, Eq)]
enum Help {
    /// A fake, with a plan for each try.
    Planned,
    /// The real one, in a program without an AI.
    NoAi,
}

/// Who calls the run of the update.
#[derive(PartialEq, Eq)]
enum Goes {
    /// The test.
    ByHand,
    /// The program, as in both profiles. The owner has their pages then.
    ByItself,
}

/// Everything outside of the program.
struct Outside {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    database: Arc<FakeDatabase>,
    fleet: Arc<FakeFleet>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    /// The run keeps them, and the owner's page shows them.
    kept: Arc<FakeKeptPages>,
    gives_up: Arc<AtomicU8>,
}

impl Outside {
    async fn new() -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let platform = Arc::new(FakePlatform::default());
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone())
            .with_live(live.clone())
            .with_database(database.clone());
        Self {
            fleet: Arc::new(fleet),
            ids: Arc::default(),
            kept: Arc::default(),
            gives_up: Arc::default(),
            platform,
            ledger,
            live,
            database,
            clock,
        }
    }

    /// The old release is live, and the new one can be fetched.
    async fn add_releases(
        &self,
        data: &Street,
        new_app: &'static str,
        help: &Help,
    ) -> FakeReleases {
        let releases = FakeReleases::default();
        for (id, letter, says) in [("release-1", "a", "old app"), ("release-2", "b", new_app)] {
            let app = App {
                is_new: id == "release-2",
                says,
                data: data.clone(),
                gives_up: self.gives_up.clone(),
                platform: Arc::downgrade(&self.platform),
                ledger: self.ledger.clone(),
                live: self.live.clone(),
            };
            let mut inside = Inside::default();
            if (id, help) == ("release-2", &Help::NoAi) {
                // Zoe's wish made a file with this name.
                let taken = file(
                    "pages/dark.php",
                    "<?php // The dark ages, for history class\n",
                );
                inside.files.insert(taken.path, taken.content);
            }
            self.fleet
                .add_app(&image(letter), Arc::new(app), inside)
                .unwrap();
            releases.add(NewRelease {
                id: release(id),
                previous: (id == "release-2").then(|| release("release-1")),
                app: image(letter),
                migrations: migrations(),
                owner_checks: vec![check_for("new app")],
                contract: 1.try_into().unwrap(),
                keeps: vec![],
                renames: vec![],
                label_renames: vec![],
                endless_pages: [].into(),
            });
        }
        let first = release("release-1");
        let school = self.fleet.capture_school(&first).await.unwrap();
        let base = self.fleet.build_base(&first, &image("a"), &school).await;
        base.unwrap();
        releases
    }

    async fn add_wishes(&self) {
        for (id, who) in [("steps", ANA), ("notes", BEN), ("dark", ZOE)] {
            self.add_wish(id, who).await;
        }
    }

    async fn add_wish(&self, id: &str, who: &str) {
        let base = self.ledger.base(&release("release-1")).await.unwrap();
        let text = wish_file(id, &format!("the wish {id} works"));
        let page = file(&format!("pages/{id}.php"), &text);
        let new = NewBuild {
            version: version(id),
            parent: base.unwrap().point,
            files: vec![page.clone()],
        };
        let mut record = built(id);
        record.author = person(who);
        let build = record.build.as_mut().unwrap();
        build.clean_point = self.fleet.publish(&new).await.unwrap();
        build.check = check_for(&format!("the wish {id} works")).into();
        build.files = [(page.path.clone(), Hash::of(&page.content))].into();
        let block = Block::New {
            file: page.path,
            content: text,
        };
        build.change = Few::new(vec![block]).unwrap();
        self.ledger.save_version(&record).await.unwrap();
        let (person, uses) = (person(who), AccessChange::MoveTo(wish(id)));
        let live = &self.live;
        let moved = live.change_access(&World::Live, &person, &uses, school_time());
        moved.await.unwrap();
    }

    async fn sign_in(&self) {
        for name in [ANA, BEN, ZOE, VISITOR, OWNER] {
            let session = Session {
                key: Secret::new(format!("session-of-{name}")),
                person: person(name),
                until: school_time().plus(3600),
            };
            self.live.add_session(&session).await.unwrap();
        }
    }

    /// Of the program. `live` holds back what the owner reads.
    fn ports(&self, live: Arc<Held<FakeLive>>) -> Ports {
        Ports {
            live,
            release: self.live.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            connections: Arc::new(self.connections()),
            workspace: self.platform.clone(),
            dialer: self.platform.clone(),
            kept: self.kept.clone(),
            releases: Arc::new(FakeReleases::default()),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            runner: Arc::new(Runner::new(self.ledger.clone(), Arc::new(NoHook))),
            ai: None,
        }
    }

    fn connections(&self) -> FakeConnections {
        let connections = FakeConnections::new(self.platform.clone(), self.live.clone());
        let machine = yours_testkit::run(self.database.machine()).unwrap();
        connections.starts_with(World::Live, machine);
        connections
    }

    fn updates(
        &self,
        mounted: &Mounted,
        releases: FakeReleases,
        help: &Help,
        pages: FakeFourWay,
    ) -> Updates {
        let log: Arc<dyn OperationLog> = self.ledger.clone();
        let runner = Arc::new(Runner::new(log, Arc::new(NoHook)));
        let slowly = Arc::new(Slowly(self.live.clone()));
        let one_pause = OnePause::default();
        let copier = Copier::new(copy::Parts {
            runner: runner.clone(),
            ledger: self.ledger.clone(),
            release: slowly.clone(),
            pages: mounted.gate.clone(),
            points: self.database.clone(),
            database: self.database.clone(),
            fleet: self.fleet.clone(),
            connections: Arc::new(self.connections()),
            schools: Arc::new(Seam {
                inner: Arc::new(FakeSchools(self.platform.clone(), self.database.clone())),
                places: Arc::new(Places::default()),
            }),
            limit: Arc::new(NoLimit),
            one_pause: one_pause.clone(),
        });
        let switcher = Switcher::new(switch::Parts {
            runner,
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: slowly.clone(),
            pages: mounted.gate.clone(),
            points: self.database.clone(),
            database: self.database.clone(),
            fleet: self.fleet.clone(),
            yeses: Arc::new(FakeOpenYeses::new(self.live.clone(), self.ledger.clone())),
            limit: Arc::new(NoLimit),
            one_pause,
        });
        let checks = CheckRunner::new(mounted.observations.clone()).unwrap();
        Updates::new(Parts {
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: slowly,
            fleet: Arc::new(SlowFleet(self.fleet.clone())),
            releases: Arc::new(releases),
            build: self.builds_again(mounted, help),
            checks: Arc::new(checks),
            four_way: Arc::new(pages),
            records: Arc::new(FakeRecords::new(|_| Ok(Verdict::Passed))),
            old_with_new: Arc::new(old_versions()),
            observations: mounted.observations.clone(),
            kept: self.kept.clone(),
            copier: Arc::new(copier),
            switcher: Arc::new(switcher),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            known_pages: BTreeSet::new(),
        })
    }

    fn builds_again(&self, mounted: &Mounted, help: &Help) -> Arc<dyn BuildAgain> {
        match help {
            Help::Planned => Arc::new(self.builds()),
            Help::NoAi => Arc::new(Rebuilder::new(rebuild::Ports {
                fleet: self.fleet.clone(),
                workspace: self.platform.clone(),
                rebuild: mounted.rebuild.clone(),
            })),
        }
    }

    /// Ana's wish still fits. Ben's has to be written again, and Zoe's is wrong each time.
    fn builds(&self) -> FakeBuildAgain {
        let builds = FakeBuildAgain::new(self.fleet.clone());
        let fails = |id| Makes::Rebuilt(wish_file(id, "it forgot the wish"));
        let works = Makes::Rebuilt(wish_file("notes", "the wish notes works again"));
        builds.plan(&version("notes"), 1, fails("notes"));
        builds.plan(&version("notes"), 2, works);
        // Only if the owner doesn't want the first one.
        let other = Makes::Rebuilt(wish_file("steps", "the wish steps works, and looks better"));
        builds.plan(&version("steps"), 2, other);
        for number in 1..=3 {
            builds.plan(&version("dark"), number, fails("dark"));
        }
        builds
    }
}

/// The old app can't read the new data.
fn old_versions() -> FakeOldWithNew {
    let tests = FakeOldWithNew::default();
    for id in ["steps", "notes", "dark"] {
        tests.says(&version(id), Some(OldVersionSafety::Unsafe));
    }
    tests
}

/// All that looks different, so nothing is unseen.
fn one_pair() -> Differs {
    let page = |says: &str| KeptPage {
        address: Route::new("/steps").unwrap(),
        html: format!("<title>app</title><p>{says}</p>"),
        styles: [].into(),
    };
    let pair = PagePair {
        place: "journey check, step 1, on /steps".to_owned(),
        old: page("Late: two"),
        new: page("Two are late"),
        in_pieces: false,
    };
    Differs {
        pairs: vec![pair],
        left_out: vec![],
        in_pieces: false,
    }
}

pub fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let (_, rest) = text.split_once(before).unwrap_or_else(|| panic!("{text}"));
    rest.split_once(after).unwrap_or_else(|| panic!("{text}")).0
}

/// A frame that is open in a browser.
pub struct Frame {
    address: String,
    cookie: String,
}

impl Town {
    pub async fn new() -> Self {
        Self::with("new app", Help::Planned, Goes::ByHand).await
    }

    pub async fn with_a_new_app_that(says: &'static str) -> Self {
        Self::with(says, Help::Planned, Goes::ByHand).await
    }

    pub async fn without_an_ai() -> Self {
        Self::with("new app", Help::NoAi, Goes::ByHand).await
    }

    pub async fn with_the_owners_pages() -> Self {
        Self::with("new app", Help::Planned, Goes::ByItself).await
    }

    /// The owner is asked about Ana's wish and about Ben's.
    pub async fn where_new_pages_look_different() -> Self {
        let pages = FakeFourWay::new(|_| Compared {
            verdict: Verdict::LooksDifferent,
            failure: None,
            differs: Some(one_pair()),
            not_seen: NotSeen::default(),
        });
        Self::with_pages("new app", Help::Planned, Goes::ByItself, pages).await
    }

    /// The checks of both wishes need a task that only the invented school has. So everything passes, and nobody has seen
    /// the wishes with live data.
    pub async fn where_the_live_school_lacks_a_task() -> Self {
        let pages = FakeFourWay::new(|_| Compared {
            verdict: Verdict::Passed,
            failure: None,
            differs: None,
            not_seen: NotSeen {
                check_step: Some(NOT_REACHED.to_owned()),
                ..NotSeen::default()
            },
        });
        Self::with_pages("new app", Help::Planned, Goes::ByItself, pages).await
    }

    /// The same, but the owner is asked about the first new page of Ana's wish. After a "no", another try passes, and
    /// nobody has seen that one with live data either.
    pub async fn where_a_wish_joins_the_list_later() -> Self {
        let was_asked = AtomicBool::new(false);
        let pages = FakeFourWay::new(move |worlds| {
            let is_anas = *worlds.old_check == check_for("the wish steps works");
            let asks = is_anas && !was_asked.swap(true, Ordering::SeqCst);
            Compared {
                verdict: if asks {
                    Verdict::LooksDifferent
                } else {
                    Verdict::Passed
                },
                failure: None,
                differs: None,
                not_seen: NotSeen {
                    check_step: (!asks).then(|| NOT_REACHED.to_owned()),
                    ..NotSeen::default()
                },
            }
        });
        Self::with_pages("new app", Help::Planned, Goes::ByItself, pages).await
    }

    async fn with(says: &'static str, help: Help, goes: Goes) -> Self {
        Self::with_pages(says, help, goes, FakeFourWay::all_same()).await
    }

    async fn with_pages(says: &'static str, help: Help, goes: Goes, pages: FakeFourWay) -> Self {
        let (public, public_door) = door();
        let (data, data_door) = door();
        let outside = Outside::new().await;
        let releases = outside.add_releases(&data, says, &help).await;
        outside.add_wishes().await;
        outside.sign_in().await;
        let held = Held::new(&outside.live, false);
        let settings = router::Settings::new("http", HOST);
        let mounted = mount(
            outside.ports(held.clone()),
            settings,
            vec![person(OWNER)],
            [3; 32],
        )
        .await;
        let mut mounted = mounted.unwrap();
        let updates = Arc::new(outside.updates(&mounted, releases, &help, pages));
        updates.recover().await.unwrap();
        if goes == Goes::ByItself {
            mounted.connect_updates(updates.clone(), outside.platform.clone());
        }
        let Mounted {
            access,
            sites,
            work,
            ..
        } = mounted;
        let shell = Shell::start(
            Entrance {
                door: public_door,
                site: Arc::new(Public::new("localhost", sites)),
            },
            Entrance {
                door: data_door,
                site: Arc::new(DataEndpoint::new(Secret::new(DOORMAN.into()), access, None)),
            },
            work,
            LIMITS,
        );
        Self {
            updates,
            live: outside.live,
            data: held,
            ledger: outside.ledger,
            clock: outside.clock,
            fleet: outside.fleet,
            gives_up: outside.gives_up,
            seen: Mutex::default(),
            public,
            _shell: shell,
        }
    }

    async fn get(&self, host: &str, path: &str, cookie: &str) -> String {
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
        );
        self.public.ask(ask.as_bytes()).await
    }

    /// A page on `manage`, with its head.
    pub async fn manage(&self, name: &str, path: &str) -> String {
        let session = format!("{SESSION_COOKIE}=session-of-{name}");
        self.get(&format!("manage.{HOST}"), path, &session).await
    }

    /// Sends a form from a page on `manage`.
    pub async fn sends(&self, name: &str, path: &str, body: &str) -> String {
        let length = body.len();
        let ask = format!(
            "POST {path} HTTP/1.1\r\nHost: manage.{HOST}\r\nConnection: close\r\n\
             Cookie: {SESSION_COOKIE}=session-of-{name}\r\nOrigin: http://manage.{HOST}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {length}\r\n\r\n{body}"
        );
        self.public.ask(ask.as_bytes()).await
    }

    /// Our page around the app.
    pub async fn frame_of(&self, name: &str) -> String {
        let session = format!("{SESSION_COOKIE}=session-of-{name}");
        let page = self.get(&format!("app.{HOST}"), "/", &session).await;
        assert_eq!(status(&page), "200", "{page}");
        page
    }

    /// `Err`: the page that came instead of a view.
    pub async fn opens(&self, name: &str) -> Result<Frame, String> {
        let page = self.frame_of(name).await;
        let source = between(&page, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        let entered = self.get(address, &format!("/{path}"), "").await;
        if status(&entered) != "303" {
            return Err(entered);
        }
        Ok(Frame {
            address: address.to_owned(),
            cookie: between(&entered, "set-cookie: ", ";").to_owned(),
        })
    }

    /// Whatever this person sees after they opened the app.
    pub async fn page(&self, name: &str) -> String {
        match self.opens(name).await {
            Ok(frame) => self.get(&frame.address, "/", &frame.cookie).await,
            Err(page) => page,
        }
    }

    /// A click in a page that is open since then.
    pub async fn clicks_in(&self, frame: &Frame) -> String {
        self.get(&frame.address, "/", &frame.cookie).await
    }

    /// The page of the app, when nothing goes on.
    pub async fn sees(&self, name: &str) -> String {
        let page = self.page(name).await;
        assert_eq!(status(&page), "200", "{page}");
        assert!(!page.contains(BROKEN), "{page}");
        page
    }

    /// Opens the app at any moment of an update. If the release changes between the two requests, the
    /// view is an old one, and our page asks to open it again. Then that works. The app itself never
    /// shows a broken page.
    pub async fn uses_the_app(&self, name: &str) {
        for _ in 0..3 {
            let page = self.page(name).await;
            assert!(!page.contains(BROKEN), "{name}: {page}");
            assert!(!status(&page).starts_with('5'), "{name}: {page}");
            for app in ["old app", "new app"] {
                if page.contains(app) {
                    self.seen.lock().unwrap().insert(app);
                    return;
                }
            }
        }
        panic!("{name} cannot open the app");
    }

    /// Fills in the form of the wish.
    pub async fn saves(&self, name: &str, text: &str) {
        let frame = self.opens(name).await.unwrap();
        let Frame { address, cookie } = &frame;
        let page = self.get(address, "/", cookie).await;
        let form = between(&page, "form=", " ");
        let body = format!("_form_id={form}&text={}", text.replace(' ', "+"));
        let length = body.len();
        let ask = format!(
            "POST / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nCookie: {cookie}\r\n\
             Origin: http://{address}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
             Content-Length: {length}\r\n\r\n{body}"
        );
        let answer = self.public.ask(ask.as_bytes()).await;
        assert!(answer.contains("it is saved"), "{answer}");
    }

    /// What the live database has, past every app.
    pub async fn record(&self, name: &str, family: &str) -> Option<serde_json::Value> {
        let (person, note) = (person(name), extra(family, "note"));
        let found = self.live.record(&World::Live, &person, &note).await;
        found.unwrap()
    }

    /// Past the update, so the old release is still live.
    pub async fn change_the_data(&self) {
        let changes = migrations();
        self.live.migrate(&World::Live, &changes).await.unwrap();
    }
}
