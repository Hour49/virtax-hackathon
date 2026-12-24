//! Connects the features to the ports they use. Live never substitutes a fake.

pub mod databases;
mod installation;
pub mod kept_pages;
pub mod live;
pub mod missing;
mod passes;
pub mod recovering;
pub mod releases;
pub mod system;
pub mod tidying;

use crate::frame::{self, Frame, Pages, TestPerson};
use crate::manage::updates::shown::{self, ShownPages};
use crate::router::{self, Router};
use crate::shell::settings::{Outside, Scheme, Settings};
use crate::shell::site::{Answered, Site, Sites};
use crate::shell::work::{Jobs, Work};
use crate::visits::{self, Visits};
use http::{HeaderValue, Request, Response};
use std::sync::Arc;
use yours_access::Access;
use yours_core::formats::change::FilePath;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::ReleaseId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Dialer;
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::router::PageGate;
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::versions::Observations;
use yours_core::secret::Secret;
use yours_core::time::Time;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::copy::FirstFailed;
use yours_updates::run::Updates;

/// Everything outside of this program, real or fake.
pub struct Ports {
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub fleet: Arc<dyn Fleet>,
    pub dialer: Arc<dyn Dialer>,
    /// The same as the run of an update has.
    pub kept: Arc<dyn KeptPages>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// The parts that work on the ports, the same for real ones and fakes.
pub struct Mounted {
    pub access: Arc<Access>,
    pub sites: Sites,
    /// The router's gate, for the switch of an update.
    pub gate: Arc<dyn PageGate>,
    pub work: Vec<Arc<dyn Work>>,
    /// Visits to test worlds, for checks and for the tests of an update.
    pub observations: Arc<dyn Observations>,
    /// The kept pages in their closed frames. It gives the owner's page their addresses.
    pub shown: Arc<ShownPages>,
}

/// `pass_key` signs the passes. It is random and made at every start.
pub async fn mount(ports: Ports, router: router::Settings, pass_key: [u8; 32]) -> Mounted {
    let access = Arc::new(Access::new(
        Secret::new(pass_key),
        ports.clock.clone(),
        ports.ledger.clone(),
        ports.live.clone(),
        vec![],
    ));
    let pages = frame::Settings::new(&router.scheme, &router.host, invented_people());
    let visits = visits::Outside {
        live: ports.live.clone(),
        release: ports.release.clone(),
        ledger: ports.ledger.clone(),
        access: access.clone(),
        dialer: ports.dialer.clone(),
        clock: ports.clock.clone(),
        ids: ports.ids.clone(),
    };
    // Every test world has the time of the invented school.
    let fixed_time = School::invented().now.0;
    let observations = Arc::new(Visits::new(visits, visits::Settings::new(fixed_time)));
    let jobs = Jobs::new(ports.live.clone(), ports.release.clone(), vec![]);
    let outside = router::Outside {
        live: ports.live,
        release: ports.release,
        ledger: ports.ledger,
        fleet: ports.fleet,
        dialer: ports.dialer,
        passes: access.clone(),
        pages: Arc::new(Pages),
        clock: ports.clock,
        ids: ports.ids,
    };
    let shown_at = shown::Settings::new(&router.scheme, &router.host);
    let router = Arc::new(Router::start(outside.clone(), router).await);
    let shown = shown_pages(ports.kept, &outside, router.clone(), shown_at);
    let outside = frame::Outside {
        live: outside.live,
        ledger: outside.ledger,
        router: router.clone(),
        clock: outside.clock,
        ids: outside.ids,
    };
    let frame = Arc::new(Frame::new(outside, pages));
    Mounted {
        access,
        sites: Sites {
            app: frame.clone(),
            trial: frame,
            manage: Arc::new(ManagePage),
            // Not built yet: `shown` stands before the router.
            views: router.clone(),
        },
        gate: router,
        work: vec![Arc::new(jobs)],
        observations,
        shown,
    }
}

fn shown_pages(
    kept: Arc<dyn KeptPages>,
    outside: &router::Outside,
    router: Arc<Router>,
    settings: shown::Settings,
) -> Arc<ShownPages> {
    let outside = shown::Outside {
        kept,
        clock: outside.clock.clone(),
        ids: outside.ids.clone(),
        router,
    };
    Arc::new(ShownPages::new(outside, settings))
}

/// Everybody in the invented school. A visitor chooses one of them.
fn invented_people() -> Vec<TestPerson> {
    let people = School::invented().people.into_iter();
    let people = people.map(|one| TestPerson {
        id: one.id,
        name: one.name,
        role: one.role,
    });
    people.collect()
}

/// The addresses that a browser sees.
pub fn visitors(settings: &Settings, port: u16) -> router::Settings {
    match settings.scheme {
        Scheme::Https => router::Settings::new("https", &settings.host),
        // Browsers leave out the usual port, also in `Origin`.
        Scheme::Http if port == 80 => router::Settings::new("http", &settings.host),
        Scheme::Http => router::Settings::new("http", &format!("{}:{port}", settings.host)),
    }
}

pub struct Parts {
    pub access: Arc<Access>,
    pub sites: Sites,
    pub work: Vec<Arc<dyn Work>>,
    /// `None`: this profile has no updates.
    pub updates: Option<Arc<Updates>>,
    pub doorman_key: Secret<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WiringError {
    #[error("no connection to {part}: {why}")]
    NotConnected { part: &'static str, why: String },
    /// Only the image of the first release is in the settings.
    #[error("{release} is live and has no base, and app_image is of another release")]
    NoBase { release: ReleaseId },
    #[error("no base for {release}: {why}")]
    NotMade { release: ReleaseId, why: String },
    #[error(transparent)]
    FirstDatabase(FirstFailed),
    #[error("the base of {release} was made from another image than the one in app_image")]
    OtherApp { release: ReleaseId },
    #[error("system randomness unavailable")]
    Randomness,
    #[error("invalid offline seed")]
    OfflineSeed,
}

/// `port` is where the public listener really is: the settings may leave the choice to the system.
pub async fn connect(settings: &Settings, port: u16) -> Result<Parts, WiringError> {
    match &settings.outside {
        Outside::Fakes => offline(visitors(settings, port)).await,
        Outside::Real(real) => live::connect(real, visitors(settings, port)).await,
    }
}

async fn offline(router: router::Settings) -> Result<Parts, WiringError> {
    let seed = |_| WiringError::OfflineSeed;
    let release = ReleaseId::new("offline-1").map_err(seed)?;
    let time = Time::from_seconds(1_798_027_200).map_err(seed)?;
    let live = Arc::new(FakeLive::new(School::invented(), release.clone()));
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(time));
    let platform = Arc::new(FakePlatform::default());
    let fleet = Arc::new(FakeFleet::new(
        platform.clone(),
        ledger.clone(),
        clock.clone(),
    ));
    main_app(&fleet, &release).await?;
    let ports = Ports {
        live: live.clone(),
        release: live,
        ledger,
        fleet,
        dialer: platform,
        kept: Arc::new(FakeKeptPages::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
    };
    let mounted = mount(ports, router, random()?).await;
    Ok(Parts {
        access: mounted.access,
        sites: mounted.sites,
        work: mounted.work,
        updates: None,
        doorman_key: Secret::new(random()?.iter().map(|byte| format!("{byte:02x}")).collect()),
    })
}

/// A small app without data stands in for the class app.
async fn main_app(fleet: &FakeFleet, release: &ReleaseId) -> Result<(), WiringError> {
    let seed = |_| WiringError::OfflineSeed;
    let image = format!("offline-app@sha256:{}", "0".repeat(64));
    let reference = ImageRef::new(image).map_err(seed)?;
    let app = AppSource::Image { reference };
    let home = FilePath::new("pages/home.php").map_err(seed)?;
    let inside = Inside {
        files: [(home, b"<h1>The offline app</h1>".to_vec())].into(),
        ..Inside::default()
    };
    let seed = |_| WiringError::OfflineSeed;
    fleet
        .add_app(&app, Arc::new(PlainApp), inside)
        .map_err(seed)?;
    let school = fleet.capture_school(release).await.map_err(seed)?;
    fleet
        .build_base(release, &app, &school)
        .await
        .map_err(seed)?;
    Ok(())
}

fn random() -> Result<[u8; 32], WiringError> {
    system::random().map_err(|_| WiringError::Randomness)
}

/// Until the pages of `manage` are there.
struct ManagePage;

impl Site for ManagePage {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async {
            let mut answer = Response::new(b"<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Control offline</title><h1>Control is running offline</h1><p>The local services are ready.</p></html>".to_vec());
            answer.headers_mut().insert(
                "content-type",
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            answer
                .headers_mut()
                .insert("cache-control", HeaderValue::from_static("no-store"));
            answer.headers_mut().insert(
                "content-security-policy",
                HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
            );
            answer
        })
    }
}
