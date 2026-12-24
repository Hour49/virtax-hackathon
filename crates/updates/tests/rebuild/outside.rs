//! What a try talks to: the fakes, with what a test breaks in them, and with a place around every call where
//! the program can end.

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

/// The three apps that a try can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// What the wish was built on.
    OldParent,
    WithWish,
    /// What it has to be on now.
    NewParent,
}

/// What goes wrong, each time until the test repairs it. It names the app and not the number of the call, so
/// a try may read the apps in any order.
#[derive(Debug, Clone, Default)]
pub struct Broken {
    /// No machine starts from the clean point of this app.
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
    pub points: [(PointId, App); 3],
    pub places: Places,
    pub broken: Mutex<Broken>,
    /// Which app each machine was started for.
    pub started: Mutex<BTreeMap<MachineId, App>>,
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
            started: Mutex::default(),
        }
    }

    fn broken(&self) -> Broken {
        self.broken.lock().unwrap().clone()
    }
}

impl Fleet for Outside {
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.places.around("workspace", async move {
            let app = self.points.iter().find(|(point, _)| point == from);
            let app = app.map(|(_, app)| *app);
            if let Some((broken, error)) = self.broken().start
                && app == Some(broken)
            {
                return Err(error);
            }
            let lease = self.fleet.workspace(from).await?;
            if let Some(app) = app {
                let machine = lease.machine().clone();
                self.started.lock().unwrap().insert(machine, app);
            }
            Ok(lease)
        }))
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(self.places.around("publish", async move {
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
            let app = self.started.lock().unwrap().get(machine).copied();
            if let Some((broken, error)) = self.broken().files
                && app == Some(broken)
            {
                return Err(error);
            }
            self.platform.read_all(machine).await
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
