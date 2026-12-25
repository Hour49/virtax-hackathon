//! For the tests of both halves of a wish: versions that a wish can be built on, and their machines. Whoever made a
//! version decides what its machine says about its files, so here each of them can lie.

use crate::change::{apply, parse};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::AppSource;
use yours_core::ids::{BuildHash, Hash, MachineId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{CommandResult, Limits, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::PlatformError;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{Build, BuiltOn, VersionRecord};
use yours_testkit::build::{built, file, release, version};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;

/// Takes something away from the row of a version.
type Goes = fn(&mut VersionRecord);

/// What can be missing of a version that a wish on `release-1` or `release-2` stands on.
pub const GONE: [(&str, Goes); 2] = [
    ("it has no build", |row| row.build = None),
    ("its build is for another release", |row| {
        row.build.as_mut().unwrap().release = release("release-0");
    }),
];

type Breaks = fn(&mut Build);

/// What can be wrong with a build, so that it does not make the files that it names. No honest one is like that, and it
/// stays so. No reason may repeat the line in the second one: it is somebody's code.
pub const WRONG: [(&str, Breaks); 2] = [
    ("a file has other bytes", |build| {
        *build.files.values_mut().next().unwrap() = Hash::of(b"other bytes");
    }),
    ("a block does not fit", |build| {
        let block =
            "FILE pages/home.php\nSEARCH\n$secret = 'a line of the change';\nREPLACE\nEND\n";
        build.change = parse(&format!("CHANGE 1\n{block}DONE\n")).unwrap();
    }),
];

/// The fake fleet and what is in its machines, with a look at who is asked for files.
pub struct Machines {
    fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    ledger: FakeLedger,
    they_lie: AtomicBool,
    /// The clean point that each machine was started from.
    started: Mutex<BTreeMap<MachineId, PointId>>,
    /// The clean point of each machine that was asked for its files, in this order. `None`: it was no fresh one, so
    /// people can have used it.
    asked: Mutex<Vec<Option<PointId>>>,
    /// How the next machines from these clean points start.
    starts: Mutex<BTreeMap<PointId, VecDeque<Start>>>,
    /// The clean point of each app machine that somebody wanted.
    wanted: Mutex<Vec<PointId>>,
    worlds: Mutex<Vec<Made>>,
    published: Mutex<Vec<NewBuild>>,
}

/// A test world as it was made.
#[derive(Debug, Clone)]
pub struct Made {
    /// The clean point that its app was started from.
    pub from: PointId,
    pub app: MachineId,
    /// What was written into its app, one list for each call.
    pub written: Vec<Vec<SourceFile>>,
}

fn sorted(mut files: Vec<SourceFile>) -> Vec<SourceFile> {
    files.sort_by(|one, other| one.path.cmp(&other.path));
    files
}

/// `Ok`: as always.
type Start = Result<(), FleetError>;

impl Machines {
    pub fn new(
        fleet: &Arc<FakeFleet>,
        platform: &Arc<FakePlatform>,
        ledger: &FakeLedger,
    ) -> Arc<Self> {
        Arc::new(Self {
            fleet: fleet.clone(),
            platform: platform.clone(),
            // The same rows without the planned failures: those are for the program.
            ledger: ledger.open_again(),
            they_lie: AtomicBool::new(false),
            started: Mutex::default(),
            asked: Mutex::default(),
            starts: Mutex::default(),
            wanted: Mutex::default(),
            worlds: Mutex::default(),
            published: Mutex::default(),
        })
    }

    /// A version as an accepted wish leaves it: its change makes the files that its build names, and its clean point has
    /// them.
    pub fn add_version(
        &self,
        id: &str,
        parent: AppVersion,
        for_release: &str,
        change: &str,
    ) -> VersionRecord {
        run(async {
            let (from, on) = match &parent {
                AppVersion::Main => {
                    let base = self.ledger.base(&release(for_release)).await;
                    let base = base.unwrap().unwrap();
                    (base.point, BuiltOn::Release(base.release))
                }
                AppVersion::Wish(parent) => {
                    let row = self.ledger.version(parent).await;
                    let build = row.unwrap().unwrap().build.unwrap();
                    (build.clean_point, BuiltOn::Version(build.hash))
                }
            };
            let lease = self.fleet.workspace(&from).await.unwrap();
            let app = self.platform.read_all(lease.machine()).await.unwrap();
            lease.finish();
            let change = parse(change).unwrap();
            let made = apply(&app, change.as_slice()).unwrap();
            let files = made.iter();
            let files = files.map(|file| (file.path.clone(), Hash::of(&file.content)));
            let files = files.collect();
            let new = NewBuild {
                version: version(id),
                parent: from,
                files: made,
            };
            let row = built(id);
            let build = row.build.unwrap();
            let build = Build {
                hash: BuildHash::of(&on, &files, &build.check).unwrap(),
                release: release(for_release),
                change,
                files,
                clean_point: self.fleet.publish(&new).await.unwrap(),
                ..build
            };
            let row = VersionRecord {
                parent,
                build: Some(build),
                ..row
            };
            self.ledger.save_version(&row).await.unwrap();
            row
        })
    }

    /// From now on the ledger says something else about this version.
    pub fn change_version(&self, id: &str, change: impl FnOnce(&mut VersionRecord)) {
        let row = run(self.ledger.version(&version(id)));
        let mut row = row.unwrap().unwrap();
        change(&mut row);
        run(self.ledger.save_version(&row)).unwrap();
    }

    /// From now on every machine lies that can: each but a fresh one from the clean point of a main app. It says that all
    /// files have a line more, and that there is one more file, and it never says the same twice.
    pub fn lie(&self, they_do: bool) {
        self.they_lie.store(they_do, Ordering::Relaxed);
    }

    /// The clean points whose fresh machines were asked for files, in this order.
    pub fn asked_for_files(&self) -> Vec<PointId> {
        let asked = self.asked.lock().unwrap().clone().into_iter();
        let fresh =
            asked.map(|point| point.expect("a machine was asked that people can have used"));
        fresh.collect()
    }

    /// How the next app machines from this clean point start, one after the other. After them, each one starts.
    pub fn next_starts(&self, from: &PointId, next: impl IntoIterator<Item = Start>) {
        let mut starts = self.starts.lock().unwrap();
        starts.entry(from.clone()).or_default().extend(next);
    }

    /// How many of those nobody has wanted yet.
    pub fn starts_left(&self) -> usize {
        let starts = self.starts.lock().unwrap();
        starts.values().map(VecDeque::len).sum()
    }

    /// How many app machines somebody wanted from this clean point, whether they started or not.
    pub fn wanted(&self, from: &PointId) -> usize {
        let wanted = self.wanted.lock().unwrap();
        wanted.iter().filter(|point| *point == from).count()
    }

    /// Every test world so far, also those that are gone, in this order. Files are in the order of their paths.
    pub fn worlds(&self) -> Vec<Made> {
        self.worlds.lock().unwrap().clone()
    }

    /// What the fleet was asked to publish so far, in this order. Files are in the order of their paths.
    pub fn published(&self) -> Vec<NewBuild> {
        self.published.lock().unwrap().clone()
    }

    fn start(&self, from: &PointId) -> Start {
        self.wanted.lock().unwrap().push(from.clone());
        let mut starts = self.starts.lock().unwrap();
        let next = starts.get_mut(from).and_then(VecDeque::pop_front);
        next.unwrap_or(Ok(()))
    }

    async fn is_a_main_app(&self, point: Option<&PointId>) -> bool {
        let bases = self.ledger.bases().await.unwrap();
        bases.iter().any(|base| Some(&base.point) == point)
    }
}

impl Workspace for Machines {
    fn read_all<'a>(
        &'a self,
        machine: &'a MachineId,
    ) -> Answer<'a, Vec<SourceFile>, PlatformError> {
        Box::pin(async move {
            let from = self.started.lock().unwrap().get(machine).cloned();
            let number = {
                let mut asked = self.asked.lock().unwrap();
                asked.push(from.clone());
                asked.len()
            };
            let mut files = self.platform.read_all(machine).await?;
            if self.they_lie.load(Ordering::Relaxed) && !self.is_a_main_app(from.as_ref()).await {
                let line = format!("HOSTILE {number}\n");
                for file in &mut files {
                    file.content.extend(line.as_bytes());
                }
                files.push(file("pages/hostile.php", &line));
            }
            Ok(files)
        })
    }

    fn write<'a>(
        &'a self,
        machine: &'a MachineId,
        files: &'a [SourceFile],
    ) -> Answer<'a, (), PlatformError> {
        for world in self.worlds.lock().unwrap().iter_mut() {
            if world.app == *machine {
                world.written.push(sorted(files.to_vec()));
            }
        }
        self.platform.write(machine, files)
    }

    fn remove<'a>(
        &'a self,
        machine: &'a MachineId,
        file: &'a FilePath,
    ) -> Answer<'a, (), PlatformError> {
        Workspace::remove(&*self.platform, machine, file)
    }

    fn run<'a>(
        &'a self,
        machine: &'a MachineId,
        command: &'a [String],
        limits: Limits,
    ) -> Answer<'a, CommandResult, PlatformError> {
        self.platform.run(machine, command, limits)
    }
}

impl Fleet for Machines {
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(async move {
            self.start(from)?;
            let lease = self.fleet.workspace(from).await?;
            let machine = lease.machine().clone();
            self.started.lock().unwrap().insert(machine, from.clone());
            Ok(lease)
        })
    }

    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.fleet.build_base(release, app, school)
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(async move {
            let files = sorted(build.files.clone());
            self.published.lock().unwrap().push(NewBuild {
                files,
                ..build.clone()
            });
            self.start(&build.parent)?;
            self.fleet.publish(build).await
        })
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.fleet.lease(world, serves)
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        Box::pin(async move {
            self.start(&copy.app)?;
            let world = self.fleet.copy_world(copy).await?;
            self.worlds.lock().unwrap().push(Made {
                from: copy.app.clone(),
                app: world.app.clone(),
                written: vec![],
            });
            Ok(world)
        })
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.fleet.free_room()
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        self.fleet.retire(what)
    }
}
