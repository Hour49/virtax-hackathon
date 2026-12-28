//! The plan of a wish, and what its steps do. All that a step knows is the input and what the done steps
//! say.

use super::answer::Known;
use super::app::{App, Start, as_text, read};
use super::blocks::Missed;
use super::cards::Cards;
use super::code::Built;
use super::frozen::{self, FrozenCheck};
use super::question::{AboutCheck, Told};
use super::{Checked, End, NewWish, No, NotUsable, NotYet, Settings, Tools};
use crate::kind::{HasKind, Kind};
use crate::owner::ForOwner;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::files::{MadeOf, NoWay, files_of, made_of};
use yours_core::ids::{OperationId, PersonId, ReleaseId};
use yours_core::operation::{Found, Made, Outcome, PlannedStep, RunError, SoFar, Step, StepError};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::{Change, change_version};
use yours_core::ports::model::{ModelError, Question};
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::ReleaseError;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{Sharing, VersionRecord, WishState};

/// The input of the operation. A wish goes on with the settings that it began with, or the same question
/// would be a new one and cost again.
#[derive(Serialize, Deserialize)]
pub(super) struct Asked {
    pub wish: NewWish,
    pub settings: Settings,
}

impl NewWish {
    /// The whole row of a wish that is not built yet.
    pub(super) fn row(&self, state: WishState) -> VersionRecord {
        let wish = self.clone();
        VersionRecord {
            id: wish.version,
            parent: wish.parent,
            family: wish.family,
            author: wish.author,
            words: wish.words,
            state,
            sharing: Sharing::Private,
            cannot_start: false,
            build: None,
        }
    }
}

/// One wish at work.
pub(super) struct Job {
    pub tools: Arc<Tools>,
    pub asked: Asked,
    plan: Plan,
}

/// What a step is for. The number is the one of the try.
#[derive(Clone, Copy)]
enum Does {
    App,
    Okay(u8),
    Check(u8),
    Code(u8),
    Blocks,
    Cards,
}

/// "Is it okay?", the check and the code have as many tries each.
pub const LAST_TRY: u8 = 3;

/// So many wishes can stand on each other, with the new one. An update tests each of them with the checks of all that
/// it stands on, each in a world of its own: for 32 that is 528 worlds. Only a first build has this limit, because in
/// an update it would leave people behind. A starting value.
const MOST_ON_EACH_OTHER: usize = 32;

/// Every step that a wish can have.
const STEPS: [(&str, Does); 12] = [
    ("app", Does::App),
    ("okay-1", Does::Okay(1)),
    ("okay-2", Does::Okay(2)),
    ("okay-3", Does::Okay(LAST_TRY)),
    ("check-1", Does::Check(1)),
    ("check-2", Does::Check(2)),
    ("check-3", Does::Check(LAST_TRY)),
    ("code-1", Does::Code(1)),
    ("code-2", Does::Code(2)),
    ("code-3", Does::Code(LAST_TRY)),
    ("blocks", Does::Blocks),
    ("cards", Does::Cards),
];

/// Which of them it has. An open wish goes on with the ones that it was taken with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Plan {
    Today,
    /// Before "Is it okay?" was asked.
    BeforeOkay,
    /// Before that, and before the AI said what it decided.
    BeforeCards,
}

impl Plan {
    /// From the names in the ledger. If they are those of no plan, the runner says so: a wish with only some of the steps
    /// `okay-…` is one of today that misses the others, and never one that nobody has to ask about.
    pub(super) fn of(planned: &[PlannedStep]) -> Self {
        let has = |does: fn(&Does) -> bool| {
            let mut names = STEPS.iter().filter(|(_, it)| does(it));
            names.any(|(name, _)| planned.iter().any(|step| step.name == *name))
        };
        if has(|it| matches!(it, Does::Okay(_))) {
            Self::Today
        } else if has(|it| matches!(it, Does::Cards)) {
            Self::BeforeOkay
        } else {
            Self::BeforeCards
        }
    }

    pub(super) fn asks_if_okay(self) -> bool {
        self == Self::Today
    }

    fn has(self, does: Does) -> bool {
        match does {
            Does::Okay(_) => self.asks_if_okay(),
            Does::Cards => self != Self::BeforeCards,
            Does::App | Does::Check(_) | Does::Code(_) | Does::Blocks => true,
        }
    }

