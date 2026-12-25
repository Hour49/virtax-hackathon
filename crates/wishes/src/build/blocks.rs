//! What a check does not notice: the change without one of its blocks, and the wish's own check once more.

use super::No;
use super::NotNoticed;
use super::app::{App, sources};
use super::frozen::FrozenCheck;
use super::owner_checks::OwnerChecks;
use super::steps::{Job, Stop};
use crate::change::apply;
use serde::{Deserialize, Serialize};
use yours_core::formats::change::{Block, Change, SourceFile};

/// Each block costs a test world.
const MOST: u8 = 8;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Missed {
    pub not_noticed: Vec<NotNoticed>,
    pub not_looked_at: Vec<u8>,
    /// Older rows don't have it.
    #[serde(default)]
    pub owner_checks: OwnerChecks,
}

impl Job {
    /// And what the owner's checks say. It is information, too, and comes after all runs of the wish's own check.
    pub(super) async fn missed(
        &self,
        app: &App,
        check: &FrozenCheck,
        change: &Change,
    ) -> Result<Missed, Stop> {
        let files = sources(&app.files);
        let mut missed = Missed::default();
        let mut most = MOST;
        for (number, block) in (1..).zip(change.as_slice()) {
            if number > most {
                missed.not_looked_at.push(number);
                continue;
            }
            let (rest, with) = without(&files, change.as_slice(), number);
            // That is the app without the wish, and there the check fails.
            if rest.is_empty() {
                continue;
            }
            let run = self.run(app, &rest, &self.asked.wish.family, check.check());
            match run.await {
                Ok(run) if run.passed(check.check()) => {
                    let (Block::Edit { file, .. } | Block::New { file, .. }) = block;
                    missed.not_noticed.push(NotNoticed {
                        block: number,
                        file: file.clone(),
                        with,
                    });
                }
                // Whatever goes wrong without the block shows that the check needs it.
                Ok(_)
                | Err(Stop::Unusable(_) | Stop::NotTyped { .. } | Stop::No(No::Owner { .. })) => {}
                Err(stop @ Stop::Left { .. }) => return Err(stop),
                // The list is only information, so our own trouble does not stop the wish.
                Err(
                    stop @ (Stop::No(_)
                    | Stop::Later { .. }
                    | Stop::Visit { .. }
                    | Stop::NoAnswer { .. }),
                ) => {
                    let (wish, kind) = (&self.asked.wish.version, stop.kind());
                    tracing::warn!(%wish, block = number, kind, "nobody looks at this block");
                    missed.not_looked_at.push(number);
                    most = 0;
                }
            }
        }
        missed.owner_checks = self.owner_checks(app, change).await?;
        Ok(missed)
    }
}

/// The changed files without this block, and without the later ones that do not fit any more. Those are
/// named, too.
fn without(files: &[SourceFile], blocks: &[Block], number: u8) -> (Vec<SourceFile>, Vec<u8>) {
    let mut rest: Vec<(u8, Block)> = (1..).zip(blocks.iter().cloned()).collect();
    rest.retain(|(this, _)| *this != number);
    let mut with = Vec::new();
    loop {
        let blocks: Vec<_> = rest.iter().map(|(_, block)| block.clone()).collect();
        match apply(files, &blocks) {
            Ok(changed) => return (changed, with),
            // Its place counts from 1.
            Err(misfit) => with.push(rest.remove(misfit.block - 1).0),
        }
    }
}
