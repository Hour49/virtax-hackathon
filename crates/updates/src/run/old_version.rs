//! May people stay on their old version? One round of its test with the new data.

use super::Updates;
use super::asking::who_failed;
use super::record::{Going, Halt, not_now};
use crate::plan::{Event, VersionEvent, rounds};
use yours_core::ids::{BuildHash, VersionId};

impl Updates {
    pub(super) async fn test_old_version(
        &self,
        going: &mut Going,
        id: &VersionId,
        build: &BuildHash,
    ) -> Result<(), Halt> {
        let about = |event| [Event::Version(id.clone(), event)];
        let begins = about(VersionEvent::TestsBegin {
            build: build.clone(),
            round: rounds(&going.record, id, build) + 1,
        });
        self.tell(going, &begins).await.map_err(not_now)?;

        let (old, release) = (self.row(id).await?, self.release(&going.record.to).await?);
        let test = &self.parts.old_with_new;
        match test.test(&going.record.id, &old, &release).await {
            Ok(Some(safety)) => {
                let found = about(VersionEvent::OldVersion {
                    build: build.clone(),
                    safety,
                });
                self.tell(going, &found).await.map_err(not_now)
            }
            // Nobody knows. The next round asks again, if there is one.
            Ok(None) => Ok(()),
            Err(error) => who_failed(error).map(|_| ()).map_err(Halt::NotNow),
        }
    }
}
