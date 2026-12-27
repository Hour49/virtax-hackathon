//! The steps of the switch. The ledger has their names, so a changed list can't end a switch that
//! an older program began.

use super::lost::{Lost, Why};
use super::patience::Patience;
use super::{Order, Parts};
use crate::plan::{Event, Versions, apply, people};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{OperationId, PointId, VersionId};
use yours_core::machine::{MachineState, Purpose};
use yours_core::operation::{Found, Made, SoFar, Step, StepError};
use yours_core::ports::fleet::{FleetError, Retire};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::{StoreError, Switch, SwitchError};
use yours_core::ports::platform::{PlatformError, Tag, Which};
use yours_core::ports::updates::YesNotWritten;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{UpdateRecord, UpdateState};

const TAKE_THE_POINT: &str = "take the point";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// The ledger says that this switch has begun. On the way back it comes last and removes the point too,
    /// so nobody waits for that.
    Begin,
    HoldPages,
    PauseSaves,
    /// Nobody can say yes any more, and who uses what is not read yet.
    WriteDownYeses,
    /// The machine of the live database, so that the disk and the memory in the point are of one moment.
    StandStill,
    TakeThePoint,
    /// Before that, changes to the database could still get into the point.
    PointIsReady,
    /// Every way back does it too, with the undo of `PauseSaves`.
    GoOn,
    Migrate,
    /// The one moment that decides.
    Switch,
    LetSavesIn,
    /// Lets the pages in first. That is not a step of its own, because every restart closes them
    /// again.
    ClearUp,
}

const ALL: [(Does, &str); 12] = [
    (Does::Begin, "begin"),
    (Does::HoldPages, "hold pages"),
    (Does::PauseSaves, "pause saves"),
    (Does::WriteDownYeses, "write down open yeses"),
    (Does::StandStill, "stand still"),
    (Does::TakeThePoint, TAKE_THE_POINT),
    (Does::PointIsReady, "wait for the point"),
    (Does::GoOn, "go on"),
    (Does::Migrate, "change the database"),
    (Does::Switch, "switch"),
    (Does::LetSavesIn, "let saves in"),
    (Does::ClearUp, "let pages in and clear up"),
];

struct Work {
    does: Does,
    name: &'static str,
    parts: Parts,
    /// As it was when the switch or its repair began. Its releases never change.
    update: UpdateRecord,
    order: Option<Arc<Order>>,
    patience: Arc<Patience>,
    lost: Arc<Lost>,
}

/// `order` is only there while the switch runs for the first time. After a crash nobody needs it: a
/// switch that did not happen is taken back, and never sent again.
pub(super) fn steps(
    parts: &Parts,
    update: &UpdateRecord,
    order: Option<Order>,
    patience: &Arc<Patience>,
    lost: &Arc<Lost>,
) -> Vec<Box<dyn Step>> {
    let order = order.map(Arc::new);
    let steps = ALL.into_iter().map(|(does, name)| {
        Box::new(Work {
            does,
            name,
            parts: parts.clone(),
            update: update.clone(),
            order: order.clone(),
            patience: patience.clone(),
            lost: lost.clone(),
        }) as Box<dyn Step>
    });
    steps.collect()
}

impl Step for Work {
    fn name(&self) -> &str {
        self.name
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(self.act(so_far))
    }

