//! May people stay on their old version? One round of its test with the new data.

use super::Updates;
use super::asking::{Blame, blame};
use super::look::Begun;
use super::record::{Going, Halt, not_now};
use crate::plan::result;
use crate::plan::{Event, VersionEvent, rounds};
use futures_util::future::{AbortHandle, AbortRegistration, Abortable};
use std::sync::{Mutex, MutexGuard, PoisonError};
use yours_core::ids::{BuildHash, VersionId};
use yours_core::version::{OldVersionSafety, VersionResult};

/// The round that is going on, from before it is stored until its answer is stored. The row can't say that: in the
/// last round, `plan::work` names the test no more.
#[derive(Default)]
pub(super) struct OldTest(Mutex<Option<(VersionId, AbortHandle)>>);

struct IsRunning<'a>(&'a OldTest);

impl Drop for IsRunning<'_> {
    fn drop(&mut self) {
        *self.0.running() = None;
    }
}

impl OldTest {
    fn running(&self) -> MutexGuard<'_, Option<(VersionId, AbortHandle)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begins(&self, id: &VersionId, ends: AbortHandle) -> IsRunning<'_> {
        *self.running() = Some((id.clone(), ends));
        IsRunning(self)
    }

    pub fn is_running(&self, id: &VersionId) -> bool {
        self.running().as_ref().is_some_and(|(of, _)| of == id)
    }

    /// After the owner's yes, its people go to a new version, or one can be built for them.
    pub fn ends_if_needless(&self, going: &Going) {
        if let Some((id, ends)) = &*self.running()
            && matches!(
                result(&going.record, &going.versions, id),
                None | Some(VersionResult::Passed)
            )
        {
            ends.abort();
        }
    }
}

impl Updates {
    pub(super) async fn test_old_version(
        &self,
        going: &mut Going,
        id: &VersionId,
        build: &BuildHash,
    ) -> Result<(), Halt> {
        let round = rounds(&going.record, id, build) + 1;
        let (ends, may_end) = AbortHandle::new_pair();
        let _running = self.old_test.begins(id, ends);
        let ended = self.look_at_old(going, id, build, round, may_end).await;
        let begun = Begun {
            version: id,
            made: None,
            given_back: VersionEvent::RoundGivenBack {
                build: build.clone(),
                round,
            },
        };
        self.settle(going, begun, ended).await
    }

    async fn look_at_old(
        &self,
        going: &mut Going,
        id: &VersionId,
        build: &BuildHash,
        round: u8,
        may_end: AbortRegistration,
    ) -> Result<(), Halt> {
        let about = |event| [Event::Version(id.clone(), event)];
        let begins = about(VersionEvent::TestsBegin {
            build: build.clone(),
            round,
        });
        self.tell(going, &begins).await.map_err(not_now)?;

        let (old, release) = (self.row(id).await?, self.release(&going.record.to).await?);
        let test = async {
            let test = &self.parts.old_with_new;
            let safety = match test.test(&going.record.id, &old, &release).await {
                Ok(safety) => safety,
                Err(error) => match blame(error) {
                    Blame::TheCode { .. } => Some(OldVersionSafety::Unsafe),
                    Blame::Nobody { .. } | Blame::TheCheck { .. } => None,
                    Blame::Us { why } => return Err(Halt::Unclear(why)),
                },
            };
            if safety.is_none() {
                self.server_is_quick(going).await?;
            }
            Ok(safety)
        };
        let Ok(tested) = Abortable::new(test, may_end).await else {
            // Nobody needs it any more. We ended it, so the round does not count.
            self.retire_worlds(&going.record.id)
                .await
                .map_err(not_now)?;
            let given_back = about(VersionEvent::RoundGivenBack {
                build: build.clone(),
                round,
            });
            return self.tell(going, &given_back).await.map_err(not_now);
        };
        // Without an answer, the next round asks again, if there is one.
        let Some(safety) = tested? else {
            return Ok(());
        };
        let found = about(VersionEvent::OldVersion {
            build: build.clone(),
            safety,
        });
        self.tell(going, &found).await.map_err(not_now)
    }
}
