//! Connects the features to the ports they use. Live never substitutes a fake.

pub mod alone;
pub mod databases;
pub mod facts;
mod installation;
pub mod kept_pages;
pub mod live;
#[cfg(feature = "offline")]
mod offline;
pub mod offline_command;
pub mod package;
mod passes;
pub mod recovering;
pub mod releases;
pub mod school;
pub mod system;
pub mod tidying;

use self::package::{AppPackage, Hosted, check_runner};
use self::releases::NamesOfToday;
use crate::frame::{self, Frame, Pages, Place, StartSteps, TestPerson};
use crate::manage::map::{self, MAP, MapPages};
use crate::manage::shared::SharedPages;
use crate::manage::updates::shown::{self, ShownPages};
use crate::manage::updates::{self, UPDATES, UpdatePages};
use crate::manage::wishes::no_ai::NoAi;
use crate::manage::wishes::panel::AroundTheApp;
use crate::manage::wishes::work::{self, Settling, Wishing};
use crate::manage::wishes::{self, Wishes};
use crate::router::{self, Router};
use crate::shell::data::DataEndpoint;
use crate::shell::settings::{Outside, Scheme, Settings};
use crate::shell::site::{Answered, NoAnswer, Site, Sites};
use crate::shell::work::{Jobs, Work};
use crate::updates::{Connected, OwnersUpdate};
use crate::visits::{self, Visits};
use http::request::Parts as Head;
use http::{Method, Request, Response};
use std::fmt::Display;
use std::path::PathBuf;
use std::sync::Arc;
use yours_access::Access;
use yours_core::app::Contracts;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::operation::Runner;
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::model::Model;
use yours_core::ports::platform::Capacity;
use yours_core::ports::router::PageGate;
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::{OpenYeses, Releases};
use yours_core::ports::versions::{Observations, Rebuild};
use yours_core::secret::Secret;
use yours_core::time::Time;
use yours_sharing::joins;
use yours_sharing::openings::Openings;
use yours_updates::copy::FirstFailed;
use yours_updates::run::Updates;
use yours_wishes::accept::{self, Trials};
use yours_wishes::build::{self, Builder};

/// Everything outside of this program, real or fake.
pub struct Ports {
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub fleet: Arc<dyn Fleet>,
    /// Which machine's database `live` and `release` use for each world.
    pub connections: Arc<dyn Connections>,
    pub workspace: Arc<dyn Workspace>,
    pub dialer: Arc<dyn Dialer>,
    /// The same as the run of an update has. Otherwise the owner's page shows none of its pages.
    pub kept: Arc<dyn KeptPages>,
    /// The owner's checks of the live release also run on each new wish.
    pub releases: Arc<dyn Releases>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// The one of the whole program, or two could work on the same operation.
    pub runner: Arc<Runner>,
    /// `None`: no AI is set up. Nobody can make a wish then, and everything else works.
    pub ai: Option<Ai>,
}

/// What a wish needs of the AI.
pub struct Ai {
    pub model: Arc<dyn Model>,
    pub settings: build::Settings,
    /// So many wishes are worked on at the same time. Each needs two machines while it is tested.
    pub at_once: usize,
    /// What people read at the form for a wish, in place of our sentence that their words go to an AI service on the
    /// internet. Text, and each line of it that is not empty is a paragraph. `None`: our sentence.
    /// Nothing of our sentence stays. So with a real AI service, the note has to say itself that the words leave this
    /// computer, and that no names belong in them.
    pub note: Option<String>,
}

impl Ai {
    /// A starting value for `at_once`.
    pub const AT_ONCE: usize = 2;
}

/// The parts that work on the ports, the same for real ones and fakes.
pub struct Mounted {
    pub access: Arc<Access>,
    pub sites: Sites,
    /// Our page around the app. Whoever answers something before a site does, learns here who asks, and answers in the look of
    /// all our pages.
    pub frame: Arc<Frame>,
    /// The router's gate, for the switch of an update.
    pub gate: Arc<dyn PageGate>,
    pub work: Vec<Arc<dyn Work>>,
    /// Visits to test worlds, for checks and for the tests of an update.
    pub observations: Arc<dyn Observations>,
    /// The kept pages in their closed frames. It gives the owner's page their addresses.
    pub shown: Arc<ShownPages>,
    /// Makes wishes.
    pub builder: Arc<Builder>,
    /// Builds them again for an update. Without an AI it is one that builds nothing.
    pub rebuild: Arc<dyn Rebuild>,
    /// It also writes down each open yes, which an update asks for (`OpenYeses`).
    pub trials: Arc<Trials>,
    for_owner: ForOwner,
}

