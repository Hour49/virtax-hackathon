//! The copy of the live system, and the plain new app on it. No version is built before this app has
//! passed the owner's checks and was compared with itself.

use super::Updates;
use super::asking::{Failed, NoAnswer, Question, Says};
use super::look::plain_new_app;
use super::record::{Going, Halt, not_now};
use super::worlds::NoWorld;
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
        let wanted = plain_new_app(&release, point, &questions);
        let world = self.world(&going.record, &wanted).await;
        let world = world.map_err(|error| match error {
            NoWorld::CannotStart { .. } | NoWorld::DatabaseChange { .. } => {
                Halt::Stop(error.to_string())
            }
            NoWorld::NotReady { .. }
            | NoWorld::NotStarted { .. }
            | NoWorld::NobodyThere
            | NoWorld::Ours { .. } => not_now(error),
        })?;
        let says = self.ask(&world, 1, &questions).await;
        let dropped = self.drop_worlds(&[world]).await;
        match says.map_err(Halt::NotNow)? {
            Says::Passed => dropped.map_err(not_now)?,
            Says::Failed(failed) => {
                // What the page showed stays in the test: this text is for the owner and the ledger.
                let why = match failed {
                    Failed::AtStep(failure) => format!("{:?}", failure.reason),
                    Failed::NotTyped { why } => why,
                };
                let why = format!("the new app does not pass the owner's check: {why}");
                return Err(Halt::Stop(why));
            }
            Says::Silent(silent) => return Err(no_page(&silent, &questions)),
            Says::Unsure { why } => return Err(Halt::NotNow(why)),
        }
        self.next_to_itself(going, &release, wanted).await?;
        let new_app = Verdict::Passed;
        let told = self.tell(going, &[Event::Migrated { new_app }]).await;
        told.map_err(not_now)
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
