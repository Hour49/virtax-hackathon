//! The real side of every port. No fake gets in here: what cannot be connected ends the start with its
//! name.

use super::databases::{self, Databases, Streams};
use super::facts::{Comparing, WithFacts};
use super::kept_pages::KeptPagesFolder;
use super::package::{AppPackage, Hosted, check_runner};
use super::recovering::Recovering;
use super::releases::ReleaseFolder;
use super::system::{SystemClock, SystemIds};
use super::tidying::Tidying;
use super::{
    Ai, Mounted, Parts, Ports, WiringError, installation, mount_app, not_connected, random,
};
use crate::frame::{StartStep, StartSteps};
use crate::router;
use crate::shell::settings::{self, AiSettings, LiveSchool, Real};
use std::fmt::Display;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_adapter_llm as llm;
use yours_adapter_postgres::v1::Postgres;
use yours_adapter_sqlite::{OpenError, SqliteLedger};
use yours_adapter_virtax::{App, Virtax};
use yours_checks::run::Runner as CheckRunner;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, OperationId, PersonId};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Capacity, Disks, Machines, Networks, Points};
use yours_core::ports::updates::Releases;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_fleet::machines::{self, MachineFleet};
use yours_fleet::recover::Recovery;
use yours_updates::compare::compare;
use yours_updates::copy::{
    self, Copier, FirstParts, LiveMachine, MachineParts, PauseLimit, SchoolMachine,
};
use yours_updates::old_version::{self, Mixed};
use yours_updates::pause::OnePause;
use yours_updates::rebuild::{self, Rebuilder};
use yours_updates::records::Records;
use yours_updates::run::{self, Updates};
use yours_updates::switch::{self, Switcher};
use yours_wishes::build;

/// For a call that virtax answers at once.
const SHORT: Duration = Duration::from_secs(10);
/// Where the image of the class app has its files, and where it listens.
const APP: (&str, u16) = ("/var/www/html", 80);

/// Everything that virtax does for us. The rehearsal of golden path 3 brings its own.
pub trait Platform:
    Machines + Points + Networks + Disks + Capacity + Dialer + Workspace + 'static
{
}

impl<P> Platform for P where
    P: Machines + Points + Networks + Disks + Capacity + Dialer + Workspace + 'static
{
}

/// The real parts, connected.
pub struct Live {
    pub store: Arc<Postgres>,
    pub ledger: Arc<SqliteLedger>,
    pub fleet: Arc<MachineFleet>,
    pub workspace: Arc<dyn Workspace>,
    pub dialer: Arc<dyn Dialer>,
    /// The one of the whole program: the run of an update writes them, and the owner's page shows them.
    pub kept: Arc<KeptPagesFolder>,
    /// The one of the whole program: for wishes, trials and updates.
    pub runner: Arc<Runner>,
}

pub(super) async fn connect(
    real: &Real,
    router: router::Settings,
    owners: Vec<PersonId>,
    steps: &StartSteps,
) -> Result<Parts, WiringError> {
    steps.begins(StartStep::Virtax);
    let virtax = Arc::new(virtax(&marked(real).await?).await?);
    start(real, virtax.clone(), virtax, router, owners, steps).await
}

