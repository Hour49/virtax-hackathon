//! What a try talks to: the fakes, with what a test breaks in them, and with a place around every call where
//! the program can end.

use crate::apply::Files;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::AppSource;
use yours_core::ids::{MachineId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{CommandResult, Limits, Workspace};
use yours_core::ports::platform::PlatformError;
use yours_core::ports::versions::{Rebuild, RebuildError, RebuildOrder, Rebuilt};
use yours_core::serves::{Serves, World};
use yours_testkit::answers::FakeRebuild;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;

/// What a try can start a machine from. A wish on the main app has that one as its parent, so two of these names
/// are the same clean point then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// The main app of the old release.
    OldMain,
    /// What the wish was built on.
    OldParent,
    WithWish,
    /// The main app of the new release.
    NewMain,
    /// What it has to be on now.
    NewParent,
}

/// Who says something untrue about the files in its machine.
#[derive(Debug, Clone, Default)]
pub enum Lies {
    #[default]
    Nobody,
    /// Everybody who can: each machine but a fresh one from the clean point of a main app. It says that every file
    /// has a line more, and that there is one more file.
    Everybody,
    /// This wish. It says that it has these files, and no other ones.
    One(App, Files),
}

/// What nobody has written, and a machine says that it is there.
pub const HOSTILE: &str = "HOSTILE\n";

/// What goes wrong, each time until the test repairs it. It names the app and not the number of the call, so
/// a try may read the apps in any order.
#[derive(Debug, Clone, Default)]
pub struct Broken {
    /// No machine starts from the clean point of this app, also not the one that a new version is published from.
    pub start: Option<(App, FleetError)>,
    /// Its machine runs, and does not give its files.
    pub files: Option<(App, PlatformError)>,
    /// The question went out, and this came back.
    pub answer: Option<RebuildError>,
    /// The clean point is made all the same: whoever gets an error can't know.
    pub publish: Option<FleetError>,
    /// Nothing is removed.
    pub retire: Option<FleetError>,
}

pub struct Outside {
    pub fleet: Arc<FakeFleet>,
    pub platform: Arc<FakePlatform>,
    pub rebuild: Arc<FakeRebuild>,
    pub points: Vec<(PointId, App)>,
    pub places: Places,
    pub broken: Mutex<Broken>,
    pub lies: Mutex<Lies>,
    /// The clean point that each machine was started from.
    pub started: Mutex<BTreeMap<MachineId, PointId>>,
    /// The clean point of each machine that was asked for its files, in this order. `None`: it was no fresh one, so
    /// people can have used it.
    pub asked_for_files: Mutex<Vec<Option<PointId>>>,
    /// What the fleet was asked to publish.
    pub published: Mutex<Vec<NewBuild>>,
}

impl Outside {
    /// The same fakes, for a program that starts again.
    pub fn restarted(&self) -> Self {
        Self {
            fleet: self.fleet.clone(),
            platform: self.platform.clone(),
            rebuild: self.rebuild.clone(),
            points: self.points.clone(),
            places: Places::default(),
            broken: Mutex::default(),
            lies: Mutex::default(),
            started: Mutex::default(),
            asked_for_files: Mutex::default(),
            published: Mutex::default(),
        }
    }

    fn broken(&self) -> Broken {
        self.broken.lock().unwrap().clone()
    }

    fn is(&self, point: &PointId, app: App) -> bool {
        self.points.contains(&(point.clone(), app))
    }

    fn does_not_start(&self, from: &PointId) -> Option<FleetError> {
        let (app, error) = self.broken().start?;
        self.is(from, app).then_some(error)
    }

    /// What this machine says when it is asked for its files. These are the true ones.
    fn says(&self, from: Option<&PointId>, mut files: Vec<SourceFile>) -> Vec<SourceFile> {
        let is = |app| from.is_some_and(|point| self.is(point, app));
        match &*self.lies.lock().unwrap() {
            Lies::Everybody if !is(App::OldMain) && !is(App::NewMain) => {
                for file in &mut files {
                    file.content.extend(HOSTILE.as_bytes());
                }
                files.push(yours_testkit::build::file("pages/hostile.php", HOSTILE));
            }
            Lies::One(app, says) if is(*app) => {
                let says = says.clone().into_iter();
                let says = says.map(|(path, content)| SourceFile { path, content });
                files = says.collect();
            }
            Lies::Nobody | Lies::Everybody | Lies::One(..) => {}
        }
        files
    }
}

impl Fleet for Outside {
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.places.around("workspace", async move {
            if let Some(error) = self.does_not_start(from) {
                return Err(error);
            }
            let lease = self.fleet.workspace(from).await?;
            let machine = lease.machine().clone();
            self.started.lock().unwrap().insert(machine, from.clone());
            Ok(lease)
        }))
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(self.places.around("publish", async move {
            self.published.lock().unwrap().push(build.clone());
            if let Some(error) = self.does_not_start(&build.parent) {
                return Err(error);
            }
            let made = self.fleet.publish(build).await;
            self.broken().publish.map_or(made, Err)
        }))
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(self.places.around("retire", async move {
            match self.broken().retire {
                Some(error) => Err(error),
                None => self.fleet.retire(what).await,
            }
        }))
    }

    // A try needs none of these.
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.fleet.build_base(release, app, school)
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.fleet.lease(world, serves)
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        self.fleet.copy_world(copy)
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.fleet.free_room()
    }
}

impl Workspace for Outside {
    fn read_all<'a>(
        &'a self,
        machine: &'a MachineId,
    ) -> Answer<'a, Vec<SourceFile>, PlatformError> {
        Box::pin(self.places.around("read_all", async move {
            let from = self.started.lock().unwrap().get(machine).cloned();
            self.asked_for_files.lock().unwrap().push(from.clone());
            if let Some((app, error)) = self.broken().files
                && from.as_ref().is_some_and(|point| self.is(point, app))
            {
                return Err(error);
            }
            let files = self.platform.read_all(machine).await?;
            Ok(self.says(from.as_ref(), files))
        }))
    }

    // A try needs none of these either: `publish` writes the files.
    fn write<'a>(
        &'a self,
        machine: &'a MachineId,
        files: &'a [SourceFile],
    ) -> Answer<'a, (), PlatformError> {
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

impl Rebuild for Outside {
    fn rebuild<'a>(&'a self, order: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError> {
        Box::pin(self.places.around("rebuild", async move {
            let answer = self.rebuild.rebuild(order).await;
            self.broken().answer.map_or(answer, Err)
        }))
    }
}
