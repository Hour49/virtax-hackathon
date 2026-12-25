//! Rebuilding a version on a new release: merge first, then the AI.
//!
//! One call is one try. The run of the update counts them and tests what comes out (spec 05, "Build every
//! version again").
//!
//! Whoever made a wish decides what its machine says. So only a fresh machine from the clean point of a main app is
//! asked for its files, and those of a wish are made from what the ledger keeps (`yours_core::files`).

mod blocks;
mod merge;

use self::blocks::blocks;
use self::merge::{Apps, Files, merge};
use std::collections::BTreeMap;
use std::slice;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::files::{apply, changed_by, files_of, on_the_main_app};
use yours_core::formats::Route;
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::ids::{BuildHash, Hash, PointId};
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild, Retire};
use yours_core::ports::guest::Workspace;
use yours_core::ports::model::ModelError;
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::{BuildAgain, BuiltAgain, How, NoBuild, TryOrder};
use yours_core::ports::versions::{LastFailure, Rebuild, RebuildError, RebuildOrder};
use yours_core::serves::AppVersion;
use yours_core::version::{Build, MadeBy};

/// What the AI hears instead of the text of a page.
const NO_PAGE: &str =
    "What the page showed is not said here, because it can be about a real person.";

/// All that a try works with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    pub workspace: Arc<dyn Workspace>,
    pub rebuild: Arc<dyn Rebuild>,
}

/// The real side of `BuildAgain`. It remembers nothing between two calls.
pub struct Rebuilder {
    ports: Ports,
}

impl Rebuilder {
    pub fn new(ports: Ports) -> Self {
        Self { ports }
    }
}

impl BuildAgain for Rebuilder {
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(self.ports.one_try(order))
    }
}

/// What a try has made, before it is published. The files are always what the change makes: the ledger keeps only the
/// change, and the next update makes them again from that.
struct Made {
    change: Change,
    files: Vec<SourceFile>,
    made_by: MadeBy,
}

/// Why the old change does not come along as it is.
enum NotCarried {
    /// The same try asks the AI. The text says why, for the log.
    AsksTheAi(String),
    /// The old main app can't be read now.
    Waits(NoBuild),
}

fn asks_the_ai(why: impl ToString) -> NotCarried {
    NotCarried::AsksTheAi(why.to_string())
}

/// There is no merge without the old main app, and the AI does not need it. If it is gone, it does not come back. With
/// any other trouble the try waits, and no question is paid for it.
fn no_old_app(error: FleetError) -> NotCarried {
    if error == FleetError::NotBuilt {
        asks_the_ai(error)
    } else {
        NotCarried::Waits(no_main_app(error))
    }
}

fn not_usable(why: &str) -> NoBuild {
    let why = why.to_owned();
    NoBuild::NotUsable { why }
}

fn not_now(why: impl ToString) -> NoBuild {
    let why = why.to_string();
    NoBuild::NotNow { why }
}

fn ours(why: impl ToString) -> NoBuild {
    let why = why.to_string();
    NoBuild::Ours { why }
}

/// Why a main app can't be read. No code of a wish runs in its machine, so what can be over a moment later is ours. The
/// rest stays the same however often we ask: without a limit, the update would wait for it for ever.
fn no_main_app(error: FleetError) -> NoBuild {
    match error {
        FleetError::Full
        | FleetError::StillStarting
        | FleetError::Ledger(_)
        | FleetError::Platform(
            PlatformError::NotNow { .. }
            | PlatformError::Full { .. }
            | PlatformError::Gone
            | PlatformError::Unknown { .. },
        ) => ours(error),
        FleetError::NotBuilt
        | FleetError::OtherBase
        | FleetError::CannotStart { .. }
        | FleetError::Platform(PlatformError::Refused { .. }) => not_now(error),
    }
}

/// Why the machine of the new version did not get ready, once nothing of it is left. The change runs there, and the wish
/// below it too, so only what no machine can cause is ours.
fn not_ready(error: FleetError, parent: &AppVersion) -> NoBuild {
    match (error, parent) {
        (FleetError::CannotStart { .. }, _) => {
            not_usable("The app does not start with this change.")
        }
        // It ended its machine as soon as that had started, or virtax called the start off by itself. So the reason
        // blames nobody. What another wish can cause on purpose costs a try. On the main app it waits, although the
        // change can be why: then its goes are used up, and the AI never hears of it.
        (FleetError::Platform(PlatformError::Refused { .. }), AppVersion::Wish(_)) => not_usable(
            "The app did not get ready with this change. It is not known if the change is the reason.",
        ),
        (error @ (FleetError::Full | FleetError::Ledger(_)), _) => ours(error),
        (
            error @ (FleetError::StillStarting
            | FleetError::NotBuilt
            | FleetError::OtherBase
            | FleetError::Platform(_)),
            _,
        ) => not_now(error),
    }
}