    pub(super) fn steps(self, tools: &Arc<Tools>, asked: Asked) -> Vec<Box<dyn Step>> {
        let tools = Arc::clone(tools);
        let plan = self;
        let job = Arc::new(Job { tools, asked, plan });
        let step = |(name, does)| -> Box<dyn Step> {
            let job = Arc::clone(&job);
            Box::new(WishStep { job, name, does })
        };
        let its = STEPS.into_iter().filter(|(_, does)| self.has(*does));
        its.map(step).collect()
    }
}

/// What a done step says, as the ledger keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Done {
    /// It was not needed any more.
    Skipped,
    App(App),
    /// The wish may be done.
    Okay,
    Frozen(#[serde(deserialize_with = "frozen::from_done_step")] FrozenCheck),
    Unusable(Unusable),
    Built(Built),
    Missed(Missed),
    Cards(Cards),
    No(No),
}

/// An answer that used up its try.
#[derive(Serialize, Deserialize)]
pub(super) struct Unusable {
    /// `None`: there was none, or it was cut off.
    pub answer: Option<String>,
    pub why: String,
}

/// Why a step does not get to its end.
pub(super) enum Stop {
    /// The try is used up.
    Unusable(NotUsable),
    /// The wish has ended.
    No(No),
    /// The change built a field so that the check cannot be used. Another change can repair that.
    NotTyped { why: String },
    /// Our own side is in trouble. No try is used.
    Later { kind: Kind, why: String },
    /// The same, but the same run may go well the next time.
    Visit { kind: Kind, why: String },
    /// The same again, but a version can cause it on purpose.
    NoAnswer { kind: Kind, why: String },
    /// A test world can still be there. No wish ends before it is gone.
    Left { kind: Kind, why: String },
}

pub(super) fn later(error: impl HasKind + ToString) -> Stop {
    let (kind, why) = (error.kind(), error.to_string());
    Stop::Later { kind, why }
}

pub(super) fn no_answer(error: impl HasKind + ToString) -> Stop {
    let (kind, why) = (error.kind(), error.to_string());
    Stop::NoAnswer { kind, why }
}

pub(super) fn left(error: impl HasKind + ToString) -> Stop {
    let (kind, why) = (error.kind(), error.to_string());
    Stop::Left { kind, why }
}

impl Stop {
    fn why(self) -> String {
        match self {
            Self::Unusable(NotUsable(why))
            | Self::NotTyped { why }
            | Self::Later { why, .. }
            | Self::Visit { why, .. }
            | Self::NoAnswer { why, .. }
            | Self::Left { why, .. } => why,
            Self::No(no) => no.to_string(),
        }
    }

    pub(super) fn kind(&self) -> Kind {
        match self {
            Self::Later { kind, .. }
            | Self::Visit { kind, .. }
            | Self::NoAnswer { kind, .. }
            | Self::Left { kind, .. } => kind,
            // These end a try or the wish. Only the owner's checks bring one here: they end nothing.
            Self::Unusable(_) | Self::No(_) | Self::NotTyped { .. } => "builder: no end for a try",
        }
    }
}

impl From<NotUsable> for Stop {
    fn from(why: NotUsable) -> Self {
        Self::Unusable(why)
    }
}

impl From<FleetError> for Stop {
    fn from(error: FleetError) -> Self {
        match error {
            FleetError::NotBuilt => Self::No(No::Updated),
            FleetError::Full
            | FleetError::StillStarting
            | FleetError::CannotStart { .. }
            | FleetError::OtherBase
            | FleetError::Platform(_)
            | FleetError::Ledger(_) => later(error),
        }
    }
}

/// Where a wish stands. What was wrong with a check is forgotten once one is frozen, so it has no way into
/// a question about the code.
enum Stand {
    New,
    /// Nobody has said yet that the wish is okay. The answers that were none are left out, so no later question can have
    /// them. A wish that stays here is never built.
    NotJudged {
        app: App,
    },
    /// `last` is the last answer about the check.
    Read {
        app: App,
        last: Option<Unusable>,
    },
    /// `last` is the last answer about the code.
    Frozen {
        app: App,
        check: FrozenCheck,
        last: Option<Unusable>,
    },
    Built {
        app: App,
        check: FrozenCheck,
        built: Built,
        missed: Missed,
        cards: Cards,
    },
    Ended(No),
}

/// What the steps before say is no stand of a wish.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct Unread(String);