/// What our pages work with. Those of the owner open in `connect_updates`.
struct ForOwner {
    owners: Vec<PersonId>,
    frame: Arc<Frame>,
    wishes: Arc<Wishes>,
    openings: Arc<Openings>,
    live: Arc<dyn LiveStore>,
    ledger: Arc<dyn Ledger>,
    release: Arc<dyn ReleaseState>,
    kept: Arc<dyn KeptPages>,
    shown: Arc<ShownPages>,
    clock: Arc<dyn Clock>,
}

impl ForOwner {
    /// `app.<host>` or `try.<host>`, with the widget.
    fn around_the_app(&self, place: Place) -> Arc<AroundTheApp> {
        Arc::new(AroundTheApp {
            frame: self.frame.clone(),
            wishes: self.wishes.clone(),
            place,
        })
    }

    fn site(&self, owners: Option<OwnersPages>) -> Arc<ManagePages> {
        Arc::new(ManagePages {
            frame: self.frame.clone(),
            wishes: self.wishes.clone(),
            shared: SharedPages {
                frame: self.frame.clone(),
                openings: self.openings.clone(),
                wishes: self.wishes.clone(),
            },
            owners,
        })
    }
}

impl Mounted {
    /// The updates need parts of this, so they come after it. From now on, an update that has begun goes on by
    /// itself, and the owner has their pages. `capacity` is the memory of the server, for the map.
    pub fn connect_updates(
        &mut self,
        updates: Arc<Updates>,
        capacity: Arc<dyn Capacity>,
    ) -> Arc<OwnersUpdate> {
        let its = &self.for_owner;
        let run = Connected {
            updates: updates.clone(),
            ledger: its.ledger.clone(),
        };
        let work = Arc::new(OwnersUpdate::new(Arc::new(run), its.clock.clone()));
        let map = map::Outside {
            frame: its.frame.clone(),
            ledger: its.ledger.clone(),
            release: its.release.clone(),
            capacity,
            people: Arc::new(map::InUse(its.live.clone())),
            results: Some(updates.clone()),
            clock: its.clock.clone(),
        };
        let of_updates = updates::Outside {
            frame: its.frame.clone(),
            ledger: its.ledger.clone(),
            work: work.clone(),
            results: updates,
            kept: its.kept.clone(),
            shown: its.shown.clone(),
            clock: its.clock.clone(),
        };
        self.sites.manage = its.site(Some(OwnersPages {
            map: MapPages::new(map, its.owners.clone()),
            updates: UpdatePages::new(of_updates, its.owners.clone()),
        }));
        self.work.push(work.clone());
        work
    }
}

/// `owners` get links to their pages, so `connect_updates` has to come before anybody does. `pass_key` signs the
/// passes. It is random and made at every start.
pub async fn mount(
    ports: Ports,
    router: router::Settings,
    owners: Vec<PersonId>,
    pass_key: [u8; 32],
) -> Result<Mounted, WiringError> {
    mounted(ports, router, owners, pass_key, None, None).await
}

/// The same for the app of a package. `None`: the class app.
pub async fn mount_app(
    ports: Ports,
    router: router::Settings,
    owners: Vec<PersonId>,
    pass_key: [u8; 32],
    app: Option<Hosted>,
) -> Result<Mounted, WiringError> {
    mounted(ports, router, owners, pass_key, None, app).await
}

/// The same, and `sentence` stands on each page of ours, for example what stands in for virtax in a demo.
pub async fn mount_with(
    ports: Ports,
    router: router::Settings,
    owners: Vec<PersonId>,
    pass_key: [u8; 32],
    sentence: Option<String>,
) -> Result<Mounted, WiringError> {
    mounted(ports, router, owners, pass_key, sentence, None).await
}