impl Ports {
    async fn one_try(&self, order: &TryOrder) -> Result<BuiltAgain, NoBuild> {
        let old = order.old.build.as_ref();
        let old = old.ok_or_else(|| not_now("the old version has no build"))?;
        let new = self.new_app(order).await?;
        let (made, how) = match self.carried_over(order, old, &new).await {
            Ok(made) => (made, How::CarriedOver),
            Err(NotCarried::Waits(why)) => return Err(why),
            Err(NotCarried::AsksTheAi(why)) => {
                let (version, number) = (&order.old.id, order.number);
                tracing::info!(%version, number, why, "the AI is asked to build a version again");
                (self.rebuilt(order, old, &new).await?, How::Rebuilt)
            }
        };
        let build = self.publish(order, &new, made).await?;
        Ok(BuiltAgain { build, how })
    }

    /// The files of a main app, from its clean point. The machine is given back before this answers, so none waits
    /// while the AI thinks.
    async fn read(&self, main: &PointId) -> Result<Vec<SourceFile>, FleetError> {
        let lease = self.fleet.workspace(main).await?;
        let all = self.workspace.read_all(lease.machine()).await?;
        lease.finish();
        Ok(all)
    }

    /// Every file of what the version is built on now. This comes first in every try, because without it a question
    /// would be paid for nothing.
    async fn new_app(&self, order: &TryOrder) -> Result<Vec<SourceFile>, NoBuild> {
        let parent = &order.parent.made_of;
        let main = self.read(&parent.main).await.map_err(no_main_app)?;
        files_of(main, &parent.builds).map_err(|error| {
            // Its text names the build and the file. `{error:?}` would repeat somebody's code.
            let (version, number) = (&order.old.id, order.number);
            tracing::warn!(%version, number, %error, "a version has nothing to be built on");
            not_usable("The files of the version that this one is built on can't be made again.")
        })
    }

    async fn carried_over(
        &self,
        order: &TryOrder,
        old: &Build,
        new: &[SourceFile],
    ) -> Result<Made, NotCarried> {
        if order.number > 1 {
            return Err(asks_the_ai("what the try before made did not pass"));
        }
        let parent = order.old_parent.as_ref();
        let parent = parent.ok_or_else(|| asks_the_ai("what it was built on is gone"))?;
        let main = self.read(&parent.main).await.map_err(no_old_app)?;
        let old_app = files_of(main, &parent.builds).map_err(asks_the_ai)?;
        let with_wish = files_of(old_app.clone(), slice::from_ref(old)).map_err(asks_the_ai)?;
        let apps = Apps {
            old: of_the_wish(&old_app, old),
            with_wish: of_the_wish(&with_wish, old),
            new: of_the_wish(new, old),
        };
        let merged = merge(&old.files, &apps).map_err(asks_the_ai)?;
        let change = blocks(&apps.new, &merged).map_err(asks_the_ai)?;
        let files = changed_by(new, &change, &hashes(&merged)).map_err(asks_the_ai)?;
        Ok(Made {
            change,
            files,
            made_by: old.made_by.clone(),
        })
    }

    /// One question. The files are made here from the change in the answer.
    async fn rebuilt(
        &self,
        order: &TryOrder,
        old: &Build,
        new: &[SourceFile],
    ) -> Result<Made, NoBuild> {
        let question = RebuildOrder {
            version: order.old.id.clone(),
            new_parent: order.parent.version.clone(),
            release: order.release.clone(),
            words: order.old.words.clone(),
            old_change: old.change.clone(),
            names: old.check.names().clone(),
            try_number: order.number,
            last_failure: order.last_failure.as_ref().and_then(without_the_page),
        };
        let answer = self.rebuild.rebuild(&question).await;
        let answer = answer.map_err(|error| no_answer(error, order))?;
        let files = apply(new, answer.change.as_slice());
        // `ApplyError` repeats a line of what `Rebuild` has read, and that can be from the code of somebody else.
        let files =
            files.map_err(|_| not_usable("The change does not fit the files of the app."))?;
        Ok(Made {
            change: answer.change,
            files,
            made_by: answer.made_by,
        })
    }

