//! The machine of the live database, on the fake platform, with the rows of `FakeLive` in it.

use crate::fault::Faults;
use crate::fleet::SIZE;
use crate::guest::{Inside, PlainApp};
use crate::live::{DatabasePoint, FakeLive};
use crate::lock;
use crate::platform::FakePlatform;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{DiskId, MachineId, OperationId, PointId};
use yours_core::operation::StepError;
use yours_core::ports::live::{Gate, StoreError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Machines, Networks, PlatformError, Points, Seen, Tag, Which};
use yours_core::serves::World;
use yours_core::text::Invalid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DatabaseCall {
    GoBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseFault {
    Fails,
    /// No answer, and it did not happen.
    Lost,
    /// No answer, and it happened.
    LostButDone,
}

struct State {
    machine: MachineId,
    made_by: OperationId,
    rows: BTreeMap<PointId, DatabasePoint>,
    of_one_moment: BTreeMap<PointId, bool>,
    /// Machines with the test school of a release, and the points that were taken of them.
    schools: BTreeMap<MachineId, DatabasePoint>,
    of_schools: BTreeMap<PointId, MachineId>,
    times_back: usize,
}

/// The fake of `LiveDatabase`. It is a `Points` too: use it for points of the live database, because
/// a point has to hold the rows of the moment when it is ready. Until then, saves still get into it.
/// The first live test showed that.
///
/// It panics when somebody goes back behind a switch, or to a point that was taken without a pause:
/// saves would be lost.
pub struct FakeDatabase {
    platform: Arc<FakePlatform>,
    live: Arc<FakeLive>,
    state: Mutex<State>,
    pub faults: Faults<DatabaseCall, DatabaseFault>,
}

fn invalid(error: Invalid) -> PlatformError {
    let why = error.to_string();
    PlatformError::Refused { why }
}

fn store(error: StoreError) -> PlatformError {
    let why = format!("the fake database: {error}");
    PlatformError::Refused { why }
}

impl FakeDatabase {
    /// Starts the machine.
    pub async fn start(
        platform: Arc<FakePlatform>,
        live: Arc<FakeLive>,
    ) -> Result<Self, PlatformError> {
        let image = ImageRef::new(format!("live-database@sha256:{}", "e".repeat(64)));
        let image = image.map_err(invalid)?;
        platform.add_image(&image, Arc::new(PlainApp), Inside::default());
        let made_by = OperationId::new("the-live-database").map_err(invalid)?;
        let tag = Tag {
            operation: made_by.clone(),
            step: 0,
        };
        let network = Networks::create(&*platform, &tag).await?;
        let machine = Machines::create(&*platform, &image, SIZE, &network, &tag).await?;
        platform.arrived(&machine).await?;
        Ok(Self {
            platform,
            live,
            state: Mutex::new(State {
                machine,
                made_by,
                rows: BTreeMap::new(),
                of_one_moment: BTreeMap::new(),
                schools: BTreeMap::new(),
                of_schools: BTreeMap::new(),
                times_back: 0,
            }),
            faults: Faults::default(),
        })
    }

    /// How often it went back.
    pub fn times_back(&self) -> usize {
        lock(&self.state).times_back
    }

    /// For each point that was ready, in order, also when it is gone: `FakePlatform::is_of_one_moment`.
    pub fn of_one_moment(&self) -> Vec<bool> {
        lock(&self.state).of_one_moment.values().copied().collect()
    }

    /// Nothing in it answers now.
    pub fn stands_still(&self) -> bool {
        let machine = lock(&self.state).machine.clone();
        self.platform.stands_still(&machine) == Ok(true)
    }

    /// This machine has a test school. A point of it holds these rows, and not those of the live database.
    pub fn add_school(&self, machine: MachineId, rows: DatabasePoint) {
        lock(&self.state).schools.insert(machine, rows);
    }

    /// The rows in this point. `None`: nobody waited until it was ready.
    pub fn rows(&self, point: &PointId) -> Option<DatabasePoint> {
        lock(&self.state).rows.get(point).cloned()
    }

    async fn replace(&self, point: &PointId, tag: &Tag) -> Result<(), PlatformError> {
        self.platform.ready(point).await?;
        let now = self.live.point(&World::Live).map_err(store)?;
        // Nobody waited until it was ready, so it has what was changed since.
        let rows = self.rows(point).unwrap_or_else(|| now.clone());
        assert_eq!(
            rows.last_switch(),
            now.last_switch(),
            "it goes back behind a switch"
        );
        assert_eq!(
            rows.gate(),
            Gate::Closed,
            "the point was taken without a pause"
        );

        let network = Networks::create(&*self.platform, tag).await?;
        let disk = self.platform.copy_boot_disk(point, tag).await?;
        let new = self.platform.start_from(point, &disk, &network, tag);
        let new = new.await?;
        self.platform.arrived(&new).await?;
        self.live.start_from(&rows, World::Live);
        let old = {
            let mut state = lock(&self.state);
            state.times_back += 1;
            state.machine = new;
            std::mem::replace(&mut state.made_by, tag.operation.clone())
        };
        // A second time in one operation: the first machine goes with the next one.
        if old != tag.operation {
            self.platform.discard(&old);
        }
        Ok(())
    }
}

impl LiveDatabase for FakeDatabase {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        Box::pin(async move { Ok(lock(&self.state).machine.clone()) })
    }

    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(async move {
            let machine = self.machine().await?;
            self.platform.pause(&machine).await
        })
    }

    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(async move {
            let machine = self.machine().await?;
            self.platform.resume(&machine).await
        })
    }

    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            let fault = self.faults.take(&DatabaseCall::GoBack);
            let lost = || StepError::Unknown {
                why: "a planned lost answer".to_owned(),
            };
            match fault {
                Some(DatabaseFault::Fails) => {
                    return Err(StepError::Failed {
                        why: "a planned failure".to_owned(),
                    });
                }
                Some(DatabaseFault::Lost) => return Err(lost()),
                None | Some(DatabaseFault::LostButDone) => self.replace(point, tag).await?,
            }
            fault.map_or(Ok(()), |_| Err(lost()))
        })
    }
}

impl Points for FakeDatabase {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        Box::pin(async move {
            let is_school = {
                let state = lock(&self.state);
                let is_school = state.schools.contains_key(machine);
                if !is_school && *machine != state.machine {
                    // Its point would have the rows of the live database, and nobody would notice.
                    let why = format!("nobody said what is in the database {machine}");
                    return Err(PlatformError::Refused { why });
                }
                is_school
            };
            let point = self.platform.capture(machine, tag).await?;
            if is_school {
                let mut state = lock(&self.state);
                state.of_schools.insert(point.clone(), machine.clone());
            }
            Ok(point)
        })
    }

    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.platform.ready(point).await?;
            let now = self.live.point(&World::Live).map_err(store)?;
            let of_one_moment = self.platform.is_of_one_moment(point)?;
            let mut state = lock(&self.state);
            let school = state.of_schools.get(point);
            let school = school.and_then(|machine| state.schools.get(machine).cloned());
            let rows = school.unwrap_or(now);
            state.rows.entry(point.clone()).or_insert(rows);
            state.of_one_moment.insert(point.clone(), of_one_moment);
            Ok(())
        })
    }

    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, DiskId, PlatformError> {
        self.platform.copy_boot_disk(point, tag)
    }

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Points::remove(&*self.platform, point)
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        Points::list(&*self.platform, which)
    }
}