    fn look<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async move {
            match self.does {
                Does::Switch => self.ask_the_database(&so_far.tag.operation).await,
                // Without a clear answer, all of this is taken back.
                Does::Begin
                | Does::HoldPages
                | Does::PauseSaves
                | Does::WriteDownYeses
                | Does::StandStill
                | Does::TakeThePoint
                | Does::PointIsReady
                | Does::GoOn
                | Does::Migrate => Ok(Found::Unsure),
                Does::LetSavesIn | Does::ClearUp => Ok(Found::RunAgain),
            }
        })
    }

    fn undo<'a>(&'a self, so_far: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            match self.does {
                Does::Begin => {
                    self.remove_points(&so_far.tag.operation).await?;
                    self.never_happened(&so_far.tag.operation).await
                }
                // The old release is live as it was, and takes saves again.
                Does::HoldPages => {
                    self.parts.pages.open();
                    Ok(())
                }
                // The machine goes on first, or nobody answers. Both are here and not in a step of their own,
                // because they come again together: a pause whose answer got lost can come after a look that
                // saw the machine running, and then the gate does not open.
                Does::PauseSaves => {
                    self.parts.database.go_on().await?;
                    let opened = self.parts.release.open_gate(&World::Live).await;
                    opened.map_err(store)
                }
                Does::Migrate => self.go_back(&point(so_far)?, &so_far.tag).await,
                // A yes stays a yes, `PauseSaves` lets the machine go on, and `Begin` removes the point. The others
                // change nothing, or come only after the switch.
                Does::WriteDownYeses
                | Does::StandStill
                | Does::TakeThePoint
                | Does::PointIsReady
                | Does::GoOn
                | Does::Switch
                | Does::LetSavesIn
                | Does::ClearUp => Ok(()),
            }
        })
    }

    fn is_point_of_no_return(&self) -> bool {
        self.does == Does::Switch
    }
}

impl Work {
    async fn act(&self, so_far: &SoFar) -> Result<Made, StepError> {
        let parts = &self.parts;
        let operation = &so_far.tag.operation;
        match self.does {
            Does::Begin => {
                let event = Event::SwitchBegins(operation.clone());
                self.tell_the_update(&event).await?;
            }
            Does::HoldPages => parts.pages.close().await,
            Does::PauseSaves => {
                let paused = parts.release.close_gate(&World::Live).await;
                paused.map_err(|error| self.not_changed(operation, error))?;
            }
            Does::WriteDownYeses => {
                let written = parts.yeses.write_down().await;
                written.map_err(|error| {
                    if let YesNotWritten::NotRead(error) = &error {
                        self.not_read(operation, error);
                    }
                    failed(error)
                })?;
            }
            Does::StandStill => {
                self.patience.begin().await;
                let still = parts.database.stand_still();
                self.wait_for(operation, still).await?;
            }
            Does::TakeThePoint => {
                let machine = parts.database.machine().await?;
                let point = parts.points.capture(&machine, &so_far.tag);
                let point = self.wait_for(operation, point).await?;
                return Ok(Value::String(point.as_str().to_owned()));
            }
            Does::PointIsReady => {
                let point = point(so_far)?;
                let ready = parts.points.ready(&point);
                self.wait_for(operation, ready).await?;
            }
            // However long people have waited: as long as it stands still, nothing else can go on.
            Does::GoOn => parts.database.go_on().await?,
            Does::Migrate => {
                let migrations = &self.order()?.migrations;
                let migrated = parts.release.migrate(&World::Live, migrations).await;
                migrated.map_err(|error| self.not_changed(operation, error))?;
            }
            Does::Switch => self.switch(operation).await?,
            Does::LetSavesIn => {
                let opened = parts.release.open_gate(&World::Live).await;
                opened.map_err(store)?;
            }
            Does::ClearUp => {
                parts.pages.open();
                self.tell_the_update(&Event::Switched(operation.clone()))
                    .await?;
                self.retire_the_old().await?;
                parts.points.remove(&point(so_far)?).await?;
            }
        }
        Ok(Value::Null)
    }

    /// Nobody gets in before this is over, not even `control` at its next start. So if there is no room for the machine,
    /// the test worlds go, and it is tried again at once. A wish whose test ends that way is tested again later, and has
    /// lost no try (`yours_wishes::build`). The update's own tests are over by now.
    async fn go_back(&self, point: &PointId, tag: &Tag) -> Result<(), StepError> {
        let database = &self.parts.database;
        match database.go_back(point, tag).await {
            Err(StepError::Platform(PlatformError::Full { .. })) => {}
            answer => return answer,
        }
        let rows = self.parts.ledger.machines().await.map_err(ledger)?;
        let there = rows
            .into_iter()
            .filter(|row| row.state != MachineState::Gone);
        let tests: BTreeSet<_> = there
            .filter_map(|row| match row.world {
                World::Test(id) => Some(id),
                World::Live => None,
            })
            .collect();
        for test in tests {
            // If one can't go, the room of the others may do. The tidying goes on with that one, and says so.
            let _left = self.parts.fleet.retire(&Retire::World(test)).await;
        }
        database.go_back(point, tag).await
    }

