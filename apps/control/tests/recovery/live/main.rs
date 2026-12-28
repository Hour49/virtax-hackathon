//! The parts of `live.sh`, one for each process. It ends some of them with `kill -9`, so nothing is kept
//! but virtax and the ledger.
//!
//!     recovery-live marks           the mark of our ledger, and of a neighbour with the same settings
//!     recovery-live set-up          a live database, a release, a version and a fork
//!     recovery-live neighbour       something with the neighbour's mark
//!     recovery-live WORK            stops in the middle of it, says so and waits to be killed
//!     recovery-live pass            one pass of a new start
//!     recovery-live known           every ID that the ledger names
#![allow(clippy::unwrap_used, clippy::panic)]

use control::shell::settings::{Real, Virtax};
use control::wiring::live;
use control::wiring::system::{SystemClock, SystemIds};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use yours_adapter_postgres::v1::Postgres;
use yours_adapter_sqlite::SqliteLedger;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{DiskId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Go, Hook, Moment, When};
use yours_core::ports::fleet::{Fleet, NewBuild, Retire};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{
    Disks, Machines, Networks, PlatformError, Points, Seen, Tag, Which,
};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_fleet::machines::{MachineFleet, Outside, Settings};
use yours_fleet::recover::Recovery;
use yours_testkit::build::{built, epoch, file, operation, person, release, version};
use yours_updates::copy::{LiveMachine, MachineParts};

type Platform = yours_adapter_virtax::Virtax;

/// Any page that the app can load.
const PAGE: &str = include_str!("../../../../../guests/hostile/minimal/pages/hostile.php");

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: start this with live.sh"))
}

/// Says that it is there, and waits for `kill -9`.
fn is_there() -> ! {
    println!("stopped");
    std::io::stdout().flush().unwrap();
    loop {
        std::thread::park();
    }
}

