use super::{
    coordinator::{Catalog, Coordinator},
    operations::{Action, Plan, Source, result},
};
use std::sync::Arc;
use yours_core::formats::release::AppSource;
use yours_core::ids::{PointId, ReleaseId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::ports::fleet::{FleetError, NewBuild, TestWorld, WorldCopy};
use yours_core::ports::platform::{PlatformError, Which};
use yours_core::serves::{Serves, World};

pub(super) fn fork(plan: &mut Plan, name: &str, from: PointId, network: &str) {
    let disk = format!("{name}-disk");
    plan.push((disk.clone(), Action::Disk(from.clone())));
    plan.push((
        name.to_owned(),
        Action::Machine {
            source: Source::Point(from),
            network: network.to_owned(),
            disk: Some(disk),
        },
    ));
    plan.push((format!("{name}-arrived"), Action::Arrive(name.to_owned())));
}

pub(super) fn register(plan: &mut Plan, name: &str, world: World, purpose: Purpose) {
    plan.push((
        format!("{name}-row"),
        Action::Register {
            machine: name.to_owned(),
            network: "network".to_owned(),
            world,
            purpose,
        },
    ));
}

impl Coordinator {
    pub async fn point_exists(&self, point: &PointId) -> Result<(), FleetError> {
        if self
            .outside
            .points
            .list(&Which::AllOurs)
            .await?
            .iter()
            .any(|seen| &seen.id == point)
        {
            Ok(())
        } else {
            Err(FleetError::NotBuilt)
        }
    }

    pub async fn point_for(
        &self,
        catalog: &Catalog,
        serves: &Serves,
    ) -> Result<PointId, FleetError> {
        let point = match serves {
            Serves::Everyone { release } => self
                .outside
                .ledger
                .base(release)
                .await?
                .map(|base| base.point),
            Serves::Shared { version } | Serves::Private { version, .. } => {
                let stored = self
                    .outside
                    .ledger
                    .version(version)
                    .await?
                    .and_then(|row| row.build.map(|build| build.clean_point));
                stored.or_else(|| catalog.published.get(version).cloned())
            }
        }
        .ok_or(FleetError::NotBuilt)?;
        self.point_exists(&point).await?;
        Ok(point)
    }

    pub async fn build_base(
        &self,
        release: ReleaseId,
        app: AppSource,
    ) -> Result<PointId, FleetError> {
        let _guard = self.gate.lock().await;
        let _pending_cleanup = self.recover().await?;
        if let Some(base) = self.outside.ledger.base(&release).await? {
            return if base.app == app {
                Ok(base.point)
            } else {
                Err(FleetError::OtherApp)
            };
        }
        let image = match &app {
            AppSource::Image { reference } => reference.clone(),
            AppSource::Source { .. } => {
                return Err(PlatformError::Refused {
                    why: "building source archives requires an image builder port".to_owned(),
                }
                .into());
            }
        };
        self.make_room(self.settings.app.memory_bytes).await?;
        let plan = vec![
            ("network".to_owned(), Action::Network),
            (
                "machine".to_owned(),
                Action::Machine {
                    source: Source::Image(image),
                    network: "network".to_owned(),
                    disk: None,
                },
            ),
            ("arrived".to_owned(), Action::Arrive("machine".to_owned())),
            ("health".to_owned(), Action::Health("machine".to_owned())),
            ("point".to_owned(), Action::Capture("machine".to_owned())),
            (
                "base".to_owned(),
                Action::Base {
                    release,
                    app,
                    point: "point".to_owned(),
                },
            ),
            ("clean".to_owned(), Action::Clean),
        ];
        result(&self.perform("fleet/base", plan).await?, "point")
    }

    pub async fn publish(&self, build: NewBuild) -> Result<PointId, FleetError> {
        let mut catalog = self.gate.lock().await;
        let _pending_cleanup = self.recover().await?;
        self.point_exists(&build.parent).await?;
        self.make_room(self.settings.app.memory_bytes).await?;
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "machine", build.parent, "network");
        plan.push((
            "files".to_owned(),
            Action::Write {
                machine: "machine".to_owned(),
                files: build
                    .files
                    .into_iter()
                    .map(|file| (file.path, file.content))
                    .collect(),
            },
        ));
        plan.push(("health".to_owned(), Action::Health("machine".to_owned())));
        plan.push(("point".to_owned(), Action::Capture("machine".to_owned())));
        plan.push(("clean".to_owned(), Action::Clean));
        let point: PointId = result(&self.perform("fleet/publish", plan).await?, "point")?;
        catalog.published.insert(build.version, point.clone());
        Ok(point)
    }

    pub async fn start(
        &self,
        from: PointId,
        world: World,
        purpose: Purpose,
    ) -> Result<MachineRecord, FleetError> {
        self.make_room(self.settings.app.memory_bytes).await?;
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "machine", from, "network");
        plan.push(("health".to_owned(), Action::Health("machine".to_owned())));
        register(&mut plan, "machine", world, purpose);
        result(&self.perform("fleet/fork", plan).await?, "machine-row")
    }

    pub async fn workspace(self: &Arc<Self>, from: PointId) -> Result<Lease, FleetError> {
        let _guard = self.gate.lock().await;
        let _pending_cleanup = self.recover().await?;
        self.point_exists(&from).await?;
        let world = World::Test(TestWorldId::random(&*self.outside.ids));
        let row = self
            .start(from.clone(), world, Purpose::Workspace { from })
            .await?;
        Ok(self.hold(&row))
    }

    pub async fn copy_world(&self, copy: WorldCopy) -> Result<TestWorld, FleetError> {
        let _guard = self.gate.lock().await;
        let _pending_cleanup = self.recover().await?;
        self.point_exists(&copy.app).await?;
        self.point_exists(&copy.database).await?;
        let bytes = self
            .settings
            .app
            .memory_bytes
            .checked_add(self.settings.database.memory_bytes)
            .ok_or(FleetError::Full)?;
        self.make_room(bytes).await?;
        let id = TestWorldId::random(&*self.outside.ids);
        let world = World::Test(id.clone());
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "database", copy.database, "network");
        fork(&mut plan, "app", copy.app, "network");
        plan.push(("health".to_owned(), Action::Health("app".to_owned())));
        register(&mut plan, "database", world.clone(), Purpose::Database);
        register(&mut plan, "app", world, Purpose::App(copy.serves));
        let made = self.perform("fleet/world", plan).await?;
        let app: MachineRecord = result(&made, "app-row")?;
        let database: MachineRecord = result(&made, "database-row")?;
        Ok(TestWorld {
            id,
            app: app.id,
            database: database.id,
        })
    }
}
