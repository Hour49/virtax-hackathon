//! Fakes of what an update asks for: `Releases`, `BuildAgain`, `FourWay`, `OldWithNew` and `OpenYeses`.
//! The test says each answer. What they were not told, they refuse and say so.

use crate::fault::Faults;
use crate::ledger::FakeLedger;
use crate::live::FakeLive;
use crate::lock;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::change::{Block, Change, SourceFile};
use yours_core::ids::{BuildHash, Hash, PersonId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::{Ledger, change_version};
use yours_core::ports::live::{LiveStore, StoreError};
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, How, Itself, NewRelease, NoBuild, OldWithNew,
    OnePerson, OpenYeses, RecordsOfPeople, ReleaseError, Releases, TryOrder, Twice, Worlds,
    YesNotWritten,
};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_core::text::Few;
use yours_core::version::{
    Build, MadeBy, NotSeen, OldVersionSafety, Verdict, VersionRecord, WishState,
};

#[derive(Default)]
pub struct FakeReleases {
    all: Mutex<BTreeMap<ReleaseId, NewRelease>>,
    /// The next look fails like this.
    pub faults: Faults<(), ReleaseError>,
}

impl FakeReleases {
    pub fn add(&self, release: NewRelease) {
        lock(&self.all).insert(release.id.clone(), release);
    }
}

impl Releases for FakeReleases {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        Box::pin(async move {
            match self.faults.take(&()) {
                Some(error) => Err(error),
                None => lock(&self.all)
                    .get(id)
                    .cloned()
                    .ok_or(ReleaseError::Missing),
            }
        })
    }
}

/// How one try ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Makes {
    /// The change still fits.
    CarriedOver,
    /// The AI wrote this text into every file of the wish.
    Rebuilt(String),
    NotUsable,
    /// The AI was asked, and no answer came back.
    NoAnswer,
    NotNow,
    Ours,
}

/// The fake of `BuildAgain`. It publishes for real, in the fleet of the test, and from the main app as the real one has
/// to. Try 1 is carried over if nobody planned it, and every later try has to be planned. It takes changes that are whole
/// new files, also in the builds on the way.
pub struct FakeBuildAgain {
    fleet: Arc<dyn Fleet>,
    plans: Mutex<BTreeMap<(VersionId, u8), Makes>>,
    orders: Mutex<Vec<TryOrder>>,
}

impl FakeBuildAgain {
    pub fn new(fleet: Arc<dyn Fleet>) -> Self {
        Self {
            fleet,
            plans: Mutex::default(),
            orders: Mutex::default(),
        }
    }

    /// `version` is the old one.
    pub fn plan(&self, version: &VersionId, number: u8, makes: Makes) {
        lock(&self.plans).insert((version.clone(), number), makes);
    }

    /// Every order so far. A test can look that the number and the last failure are right.
    pub fn orders(&self) -> Vec<TryOrder> {
        lock(&self.orders).clone()
    }
}

fn not_now(why: impl ToString) -> NoBuild {
    let why = why.to_string();
    NoBuild::NotNow { why }
}

/// The files of the wish and the change that makes them, all with this text if there is one.
fn written(old: &Build, text: Option<&str>) -> Result<(Vec<SourceFile>, Change), NoBuild> {
    let (mut files, mut blocks) = (Vec::new(), Vec::new());
    for block in old.change.as_slice() {
        let Block::New { file, content } = block else {
            return Err(not_now("this fake takes new files only"));
        };
        let content = text.unwrap_or(content).to_owned();
        files.push(SourceFile {
            path: file.clone(),
            content: content.clone().into_bytes(),
        });
        let file = file.clone();
        blocks.push(Block::New { file, content });
    }
    Ok((files, Few::new(blocks).map_err(not_now)?))
}

/// What the fleet gets: the files of every build on the way, and then these. Each path once.
fn with_those_below(order: &TryOrder, own: Vec<SourceFile>) -> Result<Vec<SourceFile>, NoBuild> {
    let mut all = Vec::new();
    for build in &order.parent.made_of.builds {
        all.extend(written(build, None)?.0);
    }
    all.extend(own);
    let last: BTreeMap<_, _> = all
        .into_iter()
        .map(|file| (file.path, file.content))
        .collect();
    let files = last.into_iter();
    Ok(files
        .map(|(path, content)| SourceFile { path, content })
        .collect())
}