/// Stops when virtax has done this step and the ledger does not know it. The empty name is no step.
struct StopsAfter(&'static str);

impl Hook for StopsAfter {
    fn at(&self, moment: &Moment<'_>) -> Go {
        if moment.step == self.0 && moment.when == When::Acted {
            is_there();
        }
        Go::On
    }
}

/// Stops before the first disk of a removal goes. Its machine is gone by then.
struct NoDiskGoes(Arc<Platform>);

impl Disks for NoDiskGoes {
    fn create<'a>(&'a self, bytes: u64, tag: &'a Tag) -> Answer<'a, DiskId, PlatformError> {
        Disks::create(&*self.0, bytes, tag)
    }
    fn remove<'a>(&'a self, _: &'a DiskId) -> Answer<'a, (), PlatformError> {
        is_there()
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<DiskId>>, PlatformError> {
        Disks::list(&*self.0, which)
    }
}

fn real(ledger: &str) -> Real {
    Real {
        package: Vec::new(),
        ledger_file: PathBuf::from(setting("RECOVERY_FOLDER")).join(ledger),
        doorman_key: Secret::new(String::new()),
        database_password: Secret::new(String::new()),
        database_image: ImageRef::new(setting("RECOVERY_IMAGE")).unwrap(),
        virtax: Virtax {
            api: setting("VIRTAX_API"),
            key: Secret::new(setting("VIRTAX_API_KEY")),
            mark: setting("RECOVERY_NAME"),
            long: Duration::from_secs(120),
        },
        release: release("release-1"),
        app_image: ImageRef::new(setting("RECOVERY_IMAGE")).unwrap(),
        releases: PathBuf::new(),
        ai: None,
    }
}

struct Program {
    platform: Arc<Platform>,
    ledger: Arc<SqliteLedger>,
    fleet: MachineFleet,
    image: ImageRef,
}

impl Program {
    async fn new(work: &str) -> Self {
        let real = real("ours");
        let virtax = live::marked(&real).await.unwrap();
        let platform = Arc::new(live::virtax(&virtax).await.unwrap());
        let ledger = Arc::new(SqliteLedger::open(&real.ledger_file).await.unwrap());
        let stops = StopsAfter(match work {
            "fork" => "machine",
            "publish" => "point",
            _ => "",
        });
        let disks: Arc<dyn Disks> = match work {
            "removal" => Arc::new(NoDiskGoes(platform.clone())),
            _ => platform.clone(),
        };
        let outside = Outside {
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks,
            capacity: platform.clone(),
            dialer: platform.clone(),
            workspace: platform.clone(),
            ledger: ledger.clone(),
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
            hook: Arc::new(stops),
        };
        let settings = Settings {
            answer_within: Duration::from_secs(60),
            ..Settings::default()
        };
        Self {
            platform,
            ledger,
            fleet: MachineFleet::new(outside, settings),
            image: real.app_image,
        }
    }

    /// A machine that the fleet did not make, and a point of it.
    async fn machine(&self, id: &str) -> (MachineRecord, PointId) {
        let platform = self.platform.as_ref();
        let tag = |step| Tag {
            operation: operation(id),
            step,
        };
        let network = Networks::create(platform, &tag(0)).await.unwrap();
        let size = Settings::default().app;
        let made = Machines::create(platform, &self.image, size, &network, &tag(1)).await;
        let machine = made.unwrap();
        platform.arrived(&machine).await.unwrap();
        let point = platform.capture(&machine, &tag(2)).await.unwrap();
        platform.ready(&point).await.unwrap();
        let disks = Disks::list(platform, &Which::MadeBy(tag(1))).await.unwrap();
        let row = MachineRecord {
            id: machine,
            world: World::Live,
            purpose: Purpose::Database,
            state: MachineState::Running,
            operation: operation(id),
            disk: disks.into_iter().next().unwrap().id,
            network,
            last_used: SystemClock.now(),
            sleeps: 0,
        };
        (row, point)
    }

    /// Nobody clears up after the school: its operation is not in the ledger, as if that was lost.
    async fn set_up(&self) {
        let (database, _) = self.machine("the-live-database").await;
        self.ledger.save_machine(&database).await.unwrap();
        let (_, school) = self.machine("the-school").await;
        let app = AppSource::Image {
            reference: self.image.clone(),
        };
        let release = release("release-1");
        let base = self.fleet.build_base(&release, &app, &school).await;
        base.unwrap();
        let mut steps = built("steps");
        steps.build.as_mut().unwrap().clean_point = self.publish("steps").await;
        self.ledger.save_version(&steps).await.unwrap();
        self.lease("pupil-1").await;
    }

    async fn publish(&self, id: &str) -> PointId {
        let base = self.ledger.base(&release("release-1")).await.unwrap();
        let build = NewBuild {
            version: version(id),
            parent: base.unwrap().point,
            files: vec![file("pages/hostile.php", PAGE)],
        };
        self.fleet.publish(&build).await.unwrap()
    }

    async fn lease(&self, name: &str) {
        let serves = Serves::Private {
            version: version("steps"),
            person: person(name),
            epoch: epoch(2),
        };
        drop(self.fleet.lease(&World::Live, &serves).await.unwrap());
    }

    /// As in `control`.
    async fn pass(&self) {
        let nothing: Vec<(World, Secret<String>)> = vec![];
        let live = LiveMachine::new(MachineParts {
            ledger: self.ledger.clone(),
            machines: self.platform.clone(),
            points: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            connections: Arc::new(Postgres::connect(nothing).await.unwrap()),
            clock: Arc::new(SystemClock),
        });
        let recovery = Recovery::new(self.fleet.clone(), Arc::new(live));
        let since = std::time::Instant::now();
        let pass = recovery.pass().await;
        let took = since.elapsed().as_millis();
        eprintln!("        one pass, {took} ms: removed {:?}", pass.removed);
        eprintln!("        kept {:?}", pass.kept);
        assert_eq!(pass.not_done, []);
        assert_eq!((pass.lost_machines, pass.lost_points), (vec![], vec![]));
        assert_eq!(self.ledger.open_operations().await.unwrap(), []);
    }

    async fn known(&self) {
        for row in self.ledger.machines().await.unwrap() {
            if row.state != MachineState::Gone {
                println!("{}\n{}\n{}", row.id, row.disk, row.network);
            }
        }
        for base in self.ledger.bases().await.unwrap() {
            println!("{}\n{}", base.point, base.school);
        }
        for version in self.ledger.versions().await.unwrap() {
            if let Some(build) = version.build {
                println!("{}", build.clean_point);
            }
        }
    }
}

async fn marks() {
    for ledger in ["ours", "neighbour"] {
        println!("{}", live::marked(&real(ledger)).await.unwrap().mark);
    }
}

/// It would be left over, if it was ours.
async fn neighbour() {
    let virtax = live::marked(&real("neighbour")).await.unwrap();
    let platform = live::virtax(&virtax).await.unwrap();
    let tag = |step| Tag {
        operation: operation("the-neighbour"),
        step,
    };
    Networks::create(&platform, &tag(0)).await.unwrap();
    Disks::create(&platform, 1 << 30, &tag(1)).await.unwrap();
}

#[tokio::main]
async fn main() {
    let work = std::env::args().nth(1).unwrap_or_default();
    match work.as_str() {
        "marks" => return marks().await,
        "neighbour" => return neighbour().await,
        _ => {}
    }
    let program = Program::new(&work).await;
    match work.as_str() {
        "set-up" => program.set_up().await,
        "pass" => program.pass().await,
        "known" => program.known().await,
        "fork" => program.lease("pupil-2").await,
        // The second one ends before anybody saves the version.
        "publish" | "publish-unsaved" => {
            program.publish("child").await;
            is_there();
        }
        "removal" => {
            let gone = Retire::Version(version("steps"));
            program.fleet.retire(&gone).await.unwrap();
        }
        other => panic!("no such part: {other:?}"),
    }
}
