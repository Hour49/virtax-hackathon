//! The real side of every port. No fake gets in here: what cannot be connected or is not built yet
//! ends the start with its name.

use super::databases::{self, Databases, Streams};
use super::kept_pages::KeptPagesFolder;
use super::missing::NotBuilt;
use super::recovering::Recovering;
use super::system::{SystemClock, SystemIds};
use super::tidying::Tidying;
use super::{Mounted, Parts, Ports, WiringError, installation, mount, not_connected, random};
use crate::router;
use crate::shell::settings::{self, Real};
use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_adapter_postgres::v1::Postgres;
use yours_adapter_sqlite::SqliteLedger;
use yours_adapter_virtax::{App, Virtax};
use yours_checks::run::Runner as CheckRunner;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, OperationId};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Capacity, Disks, Machines, Networks, Points};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_fleet::machines::{self, MachineFleet};
use yours_fleet::recover::Recovery;
use yours_updates::copy::{self, Copier, FirstParts, LiveMachine, MachineParts, PauseLimit};
use yours_updates::pause::OnePause;
use yours_updates::run::{self, Updates};
use yours_updates::switch::{self, Switcher};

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
    pub kept: Arc<KeptPagesFolder>,
    /// The one of the whole program: for wishes, trials and updates.
    pub runner: Arc<Runner>,
}

pub(super) async fn connect(real: &Real, router: router::Settings) -> Result<Parts, WiringError> {
    let virtax = Arc::new(virtax(&marked(real).await?).await?);
    start(real, virtax.clone(), virtax, router).await
}

/// Everything after virtax itself. A test brings its own platform.
pub async fn start<P: Platform>(
    real: &Real,
    platform: Arc<P>,
    streams: Arc<dyn Streams>,
    router: router::Settings,
) -> Result<Parts, WiringError> {
    let databases = Databases {
        streams,
        password: real.database_password.clone(),
    };
    let store = Arc::new(Postgres::on_machines(Arc::new(databases.clone())));
    let settings = machines::Settings::default();
    let live = Live::new(store, &real.ledger_file, platform.clone(), settings).await?;
    let database = live_machine(&live, &platform);

    // To end what was cut off, the live database is needed, except in the middle of a way back: then
    // there is no live one, and the way back connects the new one itself.
    let connected = connect_live(&database, &live.store).await;
    let mut mounted = mount(live.ports(), router, random()?).await?;
    let parts = UpdateParts::new(real, &live, &platform, &databases, database, &mounted);
    let updates = parts.connect(&live, platform, &mounted)?;
    let recovering = Recovering(updates.clone());
    let is_over = recovering.pass().await;
    if connected.is_err() {
        connect_live(&parts.database, &live.store).await?;
    }
    let (ledger, store) = (live.ledger.as_ref(), live.store.as_ref());
    complete(real, ledger, store, &parts.copier, live.fleet.as_ref()).await?;
    if !is_over {
        mounted.work.push(Arc::new(recovering));
    }
    let recovery = Recovery::new((*live.fleet).clone(), parts.database);
    mounted.work.push(Arc::new(Tidying(recovery)));
    Ok(Parts {
        access: mounted.access,
        sites: mounted.sites,
        work: mounted.work,
        updates: Some(updates),
        doorman_key: real.doorman_key.clone(),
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
    kept: Arc<KeptPagesFolder>,
}

impl UpdateParts {
    fn new<P: Platform>(
        real: &Real,
        live: &Live,
        platform: &Arc<P>,
        databases: &Databases,
        database: Arc<LiveMachine>,
        mounted: &Mounted,
    ) -> Self {
        let runner = live.runner.clone();
        let one_pause = OnePause::default();
        let size = live.fleet.settings().database;
        let copier = Arc::new(Copier::new(copy::Parts {
            runner: runner.clone(),
            ledger: live.ledger.clone(),
            release: live.store.clone(),
            pages: mounted.gate.clone(),
            points: platform.clone(),
            database: database.clone(),
            fleet: live.fleet.clone(),
            connections: live.store.clone(),
            schools: databases::schools(platform, databases, &real.database_image, size),
            limit: Arc::new(Limit(FOR_A_COPY)),
            one_pause: one_pause.clone(),
        }));
        Self {
            runner,
            one_pause,
            database,
            copier,
            kept: live.kept.clone(),
        }
    }

    /// The whole update. No update can begin while one of its sides is missing.
    fn connect(
        &self,
        live: &Live,
        points: Arc<dyn Points>,
        mounted: &Mounted,
    ) -> Result<Arc<Updates>, WiringError> {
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
        let checks = CheckRunner::new(mounted.observations.clone());
        let checks = checks.map_err(|error| not_connected("the check runner")(&error))?;
        let missing = Arc::new(NotBuilt);
        Ok(Arc::new(Updates::new(run::Parts {
            ledger: live.ledger.clone(),
            live: live.store.clone(),
            release: live.store.clone(),
            fleet: live.fleet.clone(),
            releases: missing.clone(),
            build: missing.clone(),
            checks: Arc::new(checks),
            four_way: missing.clone(),
            records: missing.clone(),
            old_with_new: missing,
            kept: self.kept.clone(),
            copier: self.copier.clone(),
            switcher: Arc::new(switcher),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
            // The owner's list comes with the recorder, which needs it too. Until then no page has a name.
            known_pages: BTreeSet::new(),
        })))
    }
}

async fn connect_live(database: &LiveMachine, connections: &Postgres) -> Result<(), WiringError> {
    let failed = not_connected("the live database (`first-database` makes it)");
    let machine = database.machine().await.map_err(|error| failed(&error))?;
    let connected = Connections::connect(connections, &World::Live, &machine).await;
    connected.map_err(|error| failed(&error))
}

/// How long people wait at most, for a copy and for the point of a switch (spec 05).
struct Limit(Duration);

const FOR_A_COPY: Duration = Duration::from_secs(5);
const FOR_A_SWITCH: Duration = Duration::from_secs(8);

impl PauseLimit for Limit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(sleep(self.0))
    }
}

/// Makes the live database, once, for the command `first-database`.
pub async fn first_database<P: Platform>(
    real: &Real,
    platform: Arc<P>,
    streams: Arc<dyn Streams>,
) -> Result<MachineId, WiringError> {
    let ledger = open_ledger(&real.ledger_file).await?;
    let databases = Databases {
        streams,
        password: real.database_password.clone(),
    };
    let size = machines::Settings::default().database;
    let parts = FirstParts {
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        schools: databases::schools(&platform, &databases, &real.database_image, size),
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

async fn open_ledger(file: &Path) -> Result<Arc<SqliteLedger>, WiringError> {
    let ledger = SqliteLedger::open(file).await;
    let ledger = ledger.map_err(|error| not_connected("the ledger")(&error))?;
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

    pub fn ports(&self) -> Ports {
        Ports {
            live: self.store.clone(),
            release: self.store.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            workspace: self.workspace.clone(),
            dialer: self.dialer.clone(),
            kept: self.kept.clone(),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
            runner: self.runner.clone(),
            // The settings of a profile have no AI yet.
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
            let school = copier.school(&live, &id).await;
            let school = school.map_err(|error| not_made(&error))?;
            let base = fleet.build_base(&live, &ours, &school).await;
            base.map(|_| ()).map_err(|error| not_made(&error))
        }
    }
}