/// Everything after virtax itself. A test brings its own platform.
pub async fn start<P: Platform>(
    real: &Real,
    platform: Arc<P>,
    streams: Arc<dyn Streams>,
    router: router::Settings,
    owners: Vec<PersonId>,
    steps: &StartSteps,
) -> Result<Parts, WiringError> {
    // First, because it is quick and a person may have to do something for it.
    let ai = real.ai.as_ref().map(ai).transpose()?;
    let databases = Databases {
        streams,
        password: real.database_password.clone(),
    };
    let (store, hosted) = store(real, &databases)?;
    let settings = machines::Settings::default();
    let live = Live::new(store, &real.ledger_file, platform.clone(), settings).await?;
    let database = live_machine(&live, &platform);

    // To end what was cut off, the live database is needed, except in the middle of a way back: then
    // there is no live one, and the way back connects the new one itself.
    steps.begins(StartStep::Database);
    let connected = connect_live(&database, &live.store).await;
    let package = hosted.as_ref().map(|hosted| hosted.package.clone());
    let releases = Arc::new(ReleaseFolder::new(real.releases.clone()).of(package.clone()));
    let ports = Ports {
        ai,
        ..live.ports(releases.clone())
    };
    let mut mounted = mount_app(ports, router, owners, random()?, hosted.clone()).await?;
    let (image, size) = (&real.database_image, live.fleet.settings().database);
    let app = package
        .clone()
        .map(|package| (package, releases.clone() as Arc<dyn Releases>));
    let schools = databases::test_worlds(app, &platform, &databases, image, size);
    let contracts = package.as_ref().map(|package| package.contracts.clone());
    let parts = UpdateParts::new(&live, &platform, schools, database, &mounted, package);
    let known_releases = releases.clone();
    let updates = parts.connect(&live, platform.clone(), &mounted, releases)?;
    let recovering = Recovering(updates.clone());
    steps.begins(StartStep::Unfinished);
    let is_over = end_unfinished(&recovering, &live, &parts.database, connected.is_ok()).await?;
    if let Some(hosted) = &hosted {
        hosted.fits_its_database().await?;
        if is_over {
            let written_down = known_releases.as_ref();
            hosted
                .knows_the_live_release(&*live.store, written_down)
                .await?;
        }
    }
    let (ledger, store) = (live.ledger.as_ref(), live.store.as_ref());
    let fleet = live.fleet.as_ref();
    complete(real, ledger, store, &parts.copier, fleet, steps).await?;
    if !is_over {
        mounted.work.push(Arc::new(recovering));
    }
    let owners_update = mounted.connect_updates(updates.clone(), platform);
    let recovery = Recovery::new((*live.fleet).clone(), parts.database);
    mounted.work.push(Arc::new(Tidying(recovery)));
    Ok(Parts {
        access: mounted.access,
        sites: mounted.sites,
        work: mounted.work,
        updates: Some(updates),
        owners_update: Some(owners_update),
        ledger: live.ledger.clone(),
        doorman_key: real.doorman_key.clone(),
        contracts,
    })
}

/// The databases, and the app of the package if there is one.
fn store(
    real: &Real,
    databases: &Databases,
) -> Result<(Arc<Postgres>, Option<Hosted>), WiringError> {
    let store = Postgres::on_machines(Arc::new(databases.clone()));
    let Some(package) = package(real)? else {
        return Ok((Arc::new(store), None));
    };
    let store = Arc::new(store.with_app(package.contracts.clone()));
    let hosted = Hosted {
        package,
        store: store.clone(),
    };
    Ok((store, Some(hosted)))
}

fn package(real: &Real) -> Result<Option<Arc<AppPackage>>, WiringError> {
    let package = AppPackage::read_all(&real.package)?;
    Ok(package.map(Arc::new))
}

/// Ends what the last program left in the middle, and makes sure that the live database is connected. `true`: nothing
/// is cut off any more.
async fn end_unfinished(
    recovering: &Recovering,
    live: &Live,
    database: &LiveMachine,
    is_connected: bool,
) -> Result<bool, WiringError> {
    let is_over = recovering.pass().await;
    if is_connected || connect_live(database, &live.store).await.is_ok() {
        return Ok(is_over);
    }
    // The start would end here. But a way back may only have no room, because of machines that were half made when the
    // last program ended. No row names them, and nobody but the fleet's own tidying finds them.
    if live.fleet.tidy().await.is_err() {
        tracing::warn!("not all machines are tidied, and the regular work tries it again");
    }
    let is_over = recovering.pass().await;
    connect_live(database, &live.store).await?;
    Ok(is_over)
}