async fn mounted(
    ports: Ports,
    router: router::Settings,
    owners: Vec<PersonId>,
    pass_key: [u8; 32],
    sentence: Option<String>,
    app: Option<Hosted>,
) -> Result<Mounted, WiringError> {
    let access = access(&ports, pass_key, app.as_ref());
    let package = app.map(|app| app.package);
    let (people, now) = invented(package.as_deref())?;
    let mut pages = of_the_frame(&router, people, &owners);
    (pages.sentence, pages.has_ai) = (sentence, ports.ai.is_some());
    let observations = visits_to_test_worlds(&ports, access.clone(), now);
    let jobs = Jobs::new(ports.live.clone(), ports.release.clone(), vec![]);
    let made = Made::new(&ports, observations.clone(), package)?;
    made.write_down_yeses().await;
    let kept = ports.kept.clone();
    let shown_at = shown::Settings::new(&router.scheme, &router.host);
    let outside = around_the_router(ports, access.clone());
    let release = outside.release.clone();
    let router = Arc::new(Router::start(outside.clone(), router).await);
    let shown = shown_pages(kept.clone(), &outside, router.clone(), shown_at);
    let outside = frame::Outside {
        live: outside.live,
        ledger: outside.ledger,
        router: router.clone(),
        clock: outside.clock,
        ids: outside.ids,
    };
    let frame = Arc::new(Frame::new(outside.clone(), pages));
    let openings = openings(&outside, release.clone(), owners.clone());
    let for_owner = ForOwner {
        owners,
        wishes: Arc::new(made.pages(frame.clone(), &outside, openings.clone())),
        openings,
        frame: frame.clone(),
        live: outside.live,
        ledger: outside.ledger,
        release,
        kept,
        shown: shown.clone(),
        clock: outside.clock,
    };
    Ok(Mounted {
        access,
        sites: Sites {
            app: for_owner.around_the_app(Place::App),
            trial: for_owner.around_the_app(Place::Try),
            manage: for_owner.site(None),
            views: shown.clone(),
        },
        frame: for_owner.frame.clone(),
        gate: router,
        work: vec![
            Arc::new(jobs),
            made.wishing,
            Arc::new(Settling(made.trials.clone())),
        ],
        observations,
        shown,
        rebuild: made.rebuild,
        builder: made.builder,
        trials: made.trials,
        for_owner,
    })
}

fn of_the_frame(
    router: &router::Settings,
    people: Vec<TestPerson>,
    owners: &[PersonId],
) -> frame::Settings {
    let mut pages = frame::Settings::new(&router.scheme, &router.host, people);
    pages.owners = owners.to_vec();
    pages
}

/// Others use a change that one person has kept (spec 13).
fn openings(
    outside: &frame::Outside,
    release: Arc<dyn ReleaseState>,
    owners: Vec<PersonId>,
) -> Arc<Openings> {
    let ports = joins::Ports {
        store: outside.live.clone(),
        release,
        ledger: outside.ledger.clone(),
        clock: outside.clock.clone(),
    };
    Arc::new(Openings::new(ports, owners))
}

/// Whom a visitor can choose, and the time of the test worlds.
fn invented(package: Option<&AppPackage>) -> Result<(Vec<TestPerson>, Time), WiringError> {
    if let Some(package) = package {
        return Ok((package.people(), package.now()));
    }
    let school = school::invented().map_err(|why| WiringError::School(why.to_string()))?;
    Ok((school.people, school.now))
}

fn around_the_router(ports: Ports, passes: Arc<Access>) -> router::Outside {
    router::Outside {
        live: ports.live,
        release: ports.release,
        ledger: ports.ledger,
        fleet: ports.fleet,
        dialer: ports.dialer,
        passes,
        pages: Arc::new(Pages),
        clock: ports.clock,
        ids: ports.ids,
    }
}

fn access(ports: &Ports, pass_key: [u8; 32], app: Option<&Hosted>) -> Arc<Access> {
    let access = Access::new(
        Secret::new(pass_key),
        ports.clock.clone(),
        ports.ledger.clone(),
        ports.live.clone(),
        vec![],
    );
    Arc::new(match app {
        Some(app) => access.with_app(app.store.clone()),
        None => access,
    })
}

/// `access` is the one of the data endpoint, or every page would be refused. Every test world has the time of the
/// invented data.
fn visits_to_test_worlds(ports: &Ports, access: Arc<Access>, fixed_time: Time) -> Arc<Visits> {
    let outside = visits::Outside {
        live: ports.live.clone(),
        release: ports.release.clone(),
        ledger: ports.ledger.clone(),
        access,
        dialer: ports.dialer.clone(),
        clock: ports.clock.clone(),
        ids: ports.ids.clone(),
    };
    Arc::new(Visits::new(outside, visits::Settings::new(fixed_time)))
}

