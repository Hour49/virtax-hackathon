//! The product as people use it: our whole server, with the fakes of the testkit in place of virtax, the ledger
//! and the database.

use crate::cast::{ANA, MIRA, SAYS, TOMA};
use crate::containers::{Container, Data, Line};
use crate::door::Door;
use crate::homes::Homes;
use crate::recorded::{Player, Recorded, note};
use crate::school::school;
use crate::versions::{Finished, RELEASE};
use control::frame::Place;
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Waiting};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::Public;
use control::shell::work::Background;
use control::wiring::system::SystemIds;
use control::wiring::{Ai, Ports, mount_with};
use http::HeaderValue;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use yours_core::formats::check::Check;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{PersonId, PointId, ReleaseId};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::NewRelease;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::Inside;
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::platform::FakePlatform;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;
use yours_wishes::build;

/// As in the profiles.
const LIMITS: Limits = Limits {
    request_time: Duration::from_secs(10),
    stop_time: Duration::from_secs(20),
    restarts: Restarts {
        most: 5,
        within: Duration::from_secs(60),
    },
};
const HOST: &str = "localhost";
/// Each part of the server may finish what it has begun, as long as this.
const END: Duration = Duration::from_secs(1);

/// What comes after `app.` in the address. Browsers leave out the usual port.
pub fn host(port: u16) -> String {
    match port {
        80 => HOST.to_owned(),
        port => format!("{HOST}:{port}"),
    }
}

/// The server while it runs. If it is dropped, all of it ends at once.
pub struct Product {
    public: Waiting,
    /// Of the first four.
    lines: Vec<Waiting>,
    /// For the lines of all others.
    pub data: Data,
    background: Background,
}

/// Everything outside of the server.
struct Outside {
    live: Arc<FakeLive>,
    ledger: Arc<FakeLedger>,
    fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    clock: Arc<FakeClock>,
    /// The test worlds of a wish get their databases through it.
    connections: Arc<FakeConnections>,
}

impl Outside {
    /// The time stands still at the school's "now", as in the offline profile.
    async fn new(release: &ReleaseId) -> Result<Self, String> {
        let school = school();
        let clock = Arc::new(FakeClock::new(school.now.0));
        let live = Arc::new(FakeLive::new(school, release.clone()));
        let ledger = Arc::new(FakeLedger::default());
        let platform = Arc::new(FakePlatform::default());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        // The live database has a machine too, so no test world can get that one.
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let machine = database.map_err(text)?.machine().await.map_err(text)?;
        let connections = FakeConnections::new(platform.clone(), live.clone());
        connections.starts_with(World::Live, machine);
        Ok(Self {
            fleet: Arc::new(fleet.with_live(live.clone())),
            connections: Arc::new(connections),
            live,
            ledger,
            platform,
            clock,
        })
    }

    /// The main app. Its files run in its container, and the builder reads them here.
    async fn main_app(&self, release: &ReleaseId, homes: Homes) -> Result<PointId, String> {
        let app = class_app()?;
        let inside = Inside {
            files: homes.image.clone(),
            ..Inside::default()
        };
        let added = self.fleet.add_app(&app, Arc::new(homes), inside);
        added.map_err(text)?;
        let school = self.fleet.capture_school(release).await.map_err(text)?;
        let base = self.fleet.build_base(release, &app, &school).await;
        base.map_err(text)
    }

    /// As if its person had said yes to it.
    async fn give(&self, version: Finished, main: &PointId) -> Result<(), String> {
        let Finished { mut record, files } = version;
        let build = NewBuild {
            version: record.id.clone(),
            parent: main.clone(),
            files,
        };
        let point = self.fleet.publish(&build).await.map_err(text)?;
        if let Some(build) = &mut record.build {
            build.clean_point = point;
        }
        // It is new: if there is a row already, this says so.
        let added = self.ledger.replace_version(None, &record).await;
        added.map_err(text)?;
        let uses = AccessChange::MoveTo(AppVersion::Wish(record.id));
        let (world, now) = (World::Live, self.clock.now());
        let moved = self.live.change_access(&world, &record.author, &uses, now);
        moved.await.map_err(text)?;
        Ok(())
    }

    /// Whether these people have a version of their own, by the live database.
    async fn is_as_it_should(&self) -> Result<(), String> {
        for (person, has_one) in [(ANA, true), (MIRA, true), (TOMA, false)] {
            let id = PersonId::new(person).map_err(text)?;
            let access = self.live.access(&World::Live, &id).await.map_err(text)?;
            let access = access.ok_or_else(|| format!("the school does not know {person}"))?;
            if (*access.version() != AppVersion::Main) != has_one {
                return Err(format!("{person} has another version than planned"));
            }
        }
        Ok(())
    }