/// It asks nothing yet. A `claude` that is missing or signed out shows at the first wish.
pub fn ai(settings: &AiSettings) -> Result<Ai, WiringError> {
    let failed = not_connected("the AI");
    let way = match &settings.way {
        settings::Way::Key(key) => llm::Way::Key(key.clone()),
        settings::Way::Claude {
            program,
            scratch,
            config,
            address,
        } => llm::Way::Claude(llm::Claude {
            program: program.clone(),
            scratch: scratch.clone(),
            config: config.clone(),
            address: address.clone(),
        }),
    };
    let price = llm::Price {
        input: settings.input_price.into(),
        output: settings.output_price.into(),
    };
    let client = llm::Client::open(llm::Settings {
        folder: settings.folder.clone(),
        paid: Some(llm::Paid {
            way,
            prices: [(settings.model.clone(), price)].into(),
            cap_micro_dollars: settings.cap.into(),
        }),
    });
    let at_once = usize::try_from(settings.at_once).map_err(|error| failed(&error))?;
    Ok(Ai {
        model: Arc::new(client.map_err(|error| failed(&error))?),
        settings: build::Settings {
            model: settings.model.clone(),
            max_answer_tokens: settings.max_answer_tokens,
        },
        at_once,
        note: None,
    })
}

fn live_machine<P: Platform>(live: &Live, platform: &Arc<P>) -> Arc<LiveMachine> {
    Arc::new(LiveMachine::new(MachineParts {
        ledger: live.ledger.clone(),
        machines: platform.clone(),
        points: platform.clone(),
        networks: platform.clone(),
        disks: platform.clone(),
        connections: live.store.clone(),
        clock: Arc::new(SystemClock),
    }))
}

/// The parts of an update that share something: one runner, and one pause at a time.
struct UpdateParts {
    runner: Arc<Runner>,
    one_pause: OnePause,
    database: Arc<LiveMachine>,
    copier: Arc<Copier>,
    package: Option<Arc<AppPackage>>,
}

impl UpdateParts {
    fn new<P: Platform>(
        live: &Live,
        platform: &Arc<P>,
        schools: Arc<SchoolMachine>,
        database: Arc<LiveMachine>,
        mounted: &Mounted,
        package: Option<Arc<AppPackage>>,
    ) -> Self {
        let runner = live.runner.clone();
        let one_pause = OnePause::default();
        let copier = Arc::new(Copier::new(copy::Parts {
            runner: runner.clone(),
            ledger: live.ledger.clone(),
            release: live.store.clone(),
            pages: mounted.gate.clone(),
            points: platform.clone(),
            database: database.clone(),
            fleet: live.fleet.clone(),
            connections: live.store.clone(),
            schools,
            limit: Arc::new(Limit(FOR_A_COPY)),
            one_pause: one_pause.clone(),
        }));
        Self {
            runner,
            one_pause,
            database,
            copier,
            package,
        }
    }

    /// The whole update.
    fn connect(
        &self,
        live: &Live,
        points: Arc<dyn Points>,
        mounted: &Mounted,
        releases: Arc<ReleaseFolder>,
    ) -> Result<Arc<Updates>, WiringError> {
        let known_pages = releases.known_pages();
        let known_pages = known_pages
            .map_err(|error| not_connected("the releases (setting `releases`)")(&error))?;
        let switcher = Switcher::new(switch::Parts {
            runner: self.runner.clone(),
            ledger: live.ledger.clone(),
            live: live.store.clone(),
            release: live.store.clone(),
            pages: mounted.gate.clone(),
            points,
            database: self.database.clone(),
            fleet: live.fleet.clone(),
            yeses: mounted.trials.clone(),
            limit: Arc::new(Limit(FOR_A_SWITCH)),
            one_pause: self.one_pause.clone(),
        });
        let checks = check_runner(self.package.as_deref(), mounted.observations.clone())?;
        let checks = Arc::new(checks);
        let clock = Arc::new(SystemClock);
        let build = Rebuilder::new(rebuild::Ports {
            fleet: live.fleet.clone(),
            workspace: live.workspace.clone(),
            rebuild: mounted.rebuild.clone(),
        });
        let four_way = Comparing {
            releases: WithFacts(releases.clone()),
            observations: mounted.observations.clone(),
            names: live.store.clone(),
            clock: clock.clone(),
            compare,
        };
        let records = Records {
            live: live.store.clone(),
            observations: mounted.observations.clone(),
            clock: clock.clone(),
        };
        Ok(Arc::new(Updates::new(run::Parts {
            ledger: live.ledger.clone(),
            live: live.store.clone(),
            release: live.store.clone(),
            fleet: live.fleet.clone(),
            releases: Arc::new(WithFacts(releases.clone())),
            build: Arc::new(build),
            checks: checks.clone(),
            four_way: Arc::new(four_way),
            records: Arc::new(records),
            old_with_new: Arc::new(self.old_with_new(live, mounted, checks, releases)),
            observations: mounted.observations.clone(),
            kept: live.kept.clone(),
            copier: self.copier.clone(),
            switcher: Arc::new(switcher),
            clock,
            ids: Arc::new(SystemIds),
            known_pages,
        })))
    }