/// What makes a wish and lets people try it.
struct Made {
    builder: Arc<Builder>,
    rebuild: Arc<dyn Rebuild>,
    trials: Arc<Trials>,
    wishing: Arc<Wishing>,
    names: Arc<NamesOfToday>,
    has_ai: bool,
    note: Option<String>,
}

fn builder(
    ports: build::Ports,
    settings: build::Settings,
    package: Option<&AppPackage>,
) -> Result<Builder, WiringError> {
    let builder = match package {
        Some(package) => {
            let (first, next) = package.for_questions();
            Builder::for_package(ports, settings, first, next)
        }
        None => Builder::new(ports, settings),
    };
    builder.map_err(|error| not_connected("the wish builder")(&error))
}

impl Made {
    fn new(
        ports: &Ports,
        observations: Arc<dyn Observations>,
        package: Option<Arc<AppPackage>>,
    ) -> Result<Self, WiringError> {
        let names = Arc::new(NamesOfToday::new(ports, package.clone()));
        let package = package.as_deref();
        let checks = check_runner(package, observations)?;
        let (model, settings, at_once): (Arc<dyn Model>, _, _) = match &ports.ai {
            Some(ai) => (ai.model.clone(), ai.settings.clone(), ai.at_once),
            None => {
                let settings = build::Settings {
                    model: "none".to_owned(),
                    max_answer_tokens: 0,
                };
                (Arc::new(NoAi), settings, Ai::AT_ONCE)
            }
        };
        let of_builder = build::Ports {
            model,
            checks: Arc::new(checks),
            fleet: ports.fleet.clone(),
            connections: ports.connections.clone(),
            workspace: ports.workspace.clone(),
            dialer: ports.dialer.clone(),
            store: ports.live.clone(),
            release: ports.release.clone(),
            ledger: ports.ledger.clone(),
            releases: ports.releases.clone(),
            clock: ports.clock.clone(),
            runner: ports.runner.clone(),
        };
        let builder = Arc::new(builder(of_builder, settings, package)?);
        let of_trials = accept::Ports {
            fleet: ports.fleet.clone(),
            workspace: ports.workspace.clone(),
            store: ports.live.clone(),
            release: ports.release.clone(),
            ledger: ports.ledger.clone(),
            clock: ports.clock.clone(),
            runner: ports.runner.clone(),
        };
        let trials = Arc::new(Trials::new(of_trials, builder.clone()));
        let wishing = Wishing::new(work::Parts {
            builder: builder.clone(),
            trials: trials.clone(),
            ledger: ports.ledger.clone(),
            at_once,
        });
        let rebuild: Arc<dyn Rebuild> = match &ports.ai {
            Some(_) => builder.clone(),
            None => Arc::new(NoAi),
        };
        Ok(Self {
            builder,
            rebuild,
            trials,
            wishing: Arc::new(wishing),
            names,
            has_ai: ports.ai.is_some(),
            note: ports.ai.as_ref().and_then(|ai| ai.note.clone()),
        })
    }

    /// An update can be the next thing that happens, and it goes by what the ledger says. This asks no machine.
    /// The program starts also when it fails: `Settling` does it again right after that.
    async fn write_down_yeses(&self) {
        if self.trials.write_down().await.is_err() {
            tracing::warn!("no answer from the stores, so an open yes may not be written down yet");
        }
    }

    fn pages(
        &self,
        frame: Arc<Frame>,
        outside: &frame::Outside,
        openings: Arc<Openings>,
    ) -> Wishes {
        Wishes::new(wishes::Parts {
            frame,
            live: outside.live.clone(),
            ledger: outside.ledger.clone(),
            clock: outside.clock.clone(),
            ids: outside.ids.clone(),
            builder: self.builder.clone(),
            trials: self.trials.clone(),
            openings,
            wishing: self.wishing.clone(),
            names: self.names.clone(),
            has_ai: self.has_ai,
            note: self.note.clone(),
        })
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
    /// The same updates, for the owner: it is in `work` too, so whatever begins here goes on by itself.
    pub owners_update: Option<Arc<OwnersUpdate>>,
    /// The program's own connection, only to read through it, so that nobody opens the file a second time.
    pub ledger: Arc<dyn Ledger>,
    /// These two only through `data_endpoint`, so that no program can forget the second one.
    doorman_key: Secret<String>,
    /// What the data endpoint speaks. `None`: the class app.
    contracts: Option<Contracts>,
}

impl Parts {
    /// Where the doorman brings the questions of the apps. The product, the programs of the live runs and their
    /// rehearsals all take this one.
    pub fn data_endpoint(&self) -> DataEndpoint {
        let (key, access) = (self.doorman_key.clone(), self.access.clone());
        DataEndpoint::new(key, access, self.contracts.clone())
    }