impl HasKind for Unread {
    fn kind(&self) -> Kind {
        "ledger: what the steps say can't be read"
    }
}

impl Stand {
    /// `made` is what the step with this name says. `None`: it is not done yet.
    fn read<'a>(plan: Plan, made: impl Fn(&str) -> Option<&'a Made>) -> Result<Self, Unread> {
        let mut stand = Self::New;
        for (name, _) in STEPS {
            let Some(made) = made(name) else { continue };
            let done =
                Done::deserialize(made).map_err(|error| Unread(format!("{name}: {error}")))?;
            let next = stand.after(plan, done);
            stand =
                next.ok_or_else(|| Unread(format!("{name} does not fit to the steps before it")))?;
        }
        Ok(stand)
    }

    /// A wish from before "Is it okay?" goes straight to its test.
    fn begun(plan: Plan, app: App) -> Self {
        if plan.asks_if_okay() {
            Self::NotJudged { app }
        } else {
            Self::Read { app, last: None }
        }
    }

    /// `None` if no step can say this here.
    fn after(self, plan: Plan, done: Done) -> Option<Self> {
        Some(match (self, done) {
            (stand, Done::Skipped) | (stand @ Self::NotJudged { .. }, Done::Unusable(_)) => stand,
            (_, Done::No(no)) => Self::Ended(no),
            (Self::New, Done::App(app)) => Self::begun(plan, app),
            (Self::NotJudged { app }, Done::Okay) => Self::Read { app, last: None },
            (Self::Read { app, .. }, Done::Unusable(last)) => Self::Read {
                app,
                last: Some(last),
            },
            (Self::Read { app, .. }, Done::Frozen(check)) => Self::Frozen {
                app,
                check,
                last: None,
            },
            (Self::Frozen { app, check, .. }, Done::Unusable(last)) => Self::Frozen {
                app,
                check,
                last: Some(last),
            },
            (Self::Frozen { app, check, .. }, Done::Built(built)) => Self::Built {
                app,
                check,
                built,
                missed: Missed::default(),
                cards: Cards::default(),
            },
            (
                Self::Built {
                    app,
                    check,
                    built,
                    cards,
                    ..
                },
                Done::Missed(missed),
            ) => Self::Built {
                app,
                check,
                built,
                missed,
                cards,
            },
            (
                Self::Built {
                    app,
                    check,
                    built,
                    missed,
                    ..
                },
                Done::Cards(cards),
            ) => Self::Built {
                app,
                check,
                built,
                missed,
                cards,
            },
            _ => return None,
        })
    }
}

struct WishStep {
    job: Arc<Job>,
    name: &'static str,
    does: Does,
}

/// The steps of a new wish.
pub(super) fn plan(tools: &Arc<Tools>, asked: Asked) -> Vec<Box<dyn Step>> {
    Plan::Today.steps(tools, asked)
}

impl WishStep {
    /// The wish waits. The runner keeps only a text, and nobody may log that, so the log hears the kind here.
    fn waits(&self, stop: Stop) -> StepError {
        let wish = &self.job.asked.wish.version;
        tracing::warn!(%wish, step = self.name, kind = stop.kind(), "our own side is in trouble");
        unknown(stop.why())
    }
}

impl Step for WishStep {
    fn name(&self) -> &str {
        self.name
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            let stand = Stand::read(self.job.plan, |name| so_far.made(name));
            let stand = stand.map_err(|error| self.waits(later(error)))?;
            let done = match self.job.work(self.does, stand).await {
                Ok(done) => done,
                Err(Stop::No(no)) => Done::No(no),
                Err(stop) => return Err(self.waits(stop)),
            };
            serde_json::to_value(&done).map_err(|error| self.waits(later(error)))
        })
    }

    /// A step can always be repeated. It removes the test worlds of the time before, and the same
    /// question gets the answer that was kept.
    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async { Ok(Found::RunAgain) })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async {
            let mut undone = self.job.remove_worlds().await;
            // This step wrote the row, and it is the last one to be undone.
            if undone.is_ok() && matches!(self.does, Does::App) {
                undone = self.job.save(WishState::NotBuilt).await;
            }
            undone.map_err(|stop| self.waits(stop))
        })
    }
}

/// The operation stays open. After `Failed` it would be undone, and the reason forgotten.
fn unknown(why: impl ToString) -> StepError {
    let why = why.to_string();
    StepError::Unknown { why }
}

