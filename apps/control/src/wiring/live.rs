//! The real side of every port. No fake gets in here: what cannot be connected or is not built yet
//! ends the start with its name.

use super::system::{SystemClock, SystemIds};
use super::tidying::Tidying;
use super::{Parts, Ports, WiringError, installation, mount, random};
use crate::router;
use crate::shell::settings::{self, Real};
use std::fmt::Display;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use yours_adapter_postgres::v1::Postgres;
use yours_adapter_sqlite::SqliteLedger;
use yours_adapter_virtax::{App, Virtax};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::NoHook;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::platform::{Capacity, Disks, Machines, Networks, Points};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_fleet::machines::{self, MachineFleet};
use yours_fleet::recover::Recovery;
use yours_updates::copy::{LiveMachine, MachineParts};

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
    pub dialer: Arc<dyn Dialer>,
}

fn not_connected(part: &'static str) -> impl Fn(&dyn Display) -> WiringError {
    move |why| WiringError::NotConnected {
        part,
        why: why.to_string(),
    }
}

pub(super) async fn connect(real: &Real, router: router::Settings) -> Result<Parts, WiringError> {
    let store = database(&real.database_url).await?;
    let virtax = Arc::new(virtax(&marked(real).await?).await?);
    let settings = machines::Settings::default();
    let live = Live::new(store, &real.ledger_file, virtax.clone(), settings).await?;
    is_complete(real, live.ledger.as_ref(), live.store.as_ref()).await?;
    let mut mounted = mount(live.ports(), router, random()?).await;
    let database = LiveMachine::new(MachineParts {
        ledger: live.ledger.clone(),
        machines: virtax.clone(),
        points: virtax.clone(),
        networks: virtax.clone(),
        disks: virtax,
        connections: live.store.clone(),
        clock: Arc::new(SystemClock),
    });
    let recovery = Recovery::new((*live.fleet).clone(), Arc::new(database));
    mounted.work.push(Arc::new(Tidying(recovery)));
    Ok(Parts {
        access: mounted.access,
        sites: mounted.sites,
        work: mounted.work,
        doorman_key: real.doorman_key.clone(),
    })
}

/// The settings of virtax, with the mark of this ledger. Every program that makes something on virtax and
/// writes it into this ledger has to begin with this.
pub async fn marked(real: &Real) -> Result<settings::Virtax, WiringError> {
    let ledger = open_ledger(&real.ledger_file).await?;
    let mark = installation::mark(&real.virtax.mark, &ledger, &SystemIds).await;
    Ok(settings::Virtax {
        mark: mark.map_err(|error| not_connected("the ledger")(&error))?,
        ..real.virtax.clone()
    })
}

async fn open_ledger(file: &Path) -> Result<SqliteLedger, WiringError> {
    let ledger = SqliteLedger::open(file).await;
    ledger.map_err(|error| not_connected("the ledger")(&error))
}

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

impl Live {
    pub async fn new<P: Platform>(
        store: Arc<Postgres>,
        ledger_file: &Path,
        platform: Arc<P>,
        settings: machines::Settings,
    ) -> Result<Self, WiringError> {
        let ledger = Arc::new(open_ledger(ledger_file).await?);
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
            ledger,
            fleet: Arc::new(MachineFleet::new(outside, settings)),
            dialer: platform,
        })
    }

    pub fn ports(&self) -> Ports {
        Ports {
            live: self.store.clone(),
            release: self.store.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            dialer: self.dialer.clone(),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
        }
    }
}

fn app(image: &ImageRef) -> AppSource {
    AppSource::Image {
        reference: image.clone(),
    }
}

/// The base of the live release has to be there before anybody comes: from a new image, its first
/// disk takes minutes. Whoever builds one of the missing pieces connects it here.
pub async fn is_complete(
    real: &Real,
    ledger: &dyn Ledger,
    release: &dyn ReleaseState,
) -> Result<(), WiringError> {
    let failed = not_connected("the live release (`load-school` fills an empty database)");
    let live = release.live(&World::Live).await;
    let live = live.map_err(|error| failed(&error))?.release;
    let base = ledger.base(&live).await;
    let base = base.map_err(|error| not_connected("the ledger")(&error))?;
    let mut missing = Vec::new();
    match base {
        Some(base) if live == real.release && base.app != app(&real.app_image) => {
            return Err(WiringError::OtherApp { release: live });
        }
        Some(_) => {}
        None => missing.push(format!(
            "the base of {live}, which needs the test school of a `SchoolMaker` (#40)"
        )),
    }
    missing.push("our pages: sign-in and the frame around the app (#35)".to_owned());
    Err(WiringError::Missing { what: missing })
}
