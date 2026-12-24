//! May people stay on their old version? One round of its test with the new data.

use super::Updates;
use super::asking::{Blame, blame};
use super::look::Begun;
use super::record::{Going, Halt, not_now};
use crate::plan::{Event, VersionEvent, rounds};
use yours_core::ids::{BuildHash, VersionId};
use yours_core::version::OldVersionSafety;

impl Updates {
    pub(super) async fn test_old_version(
        &self,
        going: &mut Going,
        id: &VersionId,
        build: &BuildHash,
    ) -> Result<(), Halt> {
        let round = rounds(&going.record, id, build) + 1;
        let ended = self.look_at_old(going, id, build, round).await;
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
    ) -> Result<(), Halt> {
        let about = |event| [Event::Version(id.clone(), event)];
        let begins = about(VersionEvent::TestsBegin {
            build: build.clone(),
            round,
        });
        self.tell(going, &begins).await.map_err(not_now)?;

        let (old, release) = (self.row(id).await?, self.release(&going.record.to).await?);
        let test = &self.parts.old_with_new;
        let safety = match test.test(&going.record.id, &old, &release).await {
            Ok(safety) => safety,
            Err(error) => match blame(error) {
                Blame::TheCode { .. } => Some(OldVersionSafety::Unsafe),
                Blame::Nobody { .. } => None,
                Blame::Us { why } => return Err(Halt::Unclear(why)),
            },
        };
        // Without an answer, the next round asks again, if there is one.
        let Some(safety) = safety else {
            return self.server_is_quick(going).await;
        };
        let found = about(VersionEvent::OldVersion {
            build: build.clone(),
            safety,
        });
        self.tell(going, &found).await.map_err(not_now)
    }
}