impl Job {
    async fn work(&self, does: Does, stand: Stand) -> Result<Done, Stop> {
        // After a crash, a test world of this wish can still be there. It goes before the question, or
        // trouble with that one would keep it for as long as the wish waits.
        self.remove_worlds().await?;
        match (does, stand) {
            (Does::App, _) => self.app().await.map(Done::App),
            (Does::Okay(number), Stand::NotJudged { app }) => self.is_okay(&app, number).await,
            (Does::Check(number), Stand::Read { app, last }) => {
                self.check(&app, last, number).await
            }
            (Does::Code(number), Stand::Frozen { app, check, last }) => {
                self.code(&app, &check, last, number).await
            }
            (
                Does::Blocks,
                Stand::Built {
                    app, check, built, ..
                },
            ) => {
                let missed = self.missed(&app, &check, &built.change).await;
                missed.map(Done::Missed)
            }
            (Does::Blocks, _) => {
                self.save(WishState::NotBuilt).await?;
                Ok(Done::Skipped)
            }
            (
                Does::Cards,
                Stand::Built {
                    app, check, built, ..
                },
            ) => {
                let records = &check.names().records;
                let cards = self.cards(&app, records, &built.change).await;
                cards.map(Done::Cards)
            }
            (Does::Okay(_) | Does::Check(_) | Does::Code(_) | Does::Cards, _) => Ok(Done::Skipped),
        }
    }

    /// Changes only the state. Who shares or marks it meanwhile is no business of the builder, and a row
    /// that has a build is no wish any more that somebody works on.
    pub(super) async fn save(&self, state: WishState) -> Result<(), Stop> {
        let row = self.asked.wish.row(state);
        let ledger = &self.tools.ports.ledger;
        let Some(there) = ledger.version(&row.id).await.map_err(later)? else {
            return ledger.replace_version(None, &row).await.map_err(later);
        };
        let becomes = |now: &VersionRecord| {
            now.build.is_none().then(|| VersionRecord {
                state,
                ..now.clone()
            })
        };
        let changed = change_version(&**ledger, there, becomes).await;
        match changed.map_err(later)? {
            Change::Stored => Ok(()),
            Change::NotNeeded(_) => Err(later("the wish is a version already")),
        }
    }

    async fn app(&self) -> Result<App, Stop> {
        // The data service finds the family of a version in its row.
        self.save(WishState::Asked).await?;
        let ports = &self.tools.ports;
        let live = ports.release.live(&World::Live).await.map_err(later)?;
        let release = live.release;
        // After an update, a person can stay on a version for the older release. The test school and all that
        // comes later are for the live one.
        if let AppVersion::Wish(id) = &self.asked.wish.parent {
            let parent = ports.ledger.version(id).await.map_err(later)?;
            let build = parent.and_then(|parent| parent.build);
            if build.is_some_and(|build| build.release != release) {
                return Err(Stop::No(No::WaitsForUpdate));
            }
        }
        let base = ports.ledger.base(&release).await.map_err(later)?;
        let school = base.ok_or(FleetError::NotBuilt)?.school;
        // If one of them is gone, nobody pays for a question.
        self.earlier().await?;
        let made_of = self.made_of(&release).await?;
        let owner = |reason, why| Stop::No(No::Owner { reason, why });
        // Nothing of any wish is in this machine. So if virtax refuses its start, that is about us, and the wish waits.
        let lease = ports.fleet.workspace(&made_of.main).await?;
        let main = match read(ports, lease).await {
            // It has a link in it, say, or a file of another kind.
            Err(PlatformError::Refused { why }) => return Err(owner(ForOwner::AppNotRead, why)),
            main => main.map_err(later)?,
        };
        let files = files_of(main, &made_of.builds)
            .map_err(|error| owner(ForOwner::BelowHasOtherFiles, error.to_string()))?;
        let files = as_text(files).map_err(|NotUsable(why)| owner(ForOwner::AppFiles, why))?;
        Ok(App {
            release,
            parent: made_of.point().clone(),
            school,
            files,
            start: Some(made_of.into()),
        })
    }