    /// What the doorman has to say.
    pub fn doorman_key(&self) -> &Secret<String> {
        &self.doorman_key
    }
}

fn not_connected(part: &'static str) -> impl Fn(&dyn Display) -> WiringError {
    move |why| WiringError::NotConnected {
        part,
        why: why.to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WiringError {
    #[error("no connection to {part}: {why}")]
    NotConnected { part: &'static str, why: String },
    #[error(
        "the ledger {} is in use: another control or first-database runs with it. Stop that one first: \
         `fuser {}` says which one it is. Deleting that file does not help.",
        file.display(), lock.display()
    )]
    LedgerInUse { file: PathBuf, lock: PathBuf },
    #[error(
        "the ledger {} is from an older control, and so are its databases. This one can't read them, and has changed \
         nothing. Go on with the older control, or begin again without the old data: name a new file in \
         `ledger_file` and start first-database.",
        file.display()
    )]
    OldLedger { file: PathBuf },
    #[error("cannot lock the ledger {}: {why}", file.display())]
    LedgerNotLocked { file: PathBuf, why: String },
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
    #[error("contracts/seed.json can't be read: {0}")]
    School(String),
    #[error("the app package (setting `package`) can't be used: {}: {why}", file.display())]
    Package { file: PathBuf, why: String },
    #[error(
        "the live database has the tables of a contract.json that isn't in the app package any more (setting `package`). Put \
         the old file back. The next contract of an app comes in a folder of its own, behind the others."
    )]
    OtherContract,
    #[error(
        "{release} is live and has a later contract than the first one, and the folder of the releases (setting `releases`) \
         doesn't have it. Put it back."
    )]
    ReleaseGone { release: ReleaseId },
    /// It was built without the feature `offline`.
    #[error("this program has no fakes in it, so it can't run the offline profile")]
    NoFakes,
}

/// `port` is where the public listener really is: the settings may leave the choice to the system.
/// `steps` hears where the start is.
pub async fn connect(
    settings: &Settings,
    port: u16,
    steps: &StartSteps,
) -> Result<Parts, WiringError> {
    match &settings.outside {
        #[cfg(not(feature = "offline"))]
        Outside::Fakes => Err(WiringError::NoFakes),
        #[cfg(feature = "offline")]
        Outside::Fakes => {
            let owners = settings.owners.clone();
            let package = AppPackage::read_all(&settings.package)?.map(Arc::new);
            offline::connect(visitors(settings, port), owners, settings.school, package).await
        }
        Outside::Real(real) => {
            let owners = settings.owners.clone();
            live::connect(real, visitors(settings, port), owners, steps).await
        }
    }
}

fn random() -> Result<[u8; 32], WiringError> {
    system::random().map_err(|_| WiringError::Randomness)
}

/// Everything on `manage.<host>`.
struct ManagePages {
    frame: Arc<Frame>,
    wishes: Arc<Wishes>,
    shared: SharedPages,
    owners: Option<OwnersPages>,
}

/// Both ask by themselves who is there, and for everybody else than the owner there is no such page.
struct OwnersPages {
    map: MapPages,
    updates: UpdatePages,
}

impl Site for ManagePages {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        let path = request.uri().path();
        if let Some(pages) = &self.owners {
            if path.starts_with(MAP) {
                return pages.map.answer(request);
            }
            if path.starts_with(UPDATES) {
                return pages.updates.answer(request);
            }
        }
        Box::pin(async move {
            let session = self.frame.session(&request).await;
            // It is on every page of `manage`, so no group of pages has it alone.
            if (request.method(), request.uri().path()) == (&Method::POST, frame::SIGN_OUT) {
                let signed_out = match session {
                    Ok(session) => self.frame.manage_signs_out(&request, &session).await,
                    Err(answer) => Err(answer),
                };
                return signed_out.unwrap_or_else(|answer| *answer);
            }
            if let Ok(session) = &session
                && let Some(answer) = self.shared.answer(&request, session).await
            {
                return answer;
            }
            self.wishes.answer(&request, session).await
        })
    }

    fn in_place_of_an_answer(&self, head: &Head, why: NoAnswer) -> Response<Vec<u8>> {
        self.frame.in_place_of_an_answer(head, why)
    }
}
