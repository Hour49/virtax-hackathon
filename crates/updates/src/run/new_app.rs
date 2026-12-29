//! The copy of the live system, and the plain new app on it. No version is built before this app has
//! passed the owner's checks and was compared with itself.

use super::Updates;
use super::asking::{NoAnswer, Numbered, Question, Says, TOO_SLOW, numbered};
use super::look::plain_new_app;
use super::record::{Going, Halt, not_now};
use super::worlds::{Data, NoWorld, Wanted, people_of};
use crate::copy::Taken;
use crate::plan::Event;
use yours_core::ids::{OperationId, PointId, ReleaseId};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::updates::{NewRelease, ReleaseError};
use yours_core::version::Verdict;

pub(crate) fn owner_checks(release: &NewRelease) -> Vec<Question> {
    let checks = release.owner_checks.iter().cloned();
    checks.map(|check| Question { check, wish: None }).collect()
}

/// Of these checks of the owner, those that run on the live data too (spec 05, "Which data a test has").
pub(super) fn that_only_read(owners: &[Question]) -> Numbered<'_> {
    let mut all = numbered(owners);
    all.retain(|(_, one)| !one.check.is_only_for_the_school());
    all
}

/// The worlds of the owner's checks, one after the other: all of them on the invented school, and those that only read on
/// the live data as well. In each of the two they run together.
pub(super) fn worlds_of_the_owner<'a>(
    school: &'a Data<'a>,
    live: &'a Data<'a>,
    owners: &'a [Question],
) -> Vec<(&'a Data<'a>, Numbered<'a>)> {
    let mut worlds = vec![(school, numbered(owners)), (live, that_only_read(owners))];
    worlds.retain(|(_, asked)| !asked.is_empty());
    worlds
}

/// The owner's check got no page of the new app that it could read.
fn no_page(silent: &NoAnswer, checks: &[Question]) -> Halt {
    match silent.too_large(checks) {
        // It would be as large the next time.
        Some(why) => Halt::Stop(format!("the new app can't be tested: {why}")),
        None => Halt::NotNow(format!("the new app gave no answer: {}", silent.place())),
    }
}

impl Updates {
    /// The copy that the update's row names. If it is there already, nobody waits for it.
    pub(super) async fn take_the_copy(&self, going: &Going) -> Result<(), Halt> {
        let operation = OperationId::random(&*self.parts.ids);
        let taken = self.parts.copier.take(&going.record.id, &operation).await;
        match taken.map_err(not_now)? {
            Taken::Point(_) => Ok(()),
            Taken::GivenUp { why } => Err(Halt::NotNow(why)),
            Taken::NotOver { why, .. } => Err(not_now(why)),
        }
    }

    pub(super) async fn copy(&self, going: &mut Going) -> Result<(), Halt> {
        self.take_the_copy(going).await?;
        self.tell(going, &[Event::Copied]).await.map_err(not_now)
    }

    pub(super) async fn release(&self, id: &ReleaseId) -> Result<NewRelease, Halt> {
        let release = self.parts.releases.release(id).await;
        release.map_err(|error| match error {
            ReleaseError::Missing | ReleaseError::Damaged { .. } => Halt::Stop(error.to_string()),
            ReleaseError::Failed { .. } => not_now(error),
        })
    }

    pub(super) async fn test_new_app(&self, going: &mut Going) -> Result<(), Halt> {
        let release = self.release(&going.record.to).await?;
        let point = self.make_base(&release).await?;
        let questions = owner_checks(&release);
        let on_live = plain_new_app(&release, point, &questions);
        let school = Data::School(self.school(&release.id).await?);
        for (data, asked) in worlds_of_the_owner(&school, &on_live.data, &questions) {
            let wanted = Wanted {
                app: on_live.app.clone(),
                people: people_of(asked.iter().map(|(_, one)| &one.check)),
                data: data.clone(),
            };
            self.passes_the_owner(going, &wanted, &questions, &asked)
                .await?;
        }
        self.next_to_itself(going, &release, on_live).await?;
        let new_app = Verdict::Passed;
        let told = self.tell(going, &[Event::Migrated { new_app }]).await;
        told.map_err(not_now)
    }

    /// The plain new app, in one world. `asked` are some of all these checks of the owner.
    async fn passes_the_owner(
        &self,
        going: &Going,
        wanted: &Wanted<'_>,
        owners: &[Question],
        asked: &[(usize, &Question)],
    ) -> Result<(), Halt> {
        let world = self.world(&going.record, wanted).await;
        let world = world.map_err(|error| match error {
            NoWorld::CannotStart { .. } | NoWorld::DatabaseChange { .. } => {
                Halt::Stop(error.to_string())
            }
            NoWorld::NotReady { .. }
            | NoWorld::NotStarted { .. }
            | NoWorld::NobodyThere { .. }
            | NoWorld::Ours { .. } => not_now(error),
        })?;
        let says = self.ask(&world, asked).await;
        let dropped = self.drop_worlds(&[world]).await;
        match says.map_err(Halt::NotNow)? {
            Says::Passed => dropped.map_err(not_now),
            Says::Failed(failed) => {
                // What the page showed stays in the test: this text is for the owner and the ledger.
                let (why, data) = (failed.told(owners), wanted.data.words());
                let why = format!("the new app does not pass the owner's check: {why}, in {data}");
                Err(Halt::Stop(why))
            }
            Says::Silent(silent) => Err(no_page(&silent, owners)),
            Says::TooSlow => {
                let why = format!("the owner's check on the new app {TOO_SLOW}");
                Err(Halt::NotNow(why))
            }
            Says::NoCheck { why } => Err(Halt::Stop(format!(
                "the new app can't be tested with the owner's check: {why}"
            ))),
            Says::Unsure { why } => Err(Halt::NotNow(why)),
        }
    }

    /// The clean point of the new main app. If it is there already, that is the answer.
    async fn make_base(&self, release: &NewRelease) -> Result<PointId, Halt> {
        let operation = OperationId::random(&*self.parts.ids);
        let school = self.parts.copier.school(&release.id, &operation).await;
        let school = school.map_err(not_now)?;
        let fleet = &self.parts.fleet;
        let base = fleet.build_base(&release.id, &release.app, &school).await;
        base.map_err(|error| match error {
            FleetError::CannotStart { .. } | FleetError::OtherBase => Halt::Stop(error.to_string()),
            FleetError::Full
            | FleetError::StillStarting
            | FleetError::NotBuilt
            | FleetError::Platform(_)
            | FleetError::Ledger(_) => not_now(error),
        })
    }
}