    /// What the files of the parent are made of. Its own machine could say anything about them, because somebody's
    /// wish runs there.
    async fn made_of(&self, release: &ReleaseId) -> Result<MadeOf, Stop> {
        let parent = &self.asked.wish.parent;
        let made_of = made_of(&*self.tools.ports.ledger, parent, release).await;
        let made_of = made_of.map_err(|error| match error {
            NoWay::Ledger(error) => later(error),
            NoWay::NoBase(_) => Stop::No(No::Updated),
            // An update has built the parent again. It never does that with one below it alone.
            NoWay::NotBuilt(id) if *parent == AppVersion::Wish(id.clone()) => Stop::No(No::Updated),
            error @ NoWay::NotBuilt(_) => {
                let (reason, why) = (ForOwner::BelowIsGone, error.to_string());
                Stop::No(No::Owner { reason, why })
            }
        })?;
        let below = made_of.builds.len();
        if below >= MOST_ON_EACH_OTHER {
            let why = format!(
                "It would stand on {below} other wishes, and at most {MOST_ON_EACH_OTHER} can stand on each other."
            );
            let reason = ForOwner::TooManyBelow;
            return Err(Stop::No(No::Owner { reason, why }));
        }
        Ok(made_of)
    }

    /// What the test worlds start from. A row of an older program doesn't say that. Then the ledger has to, and only if
    /// the parent still has the build that the files are from: another one can name other files. These have to be the ones
    /// of the ledger, too, or the tests would run with other files than people get.
    pub(super) async fn start_of(&self, app: &App) -> Result<Start, Stop> {
        if let Some(start) = &app.start {
            return Ok(start.clone());
        }
        let made_of = self.made_of(&app.release).await?;
        if *made_of.point() != app.parent || !app.has_all_of(&made_of) {
            return Err(Stop::No(No::Updated));
        }
        Ok(made_of.into())
    }

    /// The inner error: there is no answer, and the try is used up. `advice` is for one that got too long.
    pub(super) async fn ask(
        &self,
        app: &App,
        question: &Question,
        advice: &str,
    ) -> Result<Result<String, Done>, Stop> {
        // If that ends the wish, nobody has to pay for the answer first.
        self.start_of(app).await?;
        let why = match self.tools.ports.model.ask(question).await {
            Ok(reply) => return Ok(Ok(reply.text)),
            Err(ModelError::CutOff) => {
                let most = with_commas(self.asked.settings.max_answer_tokens);
                format!("The answer was cut off at {most} tokens. {advice}")
            }
            // As our own trouble, these would be paid again each time that the wish goes on.
            Err(ModelError::NoText | ModelError::TimedOut | ModelError::Lost { .. }) => {
                "There was no answer.".to_owned()
            }
            Err(
                error @ (ModelError::CapReached
                | ModelError::Busy
                | ModelError::Unavailable { .. }
                | ModelError::Refused { .. }),
            ) => return Err(later(error)),
        };
        Ok(Err(Done::Unusable(Unusable { answer: None, why })))
    }

    /// What an answer is held against in the release of this app. If nobody has written the release down, nobody has said
    /// that it renames a label.
    pub(super) async fn known(&self, app: &App) -> Result<Known, Stop> {
        let release = self.tools.ports.releases.release(&app.release).await;
        let (known, renames) = match release {
            Ok(release) => {
                let app = self.tools.in_contract(release.contract);
                (&app.known, release.label_renames)
            }
            // A first release can be like this: its image comes from the settings.
            Err(ReleaseError::Missing) => {
                tracing::info!(
                    release = %app.release,
                    "nobody has written this release down, so a wish hears the names of the first one"
                );
                (&self.tools.app.known, vec![])
            }
            // The only error with its text in the log: it is about the owner's own files, and nobody else says which one.
            Err(error @ (ReleaseError::Damaged { .. } | ReleaseError::Failed { .. })) => {
                tracing::warn!(release = %app.release, %error, "the release can't be read");
                return Err(later(error));
            }
        };
        known.in_release(renames).map_err(later)
    }

    /// What the AI hears about the app in this release.
    pub(super) async fn told(&self, app: &App) -> Result<&Told, Stop> {
        let app = self.tools.in_release(&app.release).await;
        Ok(&app.map_err(later)?.told)
    }

    async fn check(&self, app: &App, last: Option<Unusable>, try_number: u8) -> Result<Done, Stop> {
        let Asked { wish, settings } = &self.asked;
        let known = self.known(app).await?;
        let about = AboutCheck {
            files: &app.files,
            told: self.told(app).await?,
            known_names: known.names(),
            role: wish.role,
            words: &wish.words,
            last,
        };
        let question = about.question(settings, try_number);
        let answer = match self.ask(app, &question, "Write a shorter test.").await? {
            Ok(answer) => answer,
            Err(done) => return Ok(done),
        };
        let frozen = self.freeze(app, &known, &answer).await;
        used_up(frozen.map(Done::Frozen), answer)
    }

