//! Fakes of what the run of an update asks for: `Releases`, `Rebuilder`, `FourWay` and `OldWithNew`.
//! The test says each answer. What they were not told, they refuse and say so.

use crate::fault::Faults;
use crate::lock;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::change::{Block, SourceFile};
use yours_core::ids::{BuildHash, Hash, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{
    BuildOrder, Compared, FourWay, NewRelease, NoBuild, OldWithNew, Rebuilder, ReleaseError,
    Releases, Worlds,
};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::{Build, OldVersionSafety, Verdict, VersionRecord};

#[derive(Default)]
pub struct FakeReleases(Mutex<BTreeMap<ReleaseId, NewRelease>>);

impl FakeReleases {
    pub fn add(&self, release: NewRelease) {
        lock(&self.0).insert(release.id.clone(), release);
    }
}

impl Releases for FakeReleases {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        Box::pin(async move { lock(&self.0).get(id).cloned().ok_or(ReleaseError::Missing) })
    }
}

/// How one try ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Makes {
    /// A version whose page `pages/steps.php` has this text.
    Page(String),
    NotUsable,
    NotNow,
}

/// Publishes for real, in the fleet of the test. A try that nobody planned is carried over as it was.
pub struct FakeRebuilder {
    fleet: Arc<dyn Fleet>,
    plans: Mutex<BTreeMap<(VersionId, u8), Makes>>,
    orders: Mutex<Vec<BuildOrder>>,
}

impl FakeRebuilder {
    pub fn new(fleet: Arc<dyn Fleet>) -> Self {
        Self {
            fleet,
            plans: Mutex::default(),
            orders: Mutex::default(),
        }
    }

    pub fn plan(&self, version: &VersionId, number: u8, makes: Makes) {
        lock(&self.plans).insert((version.clone(), number), makes);
    }

    /// Every order so far.
    pub fn orders(&self) -> Vec<BuildOrder> {
        lock(&self.orders).clone()
    }
}

/// The files that a change makes when every block is a whole new file.
fn files(build: &Build) -> Vec<SourceFile> {
    let blocks = build.change.as_slice().iter();
    let new = blocks.filter_map(|block| match block {
        Block::New { file, content } => Some(SourceFile {
            path: file.clone(),
            content: content.clone().into_bytes(),
        }),
        Block::Edit { .. } => None,
    });
    new.collect()
}

impl Rebuilder for FakeRebuilder {
    fn build<'a>(&'a self, order: &'a BuildOrder) -> Answer<'a, Build, NoBuild> {
        Box::pin(async move {
            lock(&self.orders).push(order.clone());
            let refused = |why: &dyn ToString| NoBuild::NotNow {
                why: why.to_string(),
            };
            let old = order.old.build.as_ref();
            let old = old.ok_or_else(|| refused(&"the old version has no build"))?;
            let plan = lock(&self.plans)
                .get(&(order.old.id.clone(), order.number))
                .cloned();
            let mut files = files(old);
            match plan {
                None => {}
                Some(Makes::Page(text)) => {
                    for file in &mut files {
                        file.content = text.clone().into_bytes();
                    }
                }
                Some(Makes::NotUsable) => {
                    let why = "planned".to_owned();
                    return Err(NoBuild::NotUsable { why });
                }
                Some(Makes::NotNow) => return Err(refused(&"planned")),
            }
            let hashes: BTreeMap<_, _> = files
                .iter()
                .map(|file| (file.path.clone(), Hash::of(&file.content)))
                .collect();
            let hash = BuildHash::of(&order.on, &hashes, &old.check).map_err(|e| refused(&e))?;
            let new = NewBuild {
                version: order.version.clone(),
                parent: order.parent.clone(),
                files,
            };
            let clean_point = self.fleet.publish(&new).await.map_err(|e| refused(&e))?;
            Ok(Build {
                hash,
                release: order.release.clone(),
                files: hashes,
                clean_point,
                ..old.clone()
            })
        })
    }
}

fn unknown(why: &str) -> CheckError {
    let why = why.to_owned();
    VisitError::Store(StoreError::Failed { why }).into()
}

type Judge = Box<dyn Fn(&Worlds<'_>) -> Compared + Send + Sync>;

/// The test decides about each comparison.
pub struct FakeFourWay {
    judge: Judge,
    pub faults: Faults<(), CheckError>,
}

impl FakeFourWay {
    pub fn new(judge: impl Fn(&Worlds<'_>) -> Compared + Send + Sync + 'static) -> Self {
        Self {
            judge: Box::new(judge),
            faults: Faults::default(),
        }
    }

    pub fn all_same() -> Self {
        Self::new(|_| Compared {
            verdict: Verdict::Passed,
            failure: None,
        })
    }
}

impl FourWay for FakeFourWay {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            match self.faults.take(&()) {
                Some(error) => Err(error),
                None => Ok((self.judge)(worlds)),
            }
        })
    }
}

#[derive(Default)]
pub struct FakeOldWithNew(Mutex<BTreeMap<VersionId, Option<OldVersionSafety>>>);

impl FakeOldWithNew {
    pub fn says(&self, version: &VersionId, safety: Option<OldVersionSafety>) {
        lock(&self.0).insert(version.clone(), safety);
    }
}

impl OldWithNew for FakeOldWithNew {
    fn test<'a>(
        &'a self,
        _: &'a UpdateId,
        old: &'a VersionRecord,
        _: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError> {
        Box::pin(async move {
            let said = lock(&self.0).get(&old.id).copied();
            said.ok_or_else(|| unknown("nobody planned this test"))
        })
    }
}
