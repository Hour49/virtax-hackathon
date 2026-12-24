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
use yours_core::files::{apply, changed_by, files_of};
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

/// Whose fault it is that a machine did not start or did not give its files. The texts are for the owner and
/// the log, never for the AI.
enum Fault {
    /// Whatever runs in the machine can cause this on purpose.
    OfItsApp(FleetError),
    Ours(FleetError),
}

/// Why the old change does not come along as it is.
enum NotCarried {
    /// The same try asks the AI. The text says why, for the log.
    AsksTheAi(String),
    NotNow(FleetError),
}

fn asks_the_ai(why: impl ToString) -> NotCarried {
    NotCarried::AsksTheAi(why.to_string())
}

/// There is no merge without the old main app, and the AI does not need it. Trouble with it is our own: it waits, and
/// no question is paid for it. If it is gone, it does not come back.
fn no_old_app(error: FleetError) -> NotCarried {
    if error == FleetError::NotBuilt {
        asks_the_ai(error)
    } else {
        NotCarried::NotNow(error)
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

impl From<FleetError> for Fault {
    fn from(error: FleetError) -> Self {
        match error {
            // The app hangs, or it ended its machine as soon as that had started.
            FleetError::CannotStart { .. }
            | FleetError::Platform(PlatformError::Refused { .. }) => Self::OfItsApp(error),
            FleetError::Full
            | FleetError::StillStarting
            | FleetError::NotBuilt
            | FleetError::OtherBase
            | FleetError::Ledger(_)
            | FleetError::Platform(
                PlatformError::NotNow { .. }
                | PlatformError::Full { .. }
                | PlatformError::Gone
                | PlatformError::Unknown { .. },
            ) => Self::Ours(error),
        }
    }
}

impl Fault {
    /// Of the new parent as it is, without the change. Only `Rebuild` still asks its machine for files.
    fn of_the_new_parent(self, parent: &AppVersion) -> NoBuild {
        let why =
            "The version that this one is built on does not start, or does not give its files.";
        self.no_build(parent, why)
    }

    /// Of the new parent with the change in it. The code of both runs there, and virtax can call off a start by
    /// itself. So the reason blames neither of them.
    fn of_the_new_version(self, parent: &AppVersion) -> NoBuild {
        let why = "The app did not get ready with this change. It is not known if the change is the reason.";
        self.no_build(parent, why)
    }

    /// What another wish can cause on purpose costs a try. Nobody can break the main app on purpose, so that waits.
    fn no_build(self, parent: &AppVersion, why: &str) -> NoBuild {
        match (self, parent) {
            (Self::OfItsApp(_), AppVersion::Wish(_)) => not_usable(why),
            (Self::OfItsApp(error), AppVersion::Main) | (Self::Ours(error), _) => not_now(error),
        }
    }
}

impl Ports {
    async fn one_try(&self, order: &TryOrder) -> Result<BuiltAgain, NoBuild> {
        let old = order.old.build.as_ref();
        let old = old.ok_or_else(|| not_now("the old version has no build"))?;
        let new = self.new_app(order).await?;
        let (made, how) = match self.carried_over(order, old, &new).await {
            Ok(made) => (made, How::CarriedOver),
            Err(NotCarried::NotNow(error)) => return Err(not_now(error)),
            Err(NotCarried::AsksTheAi(why)) => {
                let (version, number) = (&order.old.id, order.number);
                tracing::info!(%version, number, why, "the AI is asked to build a version again");
                (self.rebuilt(order, old, &new).await?, How::Rebuilt)
            }
        };
        let build = self.publish(order, old, made).await?;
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
    /// would be paid for nothing. Nobody can break a main app on purpose, so trouble with that one waits.
    async fn new_app(&self, order: &TryOrder) -> Result<Vec<SourceFile>, NoBuild> {
        let parent = &order.parent.made_of;
        let main = self.read(&parent.main).await.map_err(not_now)?;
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
        let answer = answer.map_err(|error| no_answer(error, &order.parent.version))?;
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

    async fn publish(&self, order: &TryOrder, old: &Build, made: Made) -> Result<Build, NoBuild> {
        let files = hashes(made.files.iter().map(|file| (&file.path, &file.content)));
        // Before the clean point, so that nothing can fail after it.
        let hash = BuildHash::of(&order.parent.on, &files, &old.check).map_err(not_now)?;
        let new = NewBuild {
            version: order.version.clone(),
            parent: order.parent.point.clone(),
            files: made.files,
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
            check: old.check.clone(),
            clean_point,
            made_by: made.made_by,
        })
    }

    /// The clean point can be there all the same. If it can't be removed now, only the run can go on with it.
    async fn take_back(&self, order: &TryOrder, error: FleetError) -> NoBuild {
        let left = Retire::Version(order.version.clone());
        if let Err(error) = self.fleet.retire(&left).await {
            return not_now(error);
        }
        if matches!(error, FleetError::CannotStart { .. }) {
            return not_usable("The app does not start with this change.");
        }
        Fault::from(error).of_the_new_version(&order.parent.version)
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
fn no_answer(error: RebuildError, parent: &AppVersion) -> NoBuild {
    match error {
        RebuildError::NotUsable { why } => NoBuild::NotUsable { why },
        RebuildError::Model(ModelError::CutOff) => {
            not_usable("The answer was cut off. Make a smaller change.")
        }
        RebuildError::Model(
            ModelError::NoText | ModelError::TimedOut | ModelError::Lost { .. },
        ) => not_usable("There was no answer."),
        // Nobody can ask the AI now, whatever the question is. So it is not about this version.
        RebuildError::Model(
            error @ (ModelError::Busy | ModelError::CapReached | ModelError::Unavailable { .. }),
        ) => ours(error),
        // What is in the version can be why.
        RebuildError::Model(error @ ModelError::Refused { .. }) => not_now(error),
        // It starts the new parent, and another wish can spoil that on purpose.
        RebuildError::Fleet(error) => Fault::from(error).of_the_new_parent(parent),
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