    async fn wait_for<T>(
        &self,
        operation: &OperationId,
        call: impl Future<Output = Result<T, PlatformError>>,
    ) -> Result<T, StepError> {
        let answer = self.patience.within(call).await;
        if self.patience.is_over() {
            self.lost.note(operation, Why::SlowPoint);
        }
        answer
    }

    /// `Failed` says nothing about the update, so the switch can come again. After `Unknown` the switch ends as
    /// after a crash.
    fn not_changed(&self, operation: &OperationId, error: StoreError) -> StepError {
        if matches!(error, StoreError::Failed { .. }) {
            self.lost
                .note(operation, Why::NoDatabase(error.to_string()));
        }
        store(error)
    }

    /// The same for reading who uses what. Without an answer, it stops the update as before.
    fn not_read(&self, operation: &OperationId, error: &StoreError) {
        if matches!(error, StoreError::Failed { .. }) {
            self.lost
                .note(operation, Why::NoDatabase(error.to_string()));
        }
    }

    fn order(&self) -> Result<&Order, StepError> {
        self.order
            .as_deref()
            .ok_or_else(|| failed("a switch that was cut off never goes on to this step"))
    }

    async fn record(&self) -> Result<UpdateRecord, StepError> {
        let record = self.parts.ledger.update(&self.update.id).await;
        record
            .map_err(ledger)?
            .ok_or_else(|| ledger(LedgerError::Missing))
    }

    async fn tell_the_update(&self, event: &Event) -> Result<(), StepError> {
        // The versions count only for other events.
        let versions = Versions::new(BTreeMap::new()).map_err(failed)?;
        let was = self.record().await?;
        let next = apply(&was, &versions, event).map_err(failed)?;
        let saved = self.parts.ledger.replace_update(Some(&was), &next).await;
        saved.map_err(ledger)
    }

    async fn never_happened(&self, operation: &OperationId) -> Result<(), StepError> {
        let record = self.record().await?;
        if record.state == UpdateState::Ready && record.switch.is_none() {
            // The program ended before the update knew of it, or it knows already that this was put off.
            return Ok(());
        }
        let switch = operation.clone();
        let event = match self.lost.why(operation) {
            Some(Why::SlowPoint) => Event::SwitchPutOff(switch),
            Some(Why::NoDatabase(why)) => Event::SwitchLost { switch, why },
            None => Event::SwitchNeverHappened(switch),
        };
        self.tell_the_update(&event).await
    }

    /// Nobody can change the people any more since the saves are paused, so the list is read here.
    async fn switch(&self, operation: &OperationId) -> Result<(), StepError> {
        let rows = self.parts.live.everyone(&World::Live).await;
        // Nothing was sent yet, so it can't have happened.
        let rows = rows.map_err(|error| {
            self.not_read(operation, &error);
            failed(error)
        })?;
        let rows: Vec<_> = rows
            .into_iter()
            .map(|(person, access)| (person, access.version().clone()))
            .collect();
        let record = self.record().await?;
        let switch = Switch {
            operation: operation.clone(),
            from: record.from.clone(),
            to: record.to.clone(),
            people: people(&record, &self.order()?.versions, &rows),
        };
        let answer = self.parts.release.switch(&World::Live, &switch).await;
        let Err(error) = answer else {
            return Ok(());
        };
        // The look can fail as well, and a later one decides. The note counts only on the way back, and that
        // begins only when the database has said that the switch never happened.
        if let SwitchError::Store(StoreError::Failed { .. } | StoreError::Unknown { .. }) = &error {
            self.lost
                .note(operation, Why::NoDatabase(error.to_string()));
        }
        // Whatever the error says, only this look decides.
        let why = error.to_string();
        match self.ask_the_database(operation).await {
            Ok(Found::Done(_)) => Ok(()),
            Ok(Found::Never) => Err(StepError::Failed { why }),
            Ok(Found::RunAgain | Found::Unsure) | Err(_) => Err(StepError::Unknown { why }),
        }
    }

