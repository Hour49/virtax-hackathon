//! Whose fault was it? A version can end its own machine or keep our database busy, and to us that looks like
//! a failure of the platform. So we look whether the plain new app can be built and tested now (spec 05,
//! "Whose fault is it?").

use super::Updates;
use super::asking::{Question, Says};
use super::new_app::owner_checks;
use super::record::{Going, Halt, not_now};
use super::tries::id_from;
use super::worlds::{App, Wanted, people_of};
use crate::plan::{Event, VersionEvent};
use yours_core::ids::{PointId, UpdateId, VersionId};
use yours_core::ports::fleet::NewBuild;
use yours_core::ports::updates::NewRelease;
use yours_core::serves::Serves;
use yours_core::text::Invalid;
use yours_core::version::UpdateRecord;

/// A go at a try, or a round of tests, that is written down already.
pub(super) struct Begun<'a> {
    pub version: &'a VersionId,
    /// What the go can have built. A round has built nothing.
    pub made: Option<&'a VersionId>,
    /// Takes it off again.
    pub given_back: VersionEvent,
}

/// The ID of the clean point that a look makes. It is the version of nobody, and has no row in the ledger.
pub(super) fn look_of(update: &UpdateId) -> Result<VersionId, Invalid> {
    id_from(&format!("{update}/look"))
}

/// The new main app without any wish, with the new data, for everybody of these checks.
pub(super) fn plain_new_app<'a>(
    release: &'a NewRelease,
    point: PointId,
    questions: &[Question],
) -> Wanted<'a> {
    Wanted {
        app: App {
            point,
            serves: Serves::Everyone {
                release: release.id.clone(),
            },
        },
        people: people_of(questions.iter().map(|one| &one.check)),
        new: Some(release),
    }
}

impl Updates {
    /// Something that came to no end counts only if the version can have caused it, and the plain new app has
    /// no trouble now.
    pub(super) async fn settle(
        &self,
        going: &mut Going,
        begun: Begun<'_>,
        ended: Result<(), Halt>,
    ) -> Result<(), Halt> {
        let halt = match ended {
            Ok(()) => return Ok(()),
            Err(Halt::Unclear(why)) => {
                if self.new_app_works(&going.record, begun.made).await {
                    return Err(Halt::NotNow(why));
                }
                Halt::NotNow(why)
            }
            Err(halt @ (Halt::NotNow(_) | Halt::Stop(_))) => halt,
        };
        self.give_back(going, begun).await;
        Err(halt)
    }

    async fn give_back(&self, going: &mut Going, begun: Begun<'_>) {
        // The failure can have been a save that was done, and nobody said so.
        if let Ok(Some(record)) = self.going_on().await {
            going.record = record;
        }
        let event = Event::Version(begun.version.clone(), begun.given_back);
        // If this fails too, it stays used, as after a crash.
        let _ = self.tell(going, &[event]).await;
    }

    /// `false`: something in it failed, whatever that was. It decides nothing about the new app, which has
    /// passed the same checks before.
    async fn new_app_works(&self, record: &UpdateRecord, made: Option<&VersionId>) -> bool {
        let looked = self.look(record, made).await;
        // Also after a failure. If this fails too, the next look or the clearing up does it.
        let left = self.clear_look(record).await;
        looked.is_ok() && left.is_ok()
    }

    async fn look(&self, record: &UpdateRecord, made: Option<&VersionId>) -> Result<(), Halt> {
        // The machines of the version could take the room, and an earlier look can have been cut off.
        self.clear_look(record).await?;
        if let Some(made) = made {
            self.retire_version(made).await?;
        }
        let release = self.release(&record.to).await?;
        let base = self.base(&record.to).await?;
        let build = NewBuild {
            version: look_of(&record.id).map_err(not_now)?,
            parent: base.ok_or_else(|| not_now("the new release has no base"))?,
            files: vec![],
        };
        let point = self.parts.fleet.publish(&build).await.map_err(not_now)?;
        let questions = owner_checks(&release);
        let wanted = plain_new_app(&release, point, &questions);
        let world = self.world(record, &wanted).await.map_err(not_now)?;
        match self.ask(&world, 1, &questions).await.map_err(not_now)? {
            Says::Passed => self.looks_quick(&world, &wanted.people).await,
            Says::Failed(_) | Says::Silent(_) | Says::Unsure { .. } => {
                Err(not_now("the new app does not pass now"))
            }
        }
    }

    async fn clear_look(&self, record: &UpdateRecord) -> Result<(), Halt> {
        self.retire_worlds(&record.id).await.map_err(not_now)?;
        let look = look_of(&record.id).map_err(not_now)?;
        self.retire_version(&look).await
    }
}
