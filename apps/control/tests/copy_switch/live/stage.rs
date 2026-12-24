//! The real parts of `control`, put together for an update, with a stop at any moment.

use crate::savers::now;
use control::shell::settings::Real;
use control::wiring::databases::{self, Databases};
use control::wiring::live::{self, Live};
use control::wiring::system::SystemClock;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::sleep;
use yours_adapter_postgres::v1::Postgres;
use yours_adapter_virtax::Virtax;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId};
use yours_core::operation::{Go, Hook, Moment, Runner, When};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{Gate, LiveRelease, ReleaseState, StoreError, Switch, SwitchError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{PlatformError, Points, Seen, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::ports::updates::{OpenYeses, YesNotWritten};
use yours_core::serves::{Serves, World};
use yours_fleet::machines;
use yours_updates::copy::{self, Copier, LiveMachine, MachineParts, PauseLimit, SchoolMaker};
use yours_updates::pause::OnePause;

/// The one database change that is invented here. It puts something into each row, as a real one may.
pub const INVENTED: &str = "invented-change";
const CHANGE: &str =
    "ALTER TABLE messages ADD COLUMN invented text; UPDATE messages SET invented = upper(text);";

pub struct Stage {
    pub live: Live,
    pub virtax: Arc<Virtax>,
    pub database: Arc<LiveMachine>,
    pub runner: Arc<Runner>,
    pub one_pause: OnePause,
    pub stops: Arc<Stops>,
    pub schools: Arc<dyn SchoolMaker>,
}

impl Stage {
    /// The same machines, ledger and database as `control` has with this profile.
    pub async fn open(real: &Real) -> Self {
        let marked = live::marked(real).await.unwrap();
        let virtax = Arc::new(live::virtax(&marked).await.unwrap());
        let databases = Databases {
            streams: virtax.clone(),
            password: real.database_password.clone(),
        };
        let store = Arc::new(Postgres::on_machines(Arc::new(databases.clone())));
        let settings = machines::Settings::default();
        let live = Live::new(store, &real.ledger_file, virtax.clone(), settings).await;
        let live = live.unwrap();
        let database = Arc::new(LiveMachine::new(MachineParts {
            ledger: live.ledger.clone(),
            machines: virtax.clone(),
            points: virtax.clone(),
            networks: virtax.clone(),
            disks: virtax.clone(),
            connections: live.store.clone(),
            clock: Arc::new(SystemClock),
        }));
        let machine = database.machine().await.unwrap();
        let connected = Connections::connect(&*live.store, &World::Live, &machine).await;
        connected.unwrap();
        let stops = Arc::new(Stops::default());
        let (size, image) = (settings.database, &real.database_image);
        Self {
            runner: Arc::new(Runner::new(live.ledger.clone(), stops.clone())),
            live,
            database,
            one_pause: OnePause::default(),
            stops,
            schools: databases::schools(&virtax, &databases, image, size),
            virtax,
        }
    }

    /// `points` is virtax, or something in front of it. `pages` is the gate of the router that people use.
    pub fn copier(&self, points: Arc<dyn Points>, pages: Arc<dyn PageGate>) -> Copier {
        Copier::new(copy::Parts {
            runner: self.runner.clone(),
            ledger: self.live.ledger.clone(),
            release: self.live.store.clone(),
            pages,
            points,
            database: self.database.clone(),
            fleet: self.live.fleet.clone(),
            connections: self.live.store.clone(),
            schools: self.schools.clone(),
            limit: Arc::new(Limit(5)),
            one_pause: self.one_pause.clone(),
        })
    }

    pub async fn release(&self) -> ReleaseId {
        self.live.store.live(&World::Live).await.unwrap().release
    }

    /// The machine of the main app. It runs from then on.
    pub async fn app(&self) -> MachineId {
        let release = self.release().await;
        let serves = Serves::Everyone { release };
        for _ in 0..6 {
            if let Ok(lease) = self.live.fleet.lease(&World::Live, &serves).await {
                let machine = lease.machine().clone();
                lease.finish();
                return machine;
            }
        }
        panic!("the main app does not start")
    }

    /// The fleet wants a point of a test school with every release. Nobody opens one here, so a point
    /// of the app stands in. The database of a later release needs W2-8.
    pub async fn makes_bases(&self, names: &[&str]) {
        let app = self.app().await;
        let reference = ImageRef::new(std::env::var("VX_NEXT_APP").unwrap()).unwrap();
        for name in names {
            let tag = Tag {
                operation: OperationId::new(format!("school-of-{name}")).unwrap(),
                step: 0,
            };
            let school = self.virtax.capture(&app, &tag).await.unwrap();
            self.virtax.ready(&school).await.unwrap();
            let source = AppSource::Image {
                reference: reference.clone(),
            };
            let release = ReleaseId::new(*name).unwrap();
            let base = self.live.fleet.build_base(&release, &source, &school);
            base.await.unwrap();
        }
    }
}

/// So many seconds. As in `control` (spec 05): 5 for a copy, and 8 for the point of a switch.
pub struct Limit(pub u64);

impl PauseLimit for Limit {
    fn over(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(sleep(Duration::from_secs(self.0)))
    }
}

/// What happens at a step of an update besides the step.
#[derive(Default)]
pub struct Stops {
    /// Where the program stands still, until somebody kills it.
    pub stands: Mutex<Option<(&'static str, When)>>,
    /// The file of the people who save. While a switch keeps them out, they send quickly (`savers.rs`), and
    /// `FILE.stopped` has a moment (ms) at which no save could get in, so the script can look for one that waited.
    pub saves: Mutex<Option<String>>,
}

impl Stops {
    fn tells_the_people(&self, moment: &Moment<'_>) {
        let Some(file) = &*self.saves.lock().unwrap() else {
            return;
        };
        match (moment.step, moment.when) {
            ("hold pages", When::Acted) => std::fs::write(format!("{file}.quick"), "").unwrap(),
            ("change the database", When::Started) => {
                std::fs::write(format!("{file}.stopped"), format!("{}\n", now())).unwrap();
            }
            _ => {}
        }
    }
}

impl Hook for Stops {
    fn at(&self, moment: &Moment<'_>) -> Go {
        self.tells_the_people(moment);
        if *self.stands.lock().unwrap() == Some((moment.step, moment.when)) {
            println!("stands still at {} {:?}", moment.step, moment.when);
            loop {
                std::thread::park();
            }
        }
        Go::On
    }
}

/// virtax, whose points take longer to be ready.
pub struct Slow(pub Arc<Virtax>);

impl Points for Slow {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        self.0.capture(machine, tag)
    }

    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            sleep(Duration::from_secs(20)).await;
            self.0.ready(point).await
        })
    }

    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, yours_core::ids::DiskId, PlatformError> {
        self.0.copy_boot_disk(point, tag)
    }

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Points::remove(&*self.0, point)
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        Points::list(&*self.0, which)
    }
}