    /// `app` is every file of what the version is built on now.
    async fn publish(
        &self,
        order: &TryOrder,
        app: &[SourceFile],
        made: Made,
    ) -> Result<Build, NoBuild> {
        let files = hashes(made.files.iter().map(|file| (&file.path, &file.content)));
        // Before the clean point, so that nothing can fail after it.
        let hash = BuildHash::of(&order.parent.on, &files, &order.check).map_err(not_now)?;
        let parent = &order.parent.made_of;
        let new = NewBuild {
            version: order.version.clone(),
            parent: parent.main.clone(),
            files: on_the_main_app(app, &parent.named(), &made.files),
        };
        let clean_point = match self.fleet.publish(&new).await {
            Ok(point) => point,
            Err(error) => return Err(self.take_back(order, error).await),
        };
        Ok(Build {
            hash,
            release: order.release.clone(),
            change: made.change,
            files,
            check: order.check.clone(),
            clean_point,
            made_by: made.made_by,
        })
    }

    /// The clean point can be there all the same. If it can't be removed now, only the run can go on with it. Removing is
    /// our own work, whatever went wrong before.
    async fn take_back(&self, order: &TryOrder, error: FleetError) -> NoBuild {
        let left = Retire::Version(order.version.clone());
        if let Err(error) = self.fleet.retire(&left).await {
            return ours(error);
        }
        not_ready(error, &order.parent.version)
    }
}

/// What a build says about these files.
fn hashes<'a>(
    files: impl IntoIterator<Item = (&'a FilePath, &'a Vec<u8>)>,
) -> BTreeMap<FilePath, Hash> {
    let all = files.into_iter();
    all.map(|(path, content)| (path.clone(), Hash::of(content)))
        .collect()
}

/// Only the files that the build of the wish names.
fn of_the_wish(all: &[SourceFile], wish: &Build) -> Files {
    let its = all
        .iter()
        .filter(|file| wish.files.contains_key(&file.path));
    its.map(|file| (file.path.clone(), file.content.clone()))
        .collect()
}

/// What may have been paid uses up a try, and what cost nothing waits (`ModelError`).
fn no_answer(error: RebuildError, order: &TryOrder) -> NoBuild {
    // The owner reads the same about each kind, so only the log says which one it was. What the service said stays out.
    let unanswered = |kind: &str| {
        let (version, number) = (&order.old.id, order.number);
        tracing::warn!(%version, number, kind, "a question to build a version again got no answer");
        NoBuild::NoAnswer
    };
    match error {
        RebuildError::NotUsable { why } => NoBuild::NotUsable { why },
        RebuildError::Model(ModelError::CutOff) => {
            not_usable("The answer was cut off. Make a smaller change.")
        }
        RebuildError::Model(ModelError::NoText) => unanswered("AI: no text"),
        RebuildError::Model(ModelError::TimedOut) => unanswered("AI: no answer in time"),
        RebuildError::Model(ModelError::Lost { .. }) => unanswered("AI: the answer got lost"),
        // Nobody can ask the AI now, whatever the question is. So it is not about this version.
        RebuildError::Model(
            error @ (ModelError::Busy | ModelError::CapReached | ModelError::Unavailable { .. }),
        ) => ours(error),
        // What is in the version can be why.
        RebuildError::Model(error @ ModelError::Refused { .. }) => not_now(error),
        // It starts only a main app.
        RebuildError::Fleet(error) => no_main_app(error),
    }
}

/// The checks run in a copy of the live data, so what a page shows, and what stands after the `?` of its
/// address, can be about a real person. The run takes both out too: one mistake must not be enough.
/// `None` can't happen: an address without its query is still one.
fn without_the_page(failure: &LastFailure) -> Option<LastFailure> {
    let mut failure = match failure {
        LastFailure::CheckFailed(failure) => failure.clone(),
        LastFailure::NotUsable { .. } | LastFailure::OtherTest { .. } => {
            return Some(failure.clone());
        }
    };
    let path = failure.observed.path.as_str().split('?').next()?;
    failure.observed.path = Route::new(path).ok()?;
    failure.observed.text = NO_PAGE.to_owned();
    failure.observed.truncated = false;
    Some(LastFailure::CheckFailed(failure))
}