    fn ports(&self, recorded: Vec<Recorded>, releases: FakeReleases) -> Ports {
        let ai = Ai {
            note: Some(note(&recorded)),
            settings: build::Settings {
                // It stands in the row of each version. Nobody asks this AI here.
                model: "claude-opus-5-6, recorded on 24 December 2026".to_owned(),
                max_answer_tokens: 0,
            },
            // Two pupils' wishes at once would need more containers than the demo keeps.
            at_once: 1,
            model: Arc::new(Player { wishes: recorded }),
        };
        Ports {
            live: self.live.clone(),
            release: self.live.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            connections: self.connections.clone(),
            workspace: self.platform.clone(),
            dialer: self.platform.clone(),
            // No update runs here. The builder reads the owner's checks of the live release in it.
            releases: Arc::new(releases),
            // So nothing is ever kept.
            kept: Arc::new(FakeKeptPages::default()),
            clock: self.clock.clone(),
            ids: Arc::new(SystemIds),
            runner: Arc::new(Runner::new(self.ledger.clone(), Arc::new(NoHook))),
            ai: Some(ai),
        }
    }
}

/// Only the fakes see it. The real one is an image of Docker.
fn class_app() -> Result<AppSource, String> {
    let image = ImageRef::new(format!("class-app@sha256:{}", "0".repeat(64)));
    let reference = image.map_err(text)?;
    Ok(AppSource::Image { reference })
}

/// The only release that there is, with these checks of its owner.
fn only(id: &ReleaseId, owner_checks: Vec<Check>) -> Result<FakeReleases, String> {
    let releases = FakeReleases::default();
    releases.add(NewRelease {
        id: id.clone(),
        previous: None,
        app: class_app()?,
        migrations: vec![],
        owner_checks,
        contract: 1.try_into().map_err(text)?,
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    });
    Ok(releases)
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

/// Random, and made at every start.
fn key() -> [u8; 32] {
    let (one, two) = (SystemIds.random(), SystemIds.random());
    let mut bytes = one.into_iter().chain(two);
    std::array::from_fn(|_| bytes.next().unwrap_or_default())
}

impl Product {
    /// `first`: the containers of `homes` that are there already, each with its line. All of them have to be up.
    /// `recorded`: the wishes that can be made. `owner_checks` run on each of them. `Err` says what failed.
    pub async fn open(
        visitors: TcpListener,
        first: Vec<(Arc<Container>, Line)>,
        homes: Homes,
        versions: Vec<Finished>,
        recorded: Vec<Recorded>,
        owner_checks: Vec<Check>,
    ) -> Result<Self, String> {
        let port = visitors.local_addr().map_err(text)?.port();
        let release = ReleaseId::new(RELEASE).map_err(text)?;
        let outside = Outside::new(&release).await?;
        let main = outside.main_app(&release, homes).await?;
        let before = versions.len();
        for version in versions {
            outside.give(version, &main).await?;
        }
        outside.is_as_it_should().await?;

        let router = router::Settings::new("http", &host(port));
        let sentence = Some(SAYS.to_owned());
        // Nobody is the owner here: their pages are about updates.
        let mounted = mount_with(
            outside.ports(recorded.clone(), only(&release, owner_checks)?),
            router,
            vec![],
            key(),
            sentence,
        );
        let mounted = mounted.await.map_err(text)?;
        let mut sites = mounted.sites;
        // Both addresses that take a wish: the form on `manage`, and the panel beside the app.
        let door = |place, behind| {
            Arc::new(Door {
                behind,
                place,
                frame: mounted.frame.clone(),
                live: outside.live.clone(),
                ledger: outside.ledger.clone(),
                recorded: recorded.clone(),
                before,
            })
        };
        sites.manage = door(Place::Manage, sites.manage);
        sites.app = door(Place::App, sites.app);
        let doorman: String = key().iter().map(|byte| format!("{byte:02x}")).collect();
        let header = HeaderValue::from_str(&doorman).map_err(text)?;
        let data = Data {
            endpoint: Arc::new(DataEndpoint::new(
                Secret::new(doorman),
                mounted.access,
                None,
            )),
            key: header,
            limits: LIMITS,
        };
        let lines = first.into_iter();
        let lines = lines.map(|(container, line)| data.serves(&container, line));
        Ok(Self {
            lines: lines.collect(),
            data,
            background: Background::start(mounted.work, LIMITS.restarts),
            public: Waiting::start(
                Entrance {
                    door: Box::new(visitors),
                    site: Arc::new(Public::new(HOST, sites)),
                },
                LIMITS,
            ),
        })
    }

    /// A page that is on its way may still ask for data, so the lines end after the visitors' address.
    pub async fn close(self) {
        self.public.stop().await;
        for line in self.lines {
            line.stop().await;
        }
        self.background.stop(END).await;
    }

    /// Where the visitors are.
    pub fn address(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }
}