impl BuildAgain for FakeBuildAgain {
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(async move {
            lock(&self.orders).push(order.clone());
            let old = order.old.build.as_ref();
            let old = old.ok_or_else(|| not_now("the old version has no build"))?;
            let id = (order.old.id.clone(), order.number);
            let planned = lock(&self.plans).get(&id).cloned();
            let (new_text, how) = match planned {
                None if order.number > 1 => return Err(not_now("nobody planned this try")),
                None | Some(Makes::CarriedOver) => (None, How::CarriedOver),
                Some(Makes::Rebuilt(text)) => (Some(text), How::Rebuilt),
                Some(Makes::NotUsable) => {
                    let why = "a planned answer that does not fit".to_owned();
                    return Err(NoBuild::NotUsable { why });
                }
                Some(Makes::NoAnswer) => return Err(NoBuild::NoAnswer),
                Some(Makes::NotNow) => return Err(not_now("planned")),
                Some(Makes::Ours) => {
                    let why = "planned".to_owned();
                    return Err(NoBuild::Ours { why });
                }
            };
            let (files, change) = written(old, new_text.as_deref())?;
            let hashes: BTreeMap<_, _> = files
                .iter()
                .map(|file| (file.path.clone(), Hash::of(&file.content)))
                .collect();
            let made_by = match how {
                How::CarriedOver => old.made_by.clone(),
                How::Rebuilt => MadeBy {
                    model: "a-fake-model".to_owned(),
                    prompt_version: "1".to_owned(),
                },
            };
            let new = NewBuild {
                version: order.version.clone(),
                parent: order.parent.made_of.main.clone(),
                files: with_those_below(order, files)?,
            };
            let hash = BuildHash::of(&order.parent.on, &hashes, &order.check).map_err(not_now)?;
            let clean_point = self.fleet.publish(&new).await.map_err(not_now)?;
            let build = Build {
                hash,
                release: order.release.clone(),
                change,
                files: hashes,
                check: order.check.clone(),
                clean_point,
                made_by,
            };
            Ok(BuiltAgain { build, how })
        })
    }
}

fn unknown(why: &str) -> CheckError {
    let why = why.to_owned();
    VisitError::Store(StoreError::Failed { why }).into()
}

type Judge = Box<dyn Fn(&Worlds<'_>) -> Compared + Send + Sync>;
type JudgeOfTwo = Box<dyn Fn(&Twice<'_>) -> Itself + Send + Sync>;

/// The test decides about each comparison.
pub struct FakeFourWay {
    judge: Judge,
    twice: JudgeOfTwo,
    releases: Mutex<Vec<NewRelease>>,
    players: Mutex<Vec<Vec<PersonId>>>,
    pub faults: Faults<(), CheckError>,
    /// The next comparison says this.
    pub says: Faults<(), Compared>,
    /// Whoever is in a journey of the owner.
    pub people: Mutex<BTreeSet<PersonId>>,
    /// The next question who is in the journeys of this release fails like this.
    pub people_faults: Faults<ReleaseId, CheckError>,
    /// The next look at the new app next to itself says this.
    pub itself: Faults<(), Result<Itself, CheckError>>,
}

impl FakeFourWay {
    pub fn new(judge: impl Fn(&Worlds<'_>) -> Compared + Send + Sync + 'static) -> Self {
        Self {
            judge: Box::new(judge),
            twice: Box::new(|_| Itself::Same),
            releases: Mutex::default(),
            players: Mutex::default(),
            faults: Faults::default(),
            says: Faults::default(),
            people: Mutex::default(),
            people_faults: Faults::default(),
            itself: Faults::default(),
        }
    }

    /// Without this, the new app is always the same as itself.
    pub fn with_twice(self, twice: impl Fn(&Twice<'_>) -> Itself + Send + Sync + 'static) -> Self {
        let twice = Box::new(twice);
        Self { twice, ..self }
    }

    /// The release that each comparison was given, in order.
    pub fn releases(&self) -> Vec<NewRelease> {
        lock(&self.releases).clone()
    }

    /// Who used the version in each comparison, in order.
    pub fn players(&self) -> Vec<Vec<PersonId>> {
        lock(&self.players).clone()
    }

    pub fn all_same() -> Self {
        Self::new(|_| Compared {
            verdict: Verdict::Passed,
            failure: None,
            differs: None,
            not_seen: NotSeen::default(),
        })
    }
}

impl FourWay for FakeFourWay {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            lock(&self.releases).push(worlds.release.clone());
            lock(&self.players).push(worlds.people.to_vec());
            match self.faults.take(&()) {
                Some(error) => Err(error),
                None => Ok(match self.says.take(&()) {
                    Some(compared) => compared,
                    None => (self.judge)(worlds),
                }),
            }
        })
    }

    fn people<'a>(&'a self, release: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError> {
        Box::pin(async move {
            match self.people_faults.take(&release.id) {
                Some(error) => Err(error),
                None => Ok(lock(&self.people).clone()),
            }
        })
    }

    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async move {
            // The test looks at the two worlds, whatever it says about them.
            let says = (self.twice)(twice);
            self.itself.take(&()).unwrap_or(Ok(says))
        })
    }
}