/// The live database, with the invented change. The adapter runs only changes that are compiled in, and
/// the one of the next release is not built yet. Everything else goes to the adapter.
pub struct Changes {
    pub store: Arc<Postgres>,
    pub database: Arc<LiveMachine>,
}

impl Changes {
    async fn invented(&self) -> Result<(), StoreError> {
        let failed = |why: String| StoreError::Failed { why };
        let machine = self.database.machine().await;
        let machine = machine.map_err(|error| failed(error.to_string()))?;
        let psql = format!("psql -qv ON_ERROR_STOP=1 -c '{CHANGE}'");
        let mut vx = Command::new("vx");
        vx.args(["machine", "exec", machine.as_str(), "--no-terminal"]);
        vx.args(["--timeout", "10s", "--", "su", "postgres", "-c", &psql]);
        let done = vx.stdin(Stdio::null()).output().await;
        let done = done.map_err(|error| failed(error.to_string()))?;
        if done.status.success() {
            return Ok(());
        }
        Err(failed(String::from_utf8_lossy(&done.stderr).into_owned()))
    }
}

impl ReleaseState for Changes {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        self.store.live(world)
    }

    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        self.store.gate(world)
    }

    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        self.store.close_gate(world)
    }

    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        self.store.open_gate(world)
    }

    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            for one in migrations {
                if one.id.as_str() == INVENTED {
                    self.invented().await?;
                } else {
                    self.store.migrate(world, std::slice::from_ref(one)).await?;
                }
            }
            Ok(())
        })
    }

    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        self.store.switch(world, switch)
    }
}

/// Nobody here has a version, so no yes can be waiting.
pub struct NobodySaidYes;

impl OpenYeses for NobodySaidYes {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        Box::pin(async { Ok(()) })
    }
}

/// The base of the release that is live, for the app of a test world.
pub async fn base(stage: &Stage) -> PointId {
    let release = stage.release().await;
    let base = stage.live.ledger.base(&release).await.unwrap();
    base.unwrap().point
}
