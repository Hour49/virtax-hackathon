use super::{
    coordinator::{Coordinator, lock},
    locks::{Held, Name, Names},
    operations::{Action, COPY_WORLD, PUBLISH, Plan, Source, result},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use yours_core::formats::release::AppSource;
use yours_core::ids::{PointId, ReleaseId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::ports::fleet::{FleetError, NewBuild, SecondMachine, TestWorld, WorldCopy};
use yours_core::ports::platform::{PlatformError, Which};
use yours_core::serves::{Serves, World};

/// A release with its app and its test school.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct NewBase {
    pub release: ReleaseId,
    pub app: AppSource,
    pub school: PointId,
}

fn fork(plan: &mut Plan, name: &str, from: PointId, memory_bytes: u64) {
    let disk = format!("{name}-disk");
    plan.push((disk.clone(), Action::Disk(from.clone())));
    plan.push((
        name.to_owned(),
        Action::Machine {
            source: Source::Point(from),
            network: "network".to_owned(),
            disk: Some(disk),
            memory_bytes,
        },
    ));
    plan.push((format!("{name}-arrived"), Action::Arrive(name.to_owned())));
}

fn register(plan: &mut Plan, name: &str, world: World, purpose: Purpose) {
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
    async fn point_exists(&self, point: &PointId) -> Result<(), FleetError> {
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

    /// A shared machine needs a version whose build is approved. The router asks for that too, but the
    /// approval can be taken back since then. `held` has the name of
    /// the version, and the retirement that follows needs it alone. So it finds every machine that
    /// started before, and none starts after it.
    pub async fn may_start(&self, serves: &Serves) -> Result<(), FleetError> {
        let ledger = &self.outside.ledger;
        let Serves::Shared { version } = serves else {
            return Ok(());
        };
        let build = ledger.version(version).await?.and_then(|row| row.build);
        let build = build.ok_or(FleetError::NotBuilt)?;
        match ledger.approval(&build.hash).await? {
            Some(approval) if approval.taken_back.is_none() => Ok(()),
            Some(_) | None => Err(FleetError::NotBuilt),
        }
    }

    pub async fn point_for(&self, serves: &Serves) -> Result<PointId, FleetError> {
        let ledger = &self.outside.ledger;
        let point = match serves {
            Serves::Everyone { release } => ledger.base(release).await?.map(|base| base.point),
            Serves::Shared { version } | Serves::Private { version, .. } => {
                let row = ledger.version(version).await?;
                let stored = row.and_then(|row| row.build.map(|build| build.clean_point));
                stored.or_else(|| lock(&self.published).get(version).cloned())
            }
        }
        .ok_or(FleetError::NotBuilt)?;
        self.point_exists(&point).await?;
        Ok(point)
    }

    async fn finished(&self, new: &NewBase) -> Result<Option<PointId>, FleetError> {
        let Some(base) = self.outside.ledger.base(&new.release).await? else {
            return Ok(None);
        };
        let is_same = base.app == new.app && base.school == new.school;
        is_same
            .then_some(Some(base.point))
            .ok_or(FleetError::OtherBase)
    }

    /// Two calls at the same moment for one school wait for each other, and so does one that was
    /// interrupted. So whoever comes second sees the row of the first.
    pub async fn build_base(&self, new: NewBase) -> Result<PointId, FleetError> {
        let names = [
            Name::School(new.school.clone()),
            Name::Release(new.release.clone()),
        ];
        let names = Names::alone(names);
        self.load().await?;
        // Whoever waits for a name alone keeps everybody else out. A base that is there and stays is
        // no reason for that.
        if !self.unfinished.removes(&names)
            && let Some(base) = self.finished(&new).await?
        {
            return Ok(base);
        }
        let (held, _late) = self.enter(names).await?;
        if let Some(base) = self.finished(&new).await? {
            return Ok(base);
        }
        let bases = self.outside.ledger.bases().await?;
        if bases.iter().any(|base| base.school == new.school) {
            return Err(FleetError::OtherBase);
        }
        match self.outside.points.ready(&new.school).await {
            Err(PlatformError::Gone) => return Err(FleetError::NotBuilt),
            other => other?,
        }
        let AppSource::Image { reference } = &new.app else {
            return Err(PlatformError::Refused {
                why: "building source archives requires an image builder port".to_owned(),
            }
            .into());
        };
        let memory_bytes = self.settings.app.memory_bytes;
        let room = self.make_room(memory_bytes).await?;
        let machine = Action::Machine {
            source: Source::Image(reference.clone()),
            network: "network".to_owned(),
            disk: None,
            memory_bytes,
        };
        let base = Action::Base {
            new,
            point: "point".to_owned(),
        };
        let plan = vec![
            ("network".to_owned(), Action::Network),
            ("machine".to_owned(), machine),
            ("arrived".to_owned(), Action::Arrive("machine".to_owned())),
            ("health".to_owned(), Action::Health("machine".to_owned())),
            ("point".to_owned(), Action::Capture("machine".to_owned())),
            ("base".to_owned(), base),
            ("clean".to_owned(), Action::Clean),
        ];
        let made = self.perform(&held, "fleet/base", plan, Some(room)).await?;
        result(&made, "point")
    }

    pub async fn publish(&self, build: NewBuild) -> Result<PointId, FleetError> {
        let names = Names::alone([Name::Version(build.version.clone())]);
        let (held, _late) = self.enter(names).await?;
        self.point_exists(&build.parent).await?;
        let memory_bytes = self.settings.app.memory_bytes;
        let room = self.make_room(memory_bytes).await?;
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "machine", build.parent, memory_bytes);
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
        let made = self.perform(&held, PUBLISH, plan, Some(room));
        let point: PointId = result(&made.await?, "point")?;
        lock(&self.published).insert(build.version, point.clone());
        Ok(point)
    }

    pub async fn start(
        &self,
        held: &Held,
        from: PointId,
        world: World,
        purpose: Purpose,
    ) -> Result<MachineRecord, FleetError> {
        let memory_bytes = self.settings.app.memory_bytes;
        let room = self.make_room(memory_bytes).await?;
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "machine", from, memory_bytes);
        plan.push(("health".to_owned(), Action::Health("machine".to_owned())));
        register(&mut plan, "machine", world, purpose);
        let made = self.perform(held, "fleet/fork", plan, Some(room)).await?;
        result(&made, "machine-row")
    }

    pub async fn workspace(self: &Arc<Self>, from: PointId) -> Result<Lease, FleetError> {
        let id = TestWorldId::random(&*self.outside.ids);
        let names = Names::alone([Name::World(id.clone())]);
        let (held, _late) = self.enter(names).await?;
        self.point_exists(&from).await?;
        let purpose = Purpose::Workspace { from: from.clone() };
        let row = self.start(&held, from, World::Test(id), purpose).await?;
        Ok(self.hold(&row))
    }

    /// Its names say what it is for, also after a crash.
    pub async fn copy_world(&self, copy: WorldCopy) -> Result<TestWorld, FleetError> {
        let id = TestWorldId::random(&*self.outside.ids);
        let mut names = Names::alone([Name::World(id.clone())])
            .and_shared((&copy.made_for).into())
            .and_shared((&copy.serves).into());
        if let Some(second) = &copy.beside {
            names = names.and_shared((&second.serves).into());
        }
        let (held, _late) = self.enter(names).await?;
        self.point_exists(&copy.app).await?;
        self.point_exists(&copy.database).await?;
        if let Some(second) = &copy.beside {
            self.point_exists(&second.app).await?;
        }
        let (app, database) = (
            self.settings.app.memory_bytes,
            self.settings.database.memory_bytes,
        );
        let second = if copy.beside.is_some() { app } else { 0 };
        let all = app.checked_add(database);
        let all = all.and_then(|both| both.checked_add(second));
        let room = self.make_room(all.ok_or(FleetError::Full)?).await?;
        let world = World::Test(id.clone());
        let mut plan = vec![("network".to_owned(), Action::Network)];
        fork(&mut plan, "database", copy.database, database);
        fork(&mut plan, "app", copy.app, app);
        plan.push(("health".to_owned(), Action::Health("app".to_owned())));
        if let Some(second) = &copy.beside {
            fork(&mut plan, "beside", second.app.clone(), app);
            let health = Action::Health("beside".to_owned());
            plan.push(("beside-health".to_owned(), health));
        }
        register(&mut plan, "database", world.clone(), Purpose::Database);
        register(&mut plan, "app", world.clone(), Purpose::App(copy.serves));
        if let Some(second) = &copy.beside {
            let purpose = Purpose::App(second.serves.clone());
            register(&mut plan, "beside", world, purpose);
        }
        let made = self.perform(&held, COPY_WORLD, plan, Some(room)).await?;
        let app: MachineRecord = result(&made, "app-row")?;
        let database: MachineRecord = result(&made, "database-row")?;
        let beside = match copy.beside {
            None => None,
            Some(second) => {
                let row: MachineRecord = result(&made, "beside-row")?;
                let (app, serves) = (row.id, second.serves);
                Some(SecondMachine { app, serves })
            }
        };
        Ok(TestWorld {
            id,
            app: app.id,
            database: database.id,
            beside,
        })
    }
}