    fn old_with_new(
        &self,
        live: &Live,
        mounted: &Mounted,
        checks: Arc<CheckRunner>,
        releases: Arc<ReleaseFolder>,
    ) -> Mixed {
        Mixed::new(old_version::Parts {
            ledger: live.ledger.clone(),
            live: live.store.clone(),
            release: live.store.clone(),
            fleet: live.fleet.clone(),
            // It asks for the release that an old version was built for, and compares nothing. So it needs
            // nothing that the owner says about that app.
            releases,
            checks,
            observations: mounted.observations.clone(),
            copier: self.copier.clone(),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
        })
    }
}

/// The last program may have ended while the machine stood still for the point of a switch. Then nobody else
/// lets it go on, and it would not answer.
async fn connect_live(database: &LiveMachine, connections: &Postgres) -> Result<(), WiringError> {
    let failed = not_connected(
        "the live database (`first-database` makes it if this ledger never had one. After an update that went back, \
         the log says what is missing: start again)",
    );
    let machine = database.machine().await.map_err(|error| failed(&error))?;
    let goes_on = database.go_on().await;
    goes_on.map_err(|error| failed(&error))?;
    let connected = Connections::connect(connections, &World::Live, &machine).await;
    connected.map_err(|error| failed(&error))
}

/// How long people wait at most, for a copy and for the point of a switch (spec 05).
pub(super) struct Limit(pub Duration);

pub(super) const FOR_A_COPY: Duration = Duration::from_secs(5);
pub(super) const FOR_A_SWITCH: Duration = Duration::from_secs(8);

impl PauseLimit for Limit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(sleep(self.0))
    }
}

/// Makes the live database, once, for the command `first-database`. It begins with the package of the
/// profile, or with `school`.
pub async fn first_database<P: Platform>(
    real: &Real,
    school: LiveSchool,
    platform: Arc<P>,
    streams: Arc<dyn Streams>,
) -> Result<MachineId, WiringError> {
    let ledger = open_ledger(&real.ledger_file).await?;
    let databases = Databases {
        streams,
        password: real.database_password.clone(),
    };
    let size = machines::Settings::default().database;
    let package = package(real)?;
    let releases = Arc::new(ReleaseFolder::new(real.releases.clone()).of(package.clone()));
    let parts = FirstParts {
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        schools: databases::live_school(
            school,
            package.map(|package| (package, releases as Arc<dyn Releases>)),
            &platform,
            &databases,
            &real.database_image,
            size,
        ),
        disks: platform.clone(),
        networks: platform,
        clock: Arc::new(SystemClock),
    };
    let operation = OperationId::random(&SystemIds);
    let made = copy::first_database(&parts, &real.release, &operation).await;
    made.map_err(WiringError::FirstDatabase)
}

/// A database at an address, for a program that does not have its live database in a machine.
pub async fn database(url: &Secret<String>) -> Result<Arc<Postgres>, WiringError> {
    let worlds = vec![(World::Live, url.clone())];
    let store = Postgres::connect(worlds).await;
    let store = store.map_err(|error| not_connected("the database")(&error))?;
    Ok(Arc::new(store))
}

/// Connecting alone sends nothing, so it asks something, and a wrong key shows here.
pub async fn virtax(settings: &settings::Virtax) -> Result<Virtax, WiringError> {
    let failed = not_connected("virtax");
    let (folder, port) = APP;
    let settings = yours_adapter_virtax::Settings {
        api: settings.api.clone(),
        key: settings.key.clone(),
        mark: settings.mark.clone(),
        short: SHORT,
        long: settings.long,
        app: App {
            folder: folder.to_owned(),
            port,
        },
    };
    let virtax = Virtax::connect(settings).await;
    let virtax = virtax.map_err(|error| failed(&error))?;
    virtax.room().await.map_err(|error| failed(&error))?;
    Ok(virtax)
}