    /// `live` waits for a switch that is still being saved, so what it says is final.
    async fn ask_the_database(&self, operation: &OperationId) -> Result<Found, StepError> {
        let live = self.parts.release.live(&World::Live).await;
        let live = live.map_err(|error| StepError::Unknown {
            why: error.to_string(),
        })?;
        Ok(if live.last_switch.as_ref() == Some(operation) {
            Found::Done(Value::Null)
        } else if live.release == self.update.from {
            Found::Never
        } else {
            // Somebody else switched. Nobody knows what may be undone.
            Found::Unsure
        })
    }

    /// The old main app, the machines of every version that nobody uses or tries now, and every private one
    /// from before the switch: it gave everybody a new epoch. People are back in already, so somebody may
    /// have chosen an old version again. Their new fork has their epoch of now, or a higher one.
    async fn retire_the_old(&self) -> Result<(), StepError> {
        let everyone = self.parts.live.everyone(&World::Live).await;
        let (mut used, mut now) = (BTreeSet::new(), BTreeMap::new());
        for (person, access) in everyone.map_err(store)? {
            now.insert(person, access.epoch());
            if let AppVersion::Wish(version) = access.version() {
                used.insert(version.clone());
            }
            used.extend(access.stored_trial().map(|trial| trial.version.clone()));
        }
        let rows = self.parts.ledger.machines().await.map_err(ledger)?;
        let there = rows
            .into_iter()
            .filter(|row| row.world == World::Live && row.state != MachineState::Gone);
        let versions: BTreeSet<VersionId> = there
            .filter_map(|row| match row.purpose {
                Purpose::App(serves) => match serves.app_version() {
                    AppVersion::Wish(version) => Some(version),
                    AppVersion::Main => None,
                },
                Purpose::Database | Purpose::Workspace { .. } => None,
            })
            .collect();
        let old = versions.difference(&used).cloned().map(Retire::Machines);
        let release = Retire::Release(self.update.from.clone());
        let old_forks = Retire::OldForks(now);
        for what in iter::once(old_forks).chain(old).chain([release]) {
            self.parts.fleet.retire(&what).await.map_err(fleet)?;
        }
        Ok(())
    }

    /// Also one whose answer got lost. One that shows up later has the tag of an operation that was undone,
    /// and the regular cleanup removes it.
    async fn remove_points(&self, operation: &OperationId) -> Result<(), StepError> {
        let points = &self.parts.points;
        for one in points.list(&Which::AllOurs).await? {
            if one.tag.is_some_and(|tag| tag.operation == *operation) {
                points.remove(&one.id).await?;
            }
        }
        Ok(())
    }
}

fn point(so_far: &SoFar) -> Result<PointId, StepError> {
    let made = so_far.made(TAKE_THE_POINT);
    read_point(made.ok_or_else(|| failed("the ledger does not know the point"))?)
}

fn read_point(made: &Made) -> Result<PointId, StepError> {
    serde_json::from_value(made.clone()).map_err(failed)
}

pub(super) fn failed(why: impl ToString) -> StepError {
    let why = why.to_string();
    StepError::Failed { why }
}

fn store(error: StoreError) -> StepError {
    match error {
        StoreError::Unknown { why } => StepError::Unknown { why },
        StoreError::Failed { .. } | StoreError::Refused { .. } | StoreError::Damaged { .. } => {
            failed(error)
        }
    }
}

fn ledger(error: LedgerError) -> StepError {
    failed(format!("the ledger: {error}"))
}

fn fleet(error: FleetError) -> StepError {
    match error {
        FleetError::Platform(error) => error.into(),
        FleetError::Full
        | FleetError::StillStarting
        | FleetError::CannotStart { .. }
        | FleetError::NotBuilt
        | FleetError::OtherBase
        | FleetError::Ledger(_) => failed(error),
    }
}