type Finds = Box<dyn Fn(&OnePerson<'_>) -> Result<Verdict, CheckError> + Send + Sync>;

/// The test decides about each person.
pub struct FakeRecords(Finds);

impl FakeRecords {
    pub fn new(
        finds: impl Fn(&OnePerson<'_>) -> Result<Verdict, CheckError> + Send + Sync + 'static,
    ) -> Self {
        Self(Box::new(finds))
    }
}

impl RecordsOfPeople for FakeRecords {
    fn are_found<'a>(&'a self, one: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError> {
        Box::pin(async move { (self.0)(one) })
    }
}

/// How the test of an old version ends each time. `Err`: our own failure.
type OldAnswer = Result<Option<OldVersionSafety>, CheckError>;

#[derive(Default)]
pub struct FakeOldWithNew(Mutex<BTreeMap<VersionId, OldAnswer>>);

impl FakeOldWithNew {
    pub fn says(&self, version: &VersionId, safety: Option<OldVersionSafety>) {
        self.answers(version, Ok(safety));
    }

    pub fn answers(&self, version: &VersionId, answer: OldAnswer) {
        lock(&self.0).insert(version.clone(), answer);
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
            let said = lock(&self.0).get(&old.id).cloned();
            said.unwrap_or_else(|| Err(unknown("nobody planned this test")))
        })
    }
}

/// Whoever uses a version that the ledger calls `Trying` has said yes to it.
pub struct FakeOpenYeses {
    live: Arc<FakeLive>,
    ledger: Arc<FakeLedger>,
    pub faults: Faults<(), YesNotWritten>,
}

impl FakeOpenYeses {
    pub fn new(live: Arc<FakeLive>, ledger: Arc<FakeLedger>) -> Self {
        Self {
            live,
            ledger,
            faults: Faults::default(),
        }
    }

    async fn write_all(&self) -> Result<(), YesNotWritten> {
        let everyone = self.live.everyone(&World::Live).await;
        for (_, access) in everyone.map_err(YesNotWritten::NotRead)? {
            let AppVersion::Wish(id) = access.version() else {
                continue;
            };
            let row = self.ledger.version(id).await.map_err(not_written)?;
            let Some(row) = row else { continue };
            let said = |row: &VersionRecord| {
                (row.state == WishState::Trying).then(|| VersionRecord {
                    state: WishState::Accepted,
                    ..row.clone()
                })
            };
            let saved = change_version(&*self.ledger, row, said).await;
            let _ = saved.map_err(not_written)?;
        }
        Ok(())
    }
}

fn not_written(why: impl ToString) -> YesNotWritten {
    let why = why.to_string();
    YesNotWritten::NotStored { why }
}

impl OpenYeses for FakeOpenYeses {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        Box::pin(async move {
            match self.faults.take(&()) {
                Some(error) => Err(error),
                None => self.write_all().await,
            }
        })
    }
}