    /// From an answer to a check that counts.
    async fn freeze(&self, app: &App, known: &Known, answer: &str) -> Result<FrozenCheck, Stop> {
        let draft = known.draft(answer)?;
        self.save(WishState::Sorted).await?;
        let family = &self.asked.wish.family;
        let first = self.run(app, &[], family, &draft.check).await?;
        // A second run could not save it.
        draft.is_useful(&first)?;
        let second = self.run(app, &[], family, &draft.check).await?;
        let role = Some(self.asked.wish.role);
        let is_like_author = |person: &PersonId| self.tools.app.known.role(person) == role;
        Ok(FrozenCheck::freeze(draft, is_like_author, &first, &second)?)
    }
}

/// An answer that cannot be used is a result: the next try learns from it.
pub(super) fn used_up(ended: Result<Done, Stop>, answer: String) -> Result<Done, Stop> {
    match ended {
        Err(Stop::Unusable(NotUsable(why))) => Ok(Done::Unusable(Unusable {
            answer: Some(answer),
            why,
        })),
        ended => ended,
    }
}

/// How the operation ended, or why it did not.
pub(super) fn end(
    wish: &OperationId,
    plan: Plan,
    outcome: Result<Outcome, RunError>,
) -> Result<End, NotYet> {
    let made = match outcome {
        Ok(Outcome::Done(made)) => made,
        Ok(Outcome::StillOpen { step, why }) => {
            let why = match why {
                StepError::Unknown { why } | StepError::Failed { why } => why,
                StepError::Platform(error) => error.to_string(),
            };
            // The step has told the log.
            let why = format!("{step}: {why}");
            return Err(NotYet::Later { why });
        }
        // Somebody took it back by hand.
        Ok(Outcome::Undone { .. }) | Err(RunError::NotFound) => return Err(NotYet::NoSuchWish),
        Err(RunError::AlreadyRunning) => return Err(NotYet::Running),
        Err(RunError::Ledger(error)) => return Err(error.into()),
        Err(error @ (RunError::Stopped | RunError::SameName | RunError::OtherPlan)) => {
            return Err(super::later(wish, error));
        }
    };
    ended(wish, plan, |name| made.get(name))
}

/// What all steps of a done operation say together. `made` is what the step with this name says.
pub(super) fn ended<'a>(
    wish: &OperationId,
    plan: Plan,
    made: impl Fn(&str) -> Option<&'a Made>,
) -> Result<End, NotYet> {
    let stand = Stand::read(plan, made).map_err(|error| super::later(wish, error))?;
    Ok(match stand {
        Stand::New => return Err(super::later(wish, "no step says what the app is")),
        Stand::NotJudged { .. }
        | Stand::Read {
            last: Some(Unusable { answer: None, .. }),
            ..
        }
        | Stand::Frozen {
            last: Some(Unusable { answer: None, .. }),
            ..
        } => End::No(No::NoAnswer),
        Stand::Read { .. } => End::No(No::NoCheck),
        Stand::Frozen { .. } => End::No(No::NoCode),
        Stand::Built {
            app,
            check,
            built,
            missed,
            cards,
        } => End::Checked(Box::new(Checked {
            check: check.check().clone(),
            says: check.says().to_owned(),
            look_at: check.look_at().cloned(),
            change: built.change,
            files: built.files,
            made_by: built.made_by,
            parent: app.parent,
            release: app.release,
            not_noticed: missed.not_noticed,
            not_looked_at: missed.not_looked_at,
            cards,
            owner_checks: missed.owner_checks,
            asks_if_okay: plan.asks_if_okay(),
            _made_here: (),
        })),
        Stand::Ended(no) => End::No(no),
    })
}

/// `16,000`
fn with_commas(number: u32) -> String {
    match number {
        0..1000 => number.to_string(),
        _ => format!("{},{:03}", with_commas(number / 1000), number % 1000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_number_has_commas() {
        let numbers = [0, 999, 1_000, 16_000, 1_000_005].map(with_commas);
        assert_eq!(numbers, ["0", "999", "1,000", "16,000", "1,000,005"]);
    }
}
