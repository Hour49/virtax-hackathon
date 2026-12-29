//! From a frozen check to a change that passes it.

use super::app::{App, read_change};
use super::frozen::{FrozenCheck, place};
use super::question::AboutCode;
use super::rebuild::made_by;
use super::steps::{Asked, Done, Job, LAST_TRY, Stop, Unusable, later, used_up};
use super::{No, NotUsable};
use crate::owner::ForOwner;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use yours_core::formats::change::{Change, FilePath};
use yours_core::formats::check::{Check, FailureReason};
use yours_core::ids::{FamilyId, Hash};
use yours_core::ports::model::Question;
use yours_core::ports::versions::{CheckRun, StepRun, TEXT_FIELD};
use yours_core::serves::AppVersion;
use yours_core::version::{MadeBy, VersionRecord, WishState};

/// The AI reads this before a failure that is not about its own wish.
const EARLIER: &str =
    "This part of the test belongs to an earlier wish. It worked before your change.\n";

/// A change that passed every check, twice.
#[derive(Serialize, Deserialize)]
pub(super) struct Built {
    pub change: Change,
    /// Every changed file, as it is after the change.
    pub files: BTreeMap<FilePath, Hash>,
    pub made_by: MadeBy,
}

/// A check that a change has to pass, with what the AI reads before its failure and with the family that
/// it was made for.
type Must<'a> = (&'static str, &'a FamilyId, &'a Check);

impl Job {
    /// One try. Its question gets the names of the check, and nothing else of it.
    pub(super) async fn code(
        &self,
        app: &App,
        check: &FrozenCheck,
        last: Option<Unusable>,
        try_number: u8,
    ) -> Result<Done, Stop> {
        let Asked { wish, settings } = &self.asked;
        let earlier = self.earlier().await?;
        let earlier = earlier
            .iter()
            .map(|(family, check)| (EARLIER, family, check));
        let own = ("", &wish.family, check.check());
        let checks: Vec<Must<'_>> = [own].into_iter().chain(earlier).collect();

        self.save(WishState::Building).await?;
        let (answer, why) = match last {
            Some(Unusable { answer, why }) => (answer, Some(why)),
            None => (None, None),
        };
        let about = AboutCode {
            files: &app.files,
            told: self.told(app).await?,
            names: check.names(),
            family: &wish.family,
            role: Some(wish.role),
            words: &wish.words,
            earlier: answer,
            happened: why,
        };
        let question = about.question(settings, try_number);
        let answer = match self.ask(app, &question, "Make a smaller change.").await? {
            Ok(answer) => answer,
            Err(done) => return Ok(done),
        };
        let built = match self.build(app, &checks, &question, &answer).await {
            // No other try comes, so the owner has to see that the check was refused.
            Err(Stop::NotTyped { why }) if try_number == LAST_TRY => {
                let reason = ForOwner::NoTextField;
                Err(Stop::No(No::Owner { reason, why }))
            }
            Err(Stop::NotTyped { .. }) => Err(NotUsable(TEXT_FIELD.to_owned()).into()),
            built => built,
        };
        used_up(built.map(Done::Built), answer)
    }

    /// From an answer to a change that passed.
    async fn build(
        &self,
        app: &App,
        checks: &[Must<'_>],
        question: &Question,
        answer: &str,
    ) -> Result<Built, Stop> {
        let (change, changed) = read_change(answer, &app.files)?;
        self.save(WishState::Checking).await?;
        // Each check once, and only if all of them pass, a second time.
        for (note, family, check) in checks.iter().chain(checks) {
            let run = self.run(app, &changed, family, check).await?;
            let passed = run.passed(check);
            // Nothing else keeps that it ran, and what it said.
            let (wish, own, steps) = (&self.asked.wish.version, note.is_empty(), run.steps.len());
            let try_number = question.try_number;
            tracing::info!(%wish, try_number, own, steps, passed, "a test ran with the change");
            if !passed {
                let is_last_try = try_number == LAST_TRY;
                return Err(what_failed(&run, note, is_last_try));
            }
        }
        let files = changed.iter();
        let files = files.map(|file| (file.path.clone(), Hash::of(&file.content)));
        Ok(Built {
            change,
            files: files.collect(),
            made_by: made_by(question),
        })
    }

    /// The checks of the wishes that this one is built on, the parent's first, each with its own family.
    pub(super) async fn earlier(&self) -> Result<Vec<(FamilyId, Check)>, Stop> {
        let mut checks = Vec::new();
        let mut version = self.asked.wish.parent.clone();
        while let AppVersion::Wish(id) = version {
            let row = self.tools.ports.ledger.version(&id).await.map_err(later)?;
            let Some(VersionRecord {
                family,
                parent,
                build: Some(build),
                ..
            }) = row
            else {
                // Without its check, a change that breaks this wish would pass.
                return Err(Stop::No(if checks.is_empty() {
                    No::Updated
                } else {
                    let reason = ForOwner::EarlierCheck;
                    let why = format!("The check of the earlier wish {id} is gone.");
                    No::Owner { reason, why }
                }));
            };
            checks.push((family, build.check.to_run().clone()));
            version = parent;
        }
        Ok(checks)
    }
}

/// The first step that failed, with what the page showed. It does not say what was expected.
fn what_failed(run: &CheckRun, note: &str, is_last_try: bool) -> Stop {
    let failure = run.steps.iter().find_map(|step| match step {
        StepRun::Failed(failure) => Some(failure),
        StepRun::Passed | StepRun::NotReached => None,
    });
    match failure {
        // The check can be at fault, too: without the wish, a missing link can hide it. A person has to look.
        Some(failure) if is_last_try && failure.reason == FailureReason::AmbiguousTarget => {
            let place = place(failure);
            let why = format!("{note}{place}: more than one thing on the page fits.");
            let reason = ForOwner::MoreThanOneFits;
            Stop::No(No::Owner { reason, why })
        }
        Some(failure) => NotUsable(format!("{note}{}", json!(failure))).into(),
        None => later("a run neither passed nor failed"),
    }
}