/// The settings of virtax, with the mark of this ledger. Every program that makes something on virtax and
/// writes it into this ledger has to begin with this.
pub async fn marked(real: &Real) -> Result<settings::Virtax, WiringError> {
    let ledger = open_ledger(&real.ledger_file).await?;
    let mark = installation::mark(&real.virtax.mark, ledger.as_ref(), &SystemIds).await;
    Ok(settings::Virtax {
        mark: mark.map_err(|error| not_connected("the ledger")(&error))?,
        ..real.virtax.clone()
    })
}

/// A ledger of an older format has a live database and a stored school of that time, and this program can't read the
/// people in either. The ledger alone could be upgraded, and then every page would fail.
async fn open_ledger(file: &Path) -> Result<Arc<SqliteLedger>, WiringError> {
    let ledger = SqliteLedger::open_without_upgrade(file).await;
    let ledger = ledger.map_err(|error| {
        // Format 0 is a file of another program.
        if matches!(error, OpenError::OldFormat { found: 1.., .. }) {
            let file = file.to_owned();
            return WiringError::OldLedger { file };
        }
        not_connected("the ledger")(&error)
    })?;
    Ok(Arc::new(ledger))
}

impl Live {
    pub async fn new<P: Platform>(
        store: Arc<Postgres>,
        ledger_file: &Path,
        platform: Arc<P>,
        settings: machines::Settings,
    ) -> Result<Self, WiringError> {
        let ledger = open_ledger(ledger_file).await?;
        let outside = machines::Outside {
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks: platform.clone(),
            capacity: platform.clone(),
            dialer: platform.clone(),
            workspace: platform.clone(),
            ledger: ledger.clone(),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
            hook: Arc::new(NoHook),
        };
        Ok(Self {
            store,
            runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
            ledger,
            fleet: Arc::new(MachineFleet::new(outside, settings)),
            workspace: platform.clone(),
            dialer: platform,
            kept: Arc::new(KeptPagesFolder::beside(ledger_file)),
        })
    }

    pub fn ports(&self, releases: Arc<dyn Releases>) -> Ports {
        Ports {
            live: self.store.clone(),
            release: self.store.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            connections: self.store.clone(),
            workspace: self.workspace.clone(),
            dialer: self.dialer.clone(),
            kept: self.kept.clone(),
            releases,
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
            runner: self.runner.clone(),
            // `start` takes it from the settings.
            ai: None,
        }
    }
}

fn app(image: &ImageRef) -> AppSource {
    AppSource::Image {
        reference: image.clone(),
    }
}

/// The base of the live release has to be there before anybody comes, so the first start makes it. It
/// takes minutes: virtax writes the first disk from each new image. The bases of later releases come
/// from updates.
pub async fn complete(
    real: &Real,
    ledger: &dyn Ledger,
    release: &dyn ReleaseState,
    copier: &Copier,
    fleet: &dyn Fleet,
    steps: &StartSteps,
) -> Result<(), WiringError> {
    let failed = not_connected("the live database");
    let live = release.live(&World::Live).await;
    let live = live.map_err(|error| failed(&error))?.release;
    let base = ledger.base(&live).await;
    let base = base.map_err(|error| not_connected("the ledger")(&error))?;
    let ours = app(&real.app_image);
    match base {
        Some(base) if live == real.release && base.app != ours => {
            Err(WiringError::OtherApp { release: live })
        }
        Some(_) => Ok(()),
        None if live != real.release => Err(WiringError::NoBase { release: live }),
        None => {
            tracing::info!(release = %live, "making the first school and the base, which takes minutes");
            let id = OperationId::random(&SystemIds);
            let not_made = |why: &dyn Display| WiringError::NotMade {
                release: live.clone(),
                why: why.to_string(),
            };
            steps.begins(StartStep::School);
            let school = copier.school(&live, &id).await;
            let school = school.map_err(|error| not_made(&error))?;
            steps.begins(StartStep::App);
            let base = fleet.build_base(&live, &ours, &school).await;
            base.map(|_| ()).map_err(|error| not_made(&error))
        }
    }
}
