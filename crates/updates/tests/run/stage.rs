//! A school whose app gets a new release, and the programs that carry the update out.
//!
//! **What a version does is written in its file.** So a rebuilt version behaves as its new text says,
//! and the same answers come after a restart. The tests of a version are fakes, but they look first
//! whether the world that they get is right.

use crate::held::{Held, Step, Steps, What};
use crate::held_fleet::{Call, HeldFleet};
use crate::outside::{FakeSchools, Limit, NoLimit, Pages, Seam, SlowChecks, until_it_ends};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::Route;
use yours_core::formats::change::Block;
use yours_core::formats::check::{Check, FailureReason, SavedCheck};
use yours_core::formats::class_app_v1::Write;
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{
    FamilyId, Hash, OperationId, PersonId, PointId, ReleaseId, TestWorldId, UpdateId, VersionId,
};
use yours_core::machine::{MachineState, Purpose};
use yours_core::operation::{OperationState, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild, Retire, TestWorld};
use yours_core::ports::guest::DialError;
use yours_core::ports::kept_pages::{Differs, KeptPage, PagePair};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, Gate, LiveStore, ReleaseState};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, Itself, NewRelease, NoBuild, OldWithNew, OnePerson,
    RecordsOfPeople, Releases, TryOrder, Twice, Worlds,
};
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, LastFailure, Observation, StepRun, VisitError,
};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::Few;
use yours_core::version::{
    Candidate, NotSeen, OldVersionSafety, Try, UpdateRecord, Verdict, VersionRecord,
};
use yours_testkit::answers::{Asked as Asking, FakeApp, FakeChecks, check_run, html};
use yours_testkit::build::{
    Visitor, built, contract_2, extra, family, file, label_rename, main_app, person, put, release,
    school_time, step, version, wish,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, private};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::{
    FakeBuildAgain, FakeFourWay, FakeOldWithNew, FakeOpenYeses, FakeRecords, FakeReleases, Makes,
};
use yours_updates::copy::{self, Copier};
use yours_updates::pause::OnePause;
pub use yours_updates::run::{How, Now};
use yours_updates::run::{OwnerSays, Parts, Question, Updates};
use yours_updates::switch::{self, Switcher};

pub const OLD: &str = "release-1";
pub const NEW: &str = "release-2";
/// The checks of the wishes are about this person, who uses none of them.
pub const TESTER: &str = "pupil-6";
/// The owner's check is about this one.
pub const TEACHER: &str = "teacher-1";
pub const OWNER: &str = "teacher-2";
/// Somebody in a journey of the owner. Many tests give this person a version.
const PLAYER: &str = "pupil-1";

// What a version, or the plain new app, can do. Everything else passes its tests.
pub const GOOD: &str = "is good";
pub const BROKEN: &str = "fails its own check";
pub const BREAKS_PARENT: &str = "fails the check of its parent";
pub const BREAKS_APP: &str = "fails the owner's check";
/// Each check passes in a fresh world. After one of a wish there, a check of anything else fails: the wish
/// has put away the message that the other one looks for.
pub const HIDES: &str = "hides what other checks look for";
/// The same, the other way round: after an owner's check, the ones of the wishes fail.
pub const DISTURBED: &str = "is disturbed by the owner's check";
pub const HANGS_UP: &str = "hangs up during a save";
pub const TOO_LARGE: &str = "shows a page that our tests can't read";
pub const DIFFERS: &str = "shows another page than before";
pub const LOOKS_NEW: &str = "looks different";
/// Another build: the same page twice would be the same build.
pub const LOOKS_NEW_TOO: &str = "looks different in another way";
/// The live school does not have what its check needs, so the comparison is the same everywhere and has not seen the
/// wish.
pub const NOT_REACHED: &str = "is behind a task that only the invented school has";
pub const NOT_COMPARED: &str = "cannot be compared to the end";
/// The others answer the same request.
pub const SILENT: &str = "gives no answer in the comparison";
pub const LOSES: &str = "loses the records of a person";
/// It finds every record but those with a key that begins with `LATE`.
pub const LOSES_LATE: &str = "loses what is saved during its tests";
pub const LATE: &str = "late";
pub const LOSES_ONE: &str = "loses the records of pupil-1 only";
/// The answer of the AI does not fit.
pub const NOT_USABLE: &str = "no version";
/// The AI was asked, and no answer came back.
pub const UNANSWERED: &str = "gets no answer from the AI";
/// It ends its own machine each time that it is built. To us that looks like trouble of the platform.
pub const NOT_NOW: &str = "cannot be built now";

/// A wish that somebody has.
#[derive(Clone, Copy)]
pub struct Wish {
    pub id: &'static str,
    pub parent: &'static str,
    /// The first one is the author.
    pub people: &'static [&'static str],
    /// What each try makes. `GOOD` in the first one is the old change, carried over.
    pub tries: &'static [&'static str],
    /// With the new data. `None`: we don't know, each time.
    pub old: Option<OldVersionSafety>,
}

pub const fn a_wish(
    id: &'static str,
    people: &'static [&'static str],
    tries: &'static [&'static str],
    old: Option<OldVersionSafety>,
) -> Wish {
    Wish {
        id,
        parent: "main",
        people,
        tries,
        old,
    }
}

/// The check of the owner that types something. Every release here has it.
pub const TYPES: &str = "the owner's check";
/// The one that only reads, after `Stage::owner_also_reads`.
pub const READS: &str = "the owner's reading check";

/// What the tests of versions were asked, such as `"check of steps on steps"`.
type Asked = Arc<Mutex<Vec<String>>>;

/// The keys of the small records that a person had in the copy, for each test of them.
type InTheCopies = Arc<Mutex<Vec<(PersonId, Vec<String>)>>>;

/// The person, the wish and the key.
type TakenAway = Arc<Mutex<BTreeSet<(PersonId, String, String)>>>;
/// Whose data a test world has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    LiveCopy,
    /// The invented school of the release that runs there.
    School,
}

/// This check of the owner, `TYPES` or `READS`, fails on this data in the plain new app, or in a version.
type OwnerFails = (&'static str, Data, &'static str);

/// This check of the version `steps` opens so many pages, each of them slowly. `None`: the owner's.
type Slow = (Option<FamilyId>, u64);

/// How the check of a wish ends in the new app that the wish is not in.
pub type Without = fn(&Check) -> Result<CheckRun, CheckError>;

/// As it should be: what the wish brings is not there.
pub fn is_missing(check: &Check) -> Result<CheckRun, CheckError> {
    Ok(check_run(check, &[(1, 2, FailureReason::ExpectationFailed)]).unwrap())
}

/// How the plain new app answers somebody who looks around in it. Each page has a link to the next one.
#[derive(Debug, Clone)]
pub struct Speed {
    /// For each page.
    pub seconds: u64,
    pub pages: usize,
    /// What comes in place of the last page.
    pub last: Option<VisitError>,
}

impl Default for Speed {
    /// Quick enough.
    fn default() -> Self {
        Self {
            seconds: 0,
            pages: 3,
            last: None,
        }
    }
}

/// What stays when the program ends.
pub struct Stage {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub fleet: Arc<FakeFleet>,
    pub database: Arc<FakeDatabase>,
    pub releases: Arc<FakeReleases>,
    pub builds: Arc<FakeBuildAgain>,
    /// Builds versions again in place of `builds`.
    pub real_builds: Mutex<Option<Arc<dyn BuildAgain>>>,
    pub checks: Arc<FakeChecks>,
    pub four_way: Arc<FakeFourWay>,
    pub old_with_new: Arc<FakeOldWithNew>,
    pub kept: Arc<FakeKeptPages>,
    pub yeses: Arc<FakeOpenYeses>,
    records: Arc<FakeRecords>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    pub asked: Asked,
    in_the_copies: InTheCopies,
    /// The same, with the data that was there.
    pub asked_on: Arc<Mutex<Vec<(String, Data)>>>,
    /// The checks of these wishes count the tasks of the school, and were frozen on the invented one.
    pub counts: Arc<Mutex<BTreeSet<FamilyId>>>,
    pub owner_fails: Arc<Mutex<Option<OwnerFails>>>,
    pub slow: Arc<Mutex<Option<Slow>>>,
    /// So does the check of `steps` in an app that its wish is not in.
    pub slow_without: Arc<Mutex<Option<u64>>>,
    pub opened: Arc<Mutex<Vec<u64>>>,
    /// Who began to use a version after the first copy was taken, so their records are not in that one.
    pub joined_later: Arc<Mutex<BTreeSet<PersonId>>>,
    /// Who took which record of which wish away (`deletes`), so a newer copy has no such record.
    pub taken_away: TakenAway,
    /// What the plain new app does.
    pub new_app: Arc<Mutex<&'static str>>,
    /// How the check of each wish ends without the wish.
    pub without: Arc<Mutex<Without>>,
    pub trouble: Arc<Trouble>,
    pub speed: Arc<Mutex<Speed>>,
    /// Who looked around in the plain new app.
    pub visits: Arc<FakeApp>,
    /// The test of an old version has a world while it waits (`held`).
    pub old_tests_have_worlds: AtomicBool,
}

/// One run of the program.
pub struct Program {
    pub updates: Updates,
    pub pages: Arc<Pages>,
    pub places: Arc<Places>,
}

fn app(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

pub fn migrations() -> Vec<Migration> {
    let all = ["an-invented-change", "and-another-one"].map(|id| {
        let sha256 = Hash::of(id.as_bytes());
        let path = "migrations/001.sql";
        serde_json::from_value(serde_json::json!({ "id": id, "path": path, "sha256": sha256 }))
    });
    all.into_iter().map(Result::unwrap).collect()
}

/// The old release has its base, and its app runs in the live system.
async fn goes_live(fleet: &FakeFleet) {
    let first = release(OLD);
    let school = fleet.capture_school(&first).await.unwrap();
    fleet.build_base(&first, &app("a"), &school).await.unwrap();
    drop(fleet.lease(&World::Live, &main_app(OLD)).await.unwrap());
}

/// Both releases, and what runs in them.
fn releases(fleet: &FakeFleet) -> Arc<FakeReleases> {
    let releases = Arc::new(FakeReleases::default());
    for (id, letter) in [(OLD, "a"), (NEW, "b")] {
        let app = app(letter);
        fleet
            .add_app(&app, Arc::new(PlainApp), Inside::default())
            .unwrap();
        releases.add(NewRelease {
            id: release(id),
            previous: (id == NEW).then(|| release(OLD)),
            app,
            migrations: migrations(),
            owner_checks: vec![check_that_types(TEACHER)],
            contract: 1.try_into().unwrap(),
            keeps: vec![],
            renames: vec![],
            label_renames: vec![],
            endless_pages: [].into(),
        });
    }
    releases
}

/// Scene, step and reason, when a check fails in an app that does this.
fn failure_of(text: &str) -> &'static [(u64, u64, FailureReason)] {
    match text {
        TOO_LARGE => &[(1, 1, FailureReason::PageTooLarge)],
        _ => &[(1, 2, FailureReason::ExpectationFailed)],
    }
}

fn check_with(who: &str, first: serde_json::Value) -> Check {
    let check = serde_json::json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": who, "steps": [first, { "expect_status": 200 }] }],
    });
    serde_json::from_value(check).unwrap()
}

/// It only reads.
fn check_of(who: &str) -> Check {
    check_with(who, serde_json::json!({ "open": "/" }))
}

/// As the check runner says it.
fn hung_up(check: &Check) -> CheckRun {
    let mut run = check_run(check, &[(1, 1, FailureReason::RequestFailed)]).unwrap();
    if let StepRun::Failed(failure) = &mut run.steps[0] {
        failure.observed.status = None;
    }
    run
}

fn check_that_types(who: &str) -> Check {
    let form = serde_json::json!({ "form": { "label": "Send message" }, "fields": [] });
    check_with(who, serde_json::json!({ "submit": form }))
}

fn only_reads(check: &Check) -> bool {
    *check == check_of(check.scenes.as_slice()[0].person.as_str())
}

pub fn no_answer() -> CheckError {
    let why = "the app hung up".to_owned();
    VisitError::Dial(DialError::NoAnswer { why }).into()
}

/// The field is a list or a box in this app, and the check has to type into it.
pub fn not_typed() -> CheckError {
    let why = "the field is a list".to_owned();
    CheckError::NotTyped { why }
}

pub fn our_failure() -> CheckError {
    let why = "a planned failure of the database".to_owned();
    VisitError::Store(yours_core::ports::live::StoreError::Failed { why }).into()
}

/// What each side of the comparison looks for, if one of them has a label.
fn both_look_for(worlds: &Worlds<'_>) -> String {
    match [worlds.old_check, worlds.new_check].map(looked_for) {
        [old, new] if old.is_empty() && new.is_empty() => String::new(),
        [old, new] => format!(": old{old}, new{new}"),
    }
}

fn text_of(record: &VersionRecord) -> String {
    let change = &record.build.as_ref().unwrap().change;
    match &change.as_slice()[0] {
        Block::New { content, .. } => content.clone(),
        other @ Block::Edit { .. } => panic!("{other:?}"),
    }
}

/// Our own failures that no fake can plan.
#[derive(Default)]
pub struct Trouble {
    /// How often our database fails while the records of a person are looked for.
    pub records: AtomicUsize,
    /// How often the test of them says that it does not know.
    pub records_unsure: AtomicUsize,
    /// It fails during the next check, and the ledger can save nothing from then on. `ledger_is_back`
    /// ends that.
    pub ledger_goes_away: AtomicBool,
    /// Our database is away when we look at the plain new app, until this is `false` again. The check of a wish
    /// in that app ends as `Stage::without` says.
    pub main_app: AtomicBool,
    /// The ledger can't save what the next try has built.
    pub after_a_build: AtomicBool,
    /// Happens once, in the middle of a round: while the records of a person are looked for.
    pub meanwhile: Mutex<Option<Meanwhile>>,
    /// No failure: whatever the run removes waits before that (`held`).
    pub removals_wait: AtomicBool,
    /// The ledger can't save the first thing after a build is removed. Only with `removals_wait`.
    pub after_a_removal: AtomicBool,
    /// While this is `true`, each build comes back with the check of the old one, whatever was ordered.
    pub another_check: AtomicBool,
}

type Meanwhile = Box<dyn FnOnce() + Send>;

/// Which checks ran in which world: `None` is an owner's.
type Ran = Arc<Mutex<Vec<(TestWorldId, Option<FamilyId>)>>>;

/// Looks into a world the way the tests of a version see it.
#[derive(Clone)]
struct Eyes {
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    fleet: Arc<FakeFleet>,
    new_app: Arc<Mutex<&'static str>>,
    asked: Asked,
    in_the_copies: InTheCopies,
    asked_on: Arc<Mutex<Vec<(String, Data)>>>,
    counts: Arc<Mutex<BTreeSet<FamilyId>>>,
    owner_fails: Arc<Mutex<Option<OwnerFails>>>,
    joined_later: Arc<Mutex<BTreeSet<PersonId>>>,
    taken_away: TakenAway,
    trouble: Arc<Trouble>,
    ran: Ran,
    without: Arc<Mutex<Without>>,
    /// The worlds of the comparisons. The journeys save something there, and so does a check.
    compared: Arc<Mutex<BTreeSet<TestWorldId>>>,
}

/// What runs in a test world.
struct Runs {
    /// `None`: the main app.
    version: Option<VersionRecord>,
    text: String,
    is_new: bool,
    data: Data,
}

impl Runs {
    fn name(&self) -> &str {
        let version = self.version.as_ref();
        version.map_or("main", |version| version.family.as_str())
    }
}

/// Invented labels. In the tests about them, a release calls the first one the second, or the third one the last.
const LABELS: [&str; 4] = ["Colour", "Shade", "Size", "Width"];

/// Which of them the steps of this check look for, such as " for Colour". Most checks here look for none.
fn looked_for(check: &Check) -> String {
    let steps = serde_json::to_string(&check.scenes).unwrap();
    let is_there = |label: &&str| steps.contains(&format!("\"label\":\"{label}\""));
    let found = LABELS.into_iter().filter(is_there);
    found.map(|label| format!(" for {label}")).collect()
}

/// How many test worlds have a machine now.
fn count_worlds(ledger: &FakeLedger) -> usize {
    let rows = run(ledger.machines()).unwrap().into_iter();
    let there = rows.filter(|row| row.state != MachineState::Gone && row.world != World::Live);
    let worlds: BTreeSet<_> = there.map(|row| row.world).collect();
    worlds.len()
}

impl Eyes {
    fn new(ledger: &Arc<FakeLedger>, live: &Arc<FakeLive>, fleet: &Arc<FakeFleet>) -> Self {
        Self {
            ledger: ledger.clone(),
            live: live.clone(),
            fleet: fleet.clone(),
            new_app: Arc::new(Mutex::new(GOOD)),
            asked: Asked::default(),
            in_the_copies: Arc::default(),
            asked_on: Arc::default(),
            counts: Arc::default(),
            owner_fails: Arc::default(),
            joined_later: Arc::default(),
            taken_away: Arc::default(),
            trouble: Arc::default(),
            ran: Arc::default(),
            without: Arc::new(Mutex::new(is_missing)),
            compared: Arc::default(),
        }
    }

    /// The world is ready for a visit of this person. A version in it is a fresh fork of the one that people get, or the
    /// tests say nothing about that one. The plain new app can be another build of itself: the run makes one to see
    /// whether that works now.
    fn look(&self, world: &TestWorld, who: &PersonId) -> Runs {
        let row = run(self.ledger.machine(&world.app)).unwrap().unwrap();
        let Purpose::App(serves) = row.purpose else {
            panic!("it runs no app");
        };
        let id = World::Test(world.id.clone());
        let rows = self.live.point(&id).unwrap();
        let data = if rows.school().assignments == School::invented().assignments {
            Data::School
        } else {
            Data::LiveCopy
        };
        let runs = match &serves {
            Serves::Everyone { release: of } => Runs {
                version: None,
                text: (*self.new_app.lock().unwrap()).to_owned(),
                is_new: *of == release(NEW),
                data,
            },
            Serves::Shared { version } => {
                let record = run(self.ledger.version(version)).unwrap().unwrap();
                let build = record.build.as_ref().unwrap();
                let copy = self.fleet.copy_of(&world.id).unwrap();
                let published = &build.clean_point;
                assert_eq!(copy.app, *published, "{version} starts elsewhere");
                Runs {
                    text: text_of(&record),
                    is_new: build.release == release(NEW),
                    version: Some(record),
                    data,
                }
            }
            Serves::Private { .. } => panic!("all test people use the same machine"),
        };
        let expected = release(if runs.is_new { NEW } else { OLD });
        assert_eq!(*rows.release(), expected, "another release is live in it");
        assert_eq!(rows.gate(), Gate::Open);
        let changes = self.live.migrations(&id).unwrap();
        match data {
            Data::LiveCopy => {
                let all: Vec<_> = migrations().into_iter().map(|one| one.id).collect();
                assert_eq!(changes, if runs.is_new { all } else { vec![] });
            }
            // It was made for its release. Nobody changes it a second time.
            Data::School => {
                assert_eq!(changes, [contract_2().id]);
                assert_eq!(rows.last_switch(), None);
            }
        }
        let access = run(self.live.access(&id, who)).unwrap().unwrap();
        assert_eq!(*access.version(), serves.app_version(), "{who} uses it");
        runs
    }

    /// Is this wish in the app, or in one that it is built on?
    fn has(&self, runs: &Runs, wish: &FamilyId) -> bool {
        let mut version = runs.version.clone();
        while let Some(record) = version {
            if record.family == *wish {
                return true;
            }
            version = match &record.parent {
                AppVersion::Main => None,
                AppVersion::Wish(parent) => run(self.ledger.version(parent)).unwrap(),
            };
        }
        false
    }

    fn note(&self, what: String, data: Data) {
        self.asked_on.lock().unwrap().push((what.clone(), data));
        self.asked.lock().unwrap().push(what);
    }

    fn check(
        &self,
        check: &Check,
        wish: Option<&FamilyId>,
        world: &TestWorld,
    ) -> Result<CheckRun, CheckError> {
        let runs = self.look(world, &check.scenes.as_slice()[0].person);
        assert!(runs.is_new, "the old app needs no check");
        if self.trouble.ledger_goes_away.swap(false, Ordering::SeqCst) {
            for _ in 0..50 {
                self.ledger
                    .faults
                    .next(LedgerCall::Save, LedgerFault::Fails);
            }
            return Err(our_failure());
        }
        let (own, label) = (runs.name(), looked_for(check));
        let is_compared = self.compared.lock().unwrap().contains(&world.id);
        assert!(!is_compared, "the comparison has left something there");
        if let Some(wish) = wish.filter(|wish| !self.has(&runs, wish)) {
            assert_eq!(count_worlds(&self.ledger), 1, "others take up room");
            let what = format!("check of {wish}{label} without it, in {own}");
            self.note(what, runs.data);
            self.ran
                .lock()
                .unwrap()
                .push((world.id.clone(), Some(wish.clone())));
            let ends = *self.without.lock().unwrap();
            return ends(check);
        }
        if own == "main" {
            assert_eq!(count_worlds(&self.ledger), 1, "others take up room");
            if self.trouble.main_app.load(Ordering::SeqCst) {
                return Err(our_failure());
            }
        }
        let (what, is_own) = match wish {
            None if only_reads(check) => (READS.to_owned(), false),
            None => (TYPES.to_owned(), false),
            Some(wish) => (format!("check of {wish}"), wish.as_str() == own),
        };
        let owner_fails = *self.owner_fails.lock().unwrap() == Some((&*what, runs.data, own));
        self.note(format!("{what}{label} on {own}"), runs.data);
        let mut ran = self.ran.lock().unwrap();
        let before = ran.iter().filter(|(id, _)| *id == world.id);
        let mut others = before.map(|(_, of)| of.as_ref()).filter(|of| *of != wish);
        let after_a_wish = others.clone().any(|of| of.is_some());
        let after_the_owner = others.any(|of| of.is_none());
        ran.push((world.id.clone(), wish.cloned()));
        drop(ran);
        let counts = wish.is_some_and(|wish| self.counts.lock().unwrap().contains(wish));
        let is_miscounted = counts && runs.data == Data::LiveCopy;
        let fails = match runs.text.as_str() {
            _ if is_miscounted || owner_fails => true,
            HANGS_UP if is_own || own == "main" => return Ok(hung_up(check)),
            BROKEN => is_own,
            TOO_LARGE => is_own || own == "main",
            BREAKS_PARENT => wish.is_some() && !is_own,
            BREAKS_APP => wish.is_none(),
            HIDES => after_a_wish,
            DISTURBED => after_the_owner,
            _ => false,
        };
        let planned = if fails { failure_of(&runs.text) } else { &[] };
        Ok(check_run(check, planned).unwrap())
    }

    fn compare(&self, worlds: &Worlds<'_>) -> Compared {
        let who = &worlds.new_check.scenes.as_slice()[0].person;
        let all = [
            worlds.old,
            worlds.old_again,
            worlds.old_with_wish,
            worlds.new,
            worlds.new_with_wish,
        ];
        let names: BTreeSet<_> = all.iter().map(|world| world.id.as_str()).collect();
        assert_eq!(names.len(), 5, "each has its own copy");
        assert_eq!(count_worlds(&self.ledger), 5, "others take up room");
        let ran = self.ran.lock().unwrap();
        let has_run = |world: &&TestWorld| ran.iter().any(|(id, _)| *id == world.id);
        assert!(!all.iter().any(has_run), "a check has left something there");
        drop(ran);
        let ids = all.iter().map(|world| world.id.clone());
        self.compared.lock().unwrap().extend(ids);
        for one in worlds.people {
            for world in all {
                self.look(world, one);
            }
        }
        let [old, again, old_wish, new, new_wish] = all.map(|world| self.look(world, who));
        let is_new = [&old, &again, &old_wish, &new, &new_wish].map(|runs| runs.is_new);
        assert_eq!(is_new, [false, false, false, true, true]);
        assert_eq!(old_wish.name(), new_wish.name());
        assert_eq!([old.name(), again.name()], [new.name(); 2]);
        assert_ne!(new.name(), new_wish.name());
        let sides = [new_wish.name(), new.name()].join(" with ");
        let what = format!("comparison of {sides}{}", both_look_for(worlds));
        let all_data = [&old, &again, &old_wish, &new, &new_wish].map(|runs| runs.data);
        assert_eq!(all_data, [new_wish.data; 5]);
        self.note(what, new_wish.data);
        let verdict = match new_wish.text.as_str() {
            DIFFERS => Verdict::Failed,
            LOOKS_NEW | LOOKS_NEW_TOO => Verdict::LooksDifferent,
            NOT_COMPARED | SILENT => Verdict::Unsure,
            _ => Verdict::Passed,
        };
        let failure = match new_wish.text.as_str() {
            DIFFERS => Some(another_page()),
            SILENT => Some(no_page()),
            _ => None,
        };
        let is_known = matches!(verdict, Verdict::Passed | Verdict::LooksDifferent);
        Compared {
            differs: (verdict == Verdict::LooksDifferent).then(two_pages),
            not_seen: NotSeen {
                check_step: (new_wish.text == NOT_REACHED).then(first_step),
                ..if is_known {
                    not_seen()
                } else {
                    Default::default()
                }
            },
            verdict,
            failure,
        }
    }

    /// Both run the plain new app, and everybody who plays there uses it.
    fn twice(&self, twice: &Twice<'_>) -> Itself {
        assert_eq!(twice.release.id, release(NEW));
        assert_ne!(twice.one.id, twice.other.id, "each has its own copy");
        assert_eq!(count_worlds(&self.ledger), 2, "others take up room");
        for world in [twice.one, twice.other] {
            for who in [TEACHER, PLAYER] {
                let runs = self.look(world, &person(who));
                assert_eq!((runs.name(), runs.is_new), ("main", true));
                assert_eq!(runs.data, Data::LiveCopy);
            }
        }
        self.note("the new app with itself".to_owned(), Data::LiveCopy);
        Itself::Same
    }

    /// A page of the plain new app, for somebody who looks how quick our server is. Nothing of a version may
    /// be there, because it could be what is slow.
    fn page(&self, asked: &Asking, speed: &Speed) -> Result<Observation, VisitError> {
        assert_eq!(count_worlds(&self.ledger), 1, "others take up room");
        let row = run(self.ledger.machine(&asked.machine)).unwrap().unwrap();
        let World::Test(id) = row.world else {
            panic!("it is the live system");
        };
        let world = TestWorld {
            id,
            app: row.id.clone(),
            database: row.id,
            beside: None,
        };
        let runs = self.look(&world, &asked.person);
        assert_eq!((runs.name(), runs.is_new), ("main", true));
        let number: usize = asked.request.path[1..].parse().unwrap_or(1);
        match &speed.last {
            Some(error) if number == speed.pages => Err(error.clone()),
            _ if number == speed.pages => Ok(html(200, "The last page")),
            _ => Ok(html(200, &format!("<a href=\"/{}\">Next</a>", number + 1))),
        }
    }

    fn records(&self, one: &OnePerson<'_>) -> Result<Verdict, CheckError> {
        assert_ne!(one.old_with_wish.id, one.new_with_wish.id);
        assert_eq!(count_worlds(&self.ledger), 2, "others take up room");
        let old = self.look(one.old_with_wish, one.person);
        let new = self.look(one.new_with_wish, one.person);
        assert_eq!((old.is_new, new.is_new), (false, true));
        assert_eq!([old.name(), new.name()], [one.family.as_str(); 2]);
        for world in [one.old_with_wish, one.new_with_wish] {
            let world = World::Test(world.id.clone());
            let kept = extra(one.family.as_str(), "kept");
            let found = run(self.live.record(&world, one.person, &kept)).unwrap();
            let joined_later = self.joined_later.lock().unwrap().contains(one.person);
            let record = (
                one.person.clone(),
                one.family.to_string(),
                "kept".to_owned(),
            );
            let is_taken_away = self.taken_away.lock().unwrap().contains(&record);
            assert!(
                found.is_some() || joined_later || is_taken_away,
                "no copy of the live database"
            );
        }
        let keys = [one.old_with_wish, one.new_with_wish].map(|world| {
            let world = World::Test(world.id.clone());
            let keys = run(self.live.records(&world, one.person, one.family)).unwrap();
            let keys = keys.into_iter().map(|key| key.to_string());
            keys.collect::<Vec<_>>()
        });
        assert_eq!(keys[0], keys[1], "both worlds are from the same copy");
        let has_late = keys[0].iter().any(|key| key.starts_with(LATE));
        let seen = (one.person.clone(), keys[0].clone());
        self.in_the_copies.lock().unwrap().push(seen);
        if let Some(happens) = self.trouble.meanwhile.lock().unwrap().take() {
            happens();
        }
        if takes_one(&self.trouble.records) {
            return Err(our_failure());
        }
        if takes_one(&self.trouble.records_unsure) {
            return Ok(Verdict::Unsure);
        }
        let what = format!("records of {} in {}", one.person, new.name());
        self.note(what, new.data);
        Ok(match new.text.as_str() {
            LOSES => Verdict::Failed,
            LOSES_LATE if has_late => Verdict::Failed,
            LOSES_ONE if *one.person == person("pupil-1") => Verdict::Failed,
            _ => Verdict::Passed,
        })
    }
}

fn takes_one(left: &AtomicUsize) -> bool {
    let one_less = |left: usize| left.checked_sub(1);
    let taken = left.try_update(Ordering::SeqCst, Ordering::SeqCst, one_less);
    taken.is_ok()
}

/// What the comparison keeps of a page that looks different.
pub fn two_pages() -> Differs {
    let page = |text: &str| KeptPage {
        address: Route::new("/messages").unwrap(),
        html: format!("<main>{text}</main>"),
        styles: BTreeMap::new(),
    };
    Differs {
        pairs: vec![PagePair {
            place: "journey check, step 1, on /messages".to_owned(),
            old: page("before"),
            new: page("after"),
            in_pieces: false,
        }],
        left_out: vec!["journey check, step 2, on /".to_owned()],
        in_pieces: false,
    }
}

pub fn not_seen() -> NotSeen {
    NotSeen {
        pages: ["/messages".to_owned()].into(),
        journeys: [JourneyId::new("teacher").unwrap()].into(),
        check_step: None,
    }
}

/// The first one that no world could do.
pub fn first_step() -> String {
    "journey check, step 2, on /assignments".to_owned()
}

pub fn another_page() -> LastFailure {
    let why = "/steps shows something else".to_owned();
    LastFailure::OtherTest { why }
}

pub fn no_page() -> LastFailure {
    let why = "no answer at /steps".to_owned();
    LastFailure::OtherTest { why }
}

/// The pages of the plain new app. Time passes only here.
fn visits(eyes: Eyes, speed: Arc<Mutex<Speed>>, clock: Arc<FakeClock>) -> Arc<FakeApp> {
    Arc::new(FakeApp::new(move |asked| {
        let speed = speed.lock().unwrap().clone();
        clock.pass(speed.seconds);
        eyes.page(asked, &speed)
    }))
}

fn seam<T: ?Sized>(places: &Arc<Places>, inner: Arc<T>) -> Arc<Seam<T>> {
    let places = places.clone();
    Arc::new(Seam { inner, places })
}

impl Stage {
    pub fn new(wishes: &[Wish]) -> Self {
        Self::in_school(School::invented(), wishes)
    }

    /// The live school is this one, with a task that somebody has set since. No invented school has that.
    pub fn in_school(mut school: School, wishes: &[Wish]) -> Self {
        let mut task = school.assignments[0].clone();
        task.id = 99.try_into().unwrap();
        school.assignments.push(task);
        let stage = run(Self::build(school));
        for wish in wishes {
            stage.add(wish);
        }
        stage
    }

    async fn build(school: School) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(school, release(OLD)));
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone())
            .with_live(live.clone())
            .with_database(database.clone());
        let fleet = Arc::new(fleet);
        let releases = releases(&fleet);
        goes_live(&fleet).await;
        let eyes = Eyes::new(&ledger, &live, &fleet);
        let [checks, compares, records, looks_twice] = std::array::from_fn(|_| eyes.clone());
        let speed = Arc::<Mutex<Speed>>::default();
        let stage = Self {
            visits: visits(eyes.clone(), speed.clone(), clock.clone()),
            builds: Arc::new(FakeBuildAgain::new(fleet.clone())),
            real_builds: Mutex::default(),
            checks: Arc::new(FakeChecks::new(move |check, wish, world| {
                checks.check(check, wish, world)
            })),
            four_way: Arc::new(
                FakeFourWay::new(move |worlds| compares.compare(worlds))
                    .with_twice(move |twice| looks_twice.twice(twice)),
            ),
            records: Arc::new(FakeRecords::new(move |one| records.records(one))),
            old_with_new: Arc::default(),
            kept: Arc::default(),
            yeses: Arc::new(FakeOpenYeses::new(live.clone(), ledger.clone())),
            asked: eyes.asked,
            in_the_copies: eyes.in_the_copies,
            asked_on: eyes.asked_on,
            counts: eyes.counts,
            owner_fails: eyes.owner_fails,
            slow: Arc::default(),
            slow_without: Arc::default(),
            opened: Arc::default(),
            joined_later: eyes.joined_later,
            taken_away: eyes.taken_away,
            trouble: eyes.trouble,
            without: eyes.without,
            speed,
            old_tests_have_worlds: AtomicBool::new(false),
            ids: Arc::default(),
            platform,
            ledger,
            live,
            fleet,
            database,
            releases,
            clock,
            new_app: eyes.new_app,
        };
        stage.four_way.people.lock().unwrap().insert(person(PLAYER));
        stage
    }

    /// The new release gets a second check of the owner, which types nothing.
    pub fn owner_also_reads(&self) {
        let mut new = run(self.releases.release(&release(NEW))).unwrap();
        new.owner_checks.push(check_of(TEACHER));
        self.releases.add(new);
    }

    /// The only check of the owner in the new release opens a page and types nothing.
    pub fn owner_only_reads(&self) {
        let mut new = run(self.releases.release(&release(NEW))).unwrap();
        new.owner_checks = vec![check_of(TEACHER)];
        self.releases.add(new);
    }

    fn add(&self, wish: &Wish) {
        let id = version(wish.id);
        for (number, makes) in (1..).zip(wish.tries) {
            let makes = match *makes {
                GOOD if number == 1 => Makes::CarriedOver,
                NOT_USABLE => Makes::NotUsable,
                UNANSWERED => Makes::NoAnswer,
                NOT_NOW => Makes::NotNow,
                text => Makes::Rebuilt(text.to_owned()),
            };
            self.builds.plan(&id, number, makes);
        }
        self.old_with_new.says(&id, wish.old);
        let parent = match wish.parent {
            "main" => run(self.ledger.base(&release(OLD))).unwrap().unwrap().point,
            parent => self.version(parent).build.unwrap().clean_point,
        };
        let page = file(&format!("pages/{}.php", wish.id), GOOD);
        let new = NewBuild {
            version: id.clone(),
            parent,
            files: vec![page.clone()],
        };
        let mut record = built(wish.id);
        record.author = person(wish.people.first().unwrap_or(&"pupil-1"));
        record.parent = uses(wish.parent);
        let build = record.build.as_mut().unwrap();
        build.check = check_of(TESTER).into();
        build.clean_point = run(self.fleet.publish(&new)).unwrap();
        build.files = [(page.path.clone(), Hash::of(&page.content))].into();
        let block = Block::New {
            file: page.path,
            content: GOOD.to_owned(),
        };
        build.change = Few::new(vec![block]).unwrap();
        run(self.ledger.save_version(&record)).unwrap();
        for name in wish.people {
            self.moves(name, wish.id);
            assert!(self.saves(name, wish.id, "kept"));
        }
    }

    pub fn version(&self, id: &str) -> VersionRecord {
        run(self.ledger.version(&version(id))).unwrap().unwrap()
    }

    pub fn change_version(&self, id: &str, change: impl FnOnce(&mut VersionRecord)) {
        let mut record = self.version(id);
        change(&mut record);
        run(self.ledger.save_version(&record)).unwrap();
    }

    pub fn has_check(&self, id: &str, check: SavedCheck) {
        self.change_version(id, |record| record.build.as_mut().unwrap().check = check);
    }

    pub fn change_release(&self, change: impl FnOnce(&mut NewRelease)) {
        let mut new = run(self.releases.release(&release(NEW))).unwrap();
        change(&mut new);
        self.releases.add(new);
    }

    /// The new release calls these labels something else.
    pub fn renames(&self, entries: &[(&str, &str)]) {
        let entries = entries.iter().map(|(from, to)| label_rename(from, to));
        self.change_release(|new| new.label_renames = entries.collect());
    }

    /// The person chooses this version, and opens a page of it.
    pub fn moves(&self, name: &str, id: &str) {
        self.change(name, AccessChange::MoveTo(uses(id)));
        let id = person(name);
        let access = run(self.live.access(&World::Live, &id)).unwrap().unwrap();
        if let AppVersion::Wish(version) = access.version() {
            let serves = private(version, &id, access.epoch());
            drop(run(self.fleet.lease(&World::Live, &serves)).unwrap());
        }
    }

    pub fn change(&self, name: &str, change: AccessChange) {
        let (world, id) = (World::Live, person(name));
        let changed = self.live.change_access(&world, &id, &change, school_time());
        run(changed).unwrap();
    }

    /// Saves a small record of this wish through the version that the person uses now.
    pub fn saves(&self, name: &str, family: &str, key: &str) -> bool {
        self.saves_as(name, family, key, key)
    }

    /// The same, with this text in it.
    pub fn saves_as(&self, name: &str, family: &str, key: &str, text: &str) -> bool {
        let form = format!("{family} {key} {text}");
        self.writes(
            name,
            family,
            &form,
            &put(family, key, serde_json::json!(text)),
        )
    }

    /// They take one of their small records away.
    pub fn deletes(&self, name: &str, family: &str, key: &str) -> bool {
        let form = format!("{family} {key} away");
        let is_done = self.writes(name, family, &form, &Write::DeleteExtra(extra(family, key)));
        if is_done {
            let record = (person(name), family.to_owned(), key.to_owned());
            self.taken_away.lock().unwrap().insert(record);
        }
        is_done
    }

    /// In the version that they use. `false`: they use none, or it was refused.
    fn writes(&self, name: &str, family: &str, form: &str, write: &Write) -> bool {
        let access = run(self.live.access(&World::Live, &person(name)))
            .unwrap()
            .unwrap();
        let AppVersion::Wish(version) = access.version() else {
            return false;
        };
        let mut who = Visitor::new(name).sends(form);
        who.release = self.live_release();
        let who = who.on(version.as_str(), family, access.epoch());
        run(self.live.save(&who.arrive(), step(1), write, who.now)).is_ok()
    }

    pub fn has(&self, name: &str, family: &str, key: &str) -> bool {
        let (world, id) = (World::Live, person(name));
        let record = extra(family, key);
        run(self.live.record(&world, &id, &record))
            .unwrap()
            .is_some()
    }

    pub fn worlds(&self) -> usize {
        count_worlds(&self.ledger)
    }

    pub fn live_release(&self) -> ReleaseId {
        self.live.point(&World::Live).unwrap().release().clone()
    }

    /// `"main"`, `"steps, old"` or `"steps, new"`.
    pub fn uses(&self, name: &str) -> String {
        let access = run(self.live.access(&World::Live, &person(name)));
        match access.unwrap().unwrap().version() {
            AppVersion::Main => "main".to_owned(),
            AppVersion::Wish(id) => {
                let record = self.version(id.as_str());
                let age = if record.id.as_str() == record.family.as_str() {
                    "old"
                } else {
                    "new"
                };
                format!("{}, {age}", record.family)
            }
        }
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    pub fn times_asked(&self, what: &str) -> usize {
        self.asked().iter().filter(|one| *one == what).count()
    }

    /// The program from its start. Nobody has called `recover` yet, so its gate for pages is closed.
    pub fn start(&self, places: Places) -> Program {
        self.start_with(places, None)
    }

    /// The same, and each step of a version waits.
    pub fn start_with(&self, places: Places, steps: Option<&Steps>) -> Program {
        let places = Arc::new(places);
        let ledger = seam(&places, self.ledger.clone());
        self.start_on(places, ledger, steps)
    }

    /// The run reads and writes through this ledger, and everything else as always.
    pub fn start_on(
        &self,
        places: Arc<Places>,
        ledger: Arc<dyn Ledger>,
        steps: Option<&Steps>,
    ) -> Program {
        let gate = FakeGate::default();
        run(gate.close());
        let pages = Arc::new(Pages {
            gate,
            live: self.live.clone(),
            let_in: Mutex::default(),
            last_moment: Mutex::default(),
        });
        let (copier, switcher) = self.copier_and_switcher(&places, &pages);
        let live = seam(&places, self.live.clone());
        let updates = Updates::new(Parts {
            ledger,
            live: live.clone(),
            release: live,
            fleet: self.held_fleet(&places, steps),
            releases: self.releases.clone(),
            build: self.held::<dyn BuildAgain>(
                seam(&places, self.written_first() as Arc<dyn BuildAgain>),
                steps,
            ),
            checks: self.held::<dyn Checks>(seam(&places, self.slow_checks()), steps),
            four_way: self.held::<dyn FourWay>(
                seam(&places, self.four_way.clone() as Arc<dyn FourWay>),
                steps,
            ),
            records: self.held::<dyn RecordsOfPeople>(
                seam(&places, self.records.clone() as Arc<dyn RecordsOfPeople>),
                steps,
            ),
            old_with_new: self.old_with_new(&places, &pages, steps),
            observations: seam(&places, self.visits.clone()),
            kept: seam(&places, self.kept.clone()),
            copier: Arc::new(copier),
            switcher: Arc::new(switcher),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            known_pages: ["/", "/messages"].map(Into::into).into(),
        });
        Program {
            updates,
            pages,
            places,
        }
    }

    fn held<T: ?Sized>(&self, inner: Arc<T>, steps: Option<&Steps>) -> Arc<Held<T>> {
        Arc::new(Held {
            inner,
            ledger: self.ledger.clone(),
            steps: steps.cloned(),
            copier: None,
        })
    }

    fn fails_after_a_removal(&self) -> Box<dyn Fn(&Retire) + Send + Sync> {
        let (trouble, ledger) = (self.trouble.clone(), self.ledger.clone());
        Box::new(move |what| {
            let is_build = matches!(what, Retire::Version(_));
            if is_build && trouble.after_a_removal.swap(false, Ordering::SeqCst) {
                ledger.faults.next(LedgerCall::Save, LedgerFault::Fails);
            }
        })
    }

    fn held_fleet(&self, places: &Arc<Places>, steps: Option<&Steps>) -> Arc<dyn Fleet> {
        let fleet = seam(places, self.fleet.clone());
        match steps.filter(|_| self.trouble.removals_wait.load(Ordering::SeqCst)) {
            None => fleet,
            Some(steps) => Arc::new(HeldFleet {
                inner: fleet,
                turnstile: steps.clone(),
                waits: |call| match call {
                    Call::Retire(Retire::Version(id)) => Some(Step {
                        of: id.to_string(),
                        what: What::Remove,
                    }),
                    Call::Retire(Retire::Worlds(_)) => Some(Step {
                        of: "worlds".to_owned(),
                        what: What::Remove,
                    }),
                    Call::CopyWorld | Call::Retire(_) => None,
                },
                removed: self.fails_after_a_removal(),
            }),
        }
    }

    fn old_with_new(
        &self,
        places: &Arc<Places>,
        pages: &Arc<Pages>,
        steps: Option<&Steps>,
    ) -> Arc<Held<dyn OldWithNew>> {
        let has_worlds = self.old_tests_have_worlds.load(Ordering::SeqCst);
        // Its calls are no places of the program.
        let copier = has_worlds.then(|| self.copier_and_switcher(&Arc::default(), pages).0);
        Arc::new(Held {
            inner: seam(places, self.old_with_new.clone() as Arc<dyn OldWithNew>),
            ledger: self.ledger.clone(),
            steps: steps.cloned(),
            copier: copier.map(Arc::new),
        })
    }

    fn copier_and_switcher(&self, places: &Arc<Places>, pages: &Arc<Pages>) -> (Copier, Switcher) {
        let connections = FakeConnections::new(self.platform.clone(), self.live.clone());
        let machine = run(self.database.machine()).unwrap();
        connections.starts_with(World::Live, machine);
        let ledger = seam(places, self.ledger.clone());
        let log: Arc<dyn OperationLog> = ledger.clone();
        let runner = Arc::new(Runner::new(log, places.clone()));
        let live = seam(places, self.live.clone());
        let database = seam(places, self.database.clone());
        let fleet = seam(places, self.fleet.clone());
        let one_pause = OnePause::default();
        let copier = Copier::new(copy::Parts {
            runner: runner.clone(),
            ledger: ledger.clone(),
            release: live.clone(),
            pages: seam(places, pages.clone()),
            points: database.clone(),
            database: database.clone(),
            fleet: fleet.clone(),
            connections: seam(places, Arc::new(connections)),
            schools: seam(places, Arc::new(self.schools())),
            limit: Arc::new(NoLimit),
            one_pause: one_pause.clone(),
        });
        let switcher = Switcher::new(switch::Parts {
            runner,
            ledger,
            live: live.clone(),
            release: live,
            pages: seam(places, pages.clone()),
            points: database.clone(),
            database,
            fleet,
            yeses: seam(places, self.yeses.clone()),
            limit: Arc::new(Limit(places.clone())),
            one_pause,
        });
        (copier, switcher)
    }

    fn slow_checks(&self) -> Arc<dyn Checks> {
        let (slow, ledger) = (self.slow.clone(), self.ledger.clone());
        let slow_without = self.slow_without.clone();
        Arc::new(SlowChecks {
            inner: self.checks.clone(),
            clock: self.clock.clone(),
            slowness: Box::new(move |wish, world| {
                let steps = Some(family("steps"));
                let app = run(ledger.machine(&world.app)).unwrap().unwrap().purpose;
                let runs = if let Purpose::App(Serves::Shared { version }) = app {
                    run(ledger.version(&version)).unwrap().map(|row| row.family)
                } else {
                    None
                };
                if runs != steps {
                    let pages = *slow_without.lock().unwrap();
                    return pages.filter(|_| wish == steps.as_ref());
                }
                let (which, pages) = slow.lock().unwrap().clone()?;
                (which.as_ref() == wish).then_some(pages)
            }),
            opened: self.opened.clone(),
        })
    }

    fn schools(&self) -> FakeSchools {
        FakeSchools(self.platform.clone(), self.database.clone())
    }

    fn written_first(&self) -> Arc<WrittenFirst> {
        let real = self.real_builds.lock().unwrap().clone();
        Arc::new(WrittenFirst {
            builds: real.unwrap_or_else(|| self.builds.clone()),
            ledger: self.ledger.clone(),
            trouble: self.trouble.clone(),
        })
    }

    /// A program that has started and recovered.
    pub fn program(&self) -> Program {
        let program = self.start(Places::default());
        assert_eq!(run(program.updates.recover()), Ok(()));
        program
    }

    /// Starts the program again until nothing is cut off any more.
    pub fn program_after_a_crash(&self) -> Program {
        for _ in 0..4 {
            let program = self.start(Places::default());
            if run(program.updates.recover()).is_ok() {
                return program;
            }
        }
        panic!("the repair does not end");
    }

    /// The same, and goes on to the end.
    pub fn repair(&self) -> Program {
        let program = self.program_after_a_crash();
        program.goes_on();
        program
    }

    pub fn begins(&self, program: &Program) -> UpdateId {
        run(program.updates.begin(&release(NEW))).unwrap()
    }

    /// The whole update, in one program. Nobody has to answer anything.
    pub fn updates(&self) -> Program {
        let program = self.program();
        self.begins(&program);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        program
    }

    pub fn record(&self) -> UpdateRecord {
        let all = run(self.ledger.updates()).unwrap();
        assert_eq!(all.len(), 1, "one update");
        all.into_iter().next().unwrap()
    }

    /// The new build of this wish, as the update has it now.
    pub fn candidate(&self, id: &str) -> Option<Candidate> {
        let tries = self.record().versions.get(&version(id))?.tries.clone()?;
        match tries.last {
            Try::Built(candidate) => Some(candidate),
            Try::Running | Try::NotUsable => None,
        }
    }

    /// How many rounds of tests of the new build of this wish count.
    pub fn rounds(&self, id: &str) -> u8 {
        let build = self.candidate(id).unwrap().build;
        yours_updates::plan::rounds(&self.record(), &version(id), &build)
    }

    /// How many goes at the last try of this wish count.
    pub fn goes(&self, id: &str) -> u8 {
        let record = self.record();
        record.versions.get(&version(id)).map_or(0, |row| row.goes)
    }

    /// The keys of the records of this person in the copy, for each test of them.
    pub fn in_the_copies(&self, name: &str) -> Vec<Vec<String>> {
        let all = self.in_the_copies.lock().unwrap();
        let its = all.iter().filter(|(who, _)| *who == person(name));
        its.map(|(_, keys)| keys.clone()).collect()
    }

    /// How often each person began to look around in the plain new app.
    pub fn speed_looks(&self, name: &str) -> usize {
        let asked = self.visits.asked().into_iter();
        let begins = asked.filter(|one| one.request.path == "/" && one.person == person(name));
        begins.count()
    }

    pub fn ledger_is_back(&self) {
        let record = self.record();
        while run(self.ledger.save_update(&record)).is_err() {}
    }

    /// What has to hold when no update is going on, however it ended. The answer is `true` for the new
    /// release.
    pub fn check(&self, program: &Program) -> bool {
        let live = run(self.live.live(&World::Live)).unwrap();
        let is_new = live.release == release(NEW);
        let record = self.record();
        assert!(record.cleared_up);
        assert_eq!(
            record.state == yours_core::version::UpdateState::Done,
            is_new
        );
        assert_eq!(is_new, live.last_switch.is_some());
        let changes = self.live.migrations(&World::Live).unwrap().len();
        assert_eq!(changes, if is_new { migrations().len() } else { 0 });

        assert!(!program.pages.gate.is_closed(), "pages wait for ever");
        assert_eq!(run(self.live.gate(&World::Live)), Ok(Gate::Open));
        assert_eq!(run(self.ledger.open_operations()).unwrap(), vec![]);
        self.nothing_is_left();
        assert_eq!(self.kept.all(), [], "pages of people are left");
        self.everybody_has_an_app();
        is_new
    }

    /// Every machine and every point belongs to something that is used.
    pub fn nothing_is_left(&self) {
        let rows = run(self.ledger.machines()).unwrap().into_iter();
        let there: Vec<_> = rows.filter(|row| row.state != MachineState::Gone).collect();
        for row in &there {
            assert_eq!(row.world, World::Live, "a test world is left: {row:?}");
        }
        let live = self.live_release();
        for row in &there {
            if let Purpose::App(Serves::Everyone { release }) = &row.purpose {
                assert_eq!(*release, live, "the main app of another release");
            }
        }
        let mut machines: BTreeSet<_> = there.iter().map(|row| row.id.clone()).collect();
        machines.insert(run(self.database.machine()).unwrap());
        let platform = &*self.platform;
        let mut ours = run(Machines::list(platform, &Which::AllOurs)).unwrap();
        let live = run(self.database.machine()).unwrap();
        ours.retain(|one| one.id == live || !self.is_for_the_cleanup(one.tag.as_ref()));
        let found: BTreeSet<_> = ours.iter().map(|one| one.id.clone()).collect();
        assert_eq!(found, machines, "machines");
        let made_by: BTreeSet<OperationId> = ours
            .into_iter()
            .filter_map(|one| Some(one.tag?.operation))
            .collect();
        let disks = run(Disks::list(platform, &Which::AllOurs)).unwrap();
        let networks = run(Networks::list(platform, &Which::AllOurs)).unwrap();
        let tags = disks.into_iter().map(|one| one.tag);
        for tag in tags.chain(networks.into_iter().map(|one| one.tag)) {
            if self.is_for_the_cleanup(tag.as_ref()) {
                continue;
            }
            assert!(
                made_by.contains(&tag.unwrap().operation),
                "a disk or network"
            );
        }

        let bases = run(self.ledger.bases()).unwrap();
        let live = self.live_release();
        assert_eq!(bases.len(), 1, "the live release has a base, and no other");
        assert_eq!(bases[0].release, live);
        let versions = run(self.ledger.versions()).unwrap().into_iter();
        let points: BTreeSet<PointId> = versions
            .filter_map(|version| Some(version.build?.clean_point))
            .chain([bases[0].point.clone(), bases[0].school.clone()])
            .collect();
        let found = run(Points::list(platform, &Which::AllOurs)).unwrap();
        let found: BTreeSet<_> = found.into_iter().map(|point| point.id).collect();
        assert_eq!(found, points, "points");
    }

    /// A way back that was cut off can leave a second database machine. The regular cleanup of the fleet
    /// removes what an undone operation made, except the machine that is live now.
    fn is_for_the_cleanup(&self, tag: Option<&Tag>) -> bool {
        let operation = tag.map(|tag| run(self.ledger.operation(&tag.operation)).unwrap());
        let Some(Some(operation)) = operation else {
            return false;
        };
        operation.state == OperationState::Undone && operation.kind == switch::KIND
    }

    /// The version of each person has a clean point, and can answer them.
    fn everybody_has_an_app(&self) {
        for (id, access) in run(self.live.everyone(&World::Live)).unwrap() {
            let serves = match access.version() {
                AppVersion::Main => main_app(self.live_release().as_str()),
                AppVersion::Wish(version) => {
                    let record = self.version(version.as_str());
                    assert!(!record.cannot_start, "{id} is on {version}");
                    private(version, &id, access.epoch())
                }
            };
            let lease = run(self.fleet.lease(&World::Live, &serves));
            assert!(lease.is_ok(), "{id} has no app: {lease:?}");
        }
    }
}

fn uses(id: &str) -> AppVersion {
    if id == "main" {
        AppVersion::Main
    } else {
        wish(id)
    }
}

/// Looks into the ledger before each try: a try that nobody wrote down would be given away by a crash.
struct WrittenFirst {
    builds: Arc<dyn BuildAgain>,
    ledger: Arc<FakeLedger>,
    trouble: Arc<Trouble>,
}

impl BuildAgain for WrittenFirst {
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(async move {
            let updates = self.ledger.updates().await.unwrap();
            let going_on = updates.iter().find(|update| !update.cleared_up);
            let row = &going_on.unwrap().versions[&order.old.id];
            let tries = row.tries.as_ref().unwrap();
            assert_eq!((tries.number, &tries.last), (order.number, &Try::Running));
            assert_eq!(count_worlds(&self.ledger), 0, "others take up room");
            let mut built = self.builds.one_try(order).await;
            if let Ok(built) = &mut built
                && self.trouble.another_check.load(Ordering::SeqCst)
            {
                built.build.check = order.old.build.as_ref().unwrap().check.clone();
            }
            if self.trouble.after_a_build.swap(false, Ordering::SeqCst) {
                let faults = &self.ledger.faults;
                faults.next(LedgerCall::Save, LedgerFault::Fails);
            }
            built
        })
    }
}

impl Program {
    /// Calls `go_on` until it waits for something or until there is nothing to do. The last answer.
    /// `Over` counts as a step, because the next call says that no update is going on.
    pub fn goes_on(&self) -> Now {
        for _ in 0..200 {
            match run(self.updates.go_on()) {
                Now::GoOn | Now::Over { .. } => {}
                other @ (Now::NoUpdate | Now::WaitsForOwner(_) | Now::NotNow { .. }) => {
                    return other;
                }
            }
        }
        panic!("it never comes to an end");
    }

    /// Goes on until the update is over, and says how.
    pub fn ends(&self) -> How {
        for _ in 0..200 {
            match run(self.updates.go_on()) {
                Now::GoOn => {}
                Now::Over { how, .. } => return how,
                other @ (Now::NoUpdate | Now::WaitsForOwner(_) | Now::NotNow { .. }) => {
                    panic!("{other:?}")
                }
            }
        }
        panic!("it never comes to an end");
    }

    /// The questions to the owner, after everything else is done.
    pub fn questions(&self) -> Vec<Question> {
        match self.goes_on() {
            Now::WaitsForOwner(questions) => questions,
            other @ (Now::NoUpdate | Now::GoOn | Now::NotNow { .. } | Now::Over { .. }) => {
                panic!("{other:?}")
            }
        }
    }

    pub fn why_not_now(&self) -> String {
        match self.goes_on() {
            Now::NotNow { why } => why,
            other @ (Now::NoUpdate | Now::GoOn | Now::WaitsForOwner(_) | Now::Over { .. }) => {
                panic!("{other:?}")
            }
        }
    }

    /// Goes on until no update is left, as the background work does it: "not now" is only a pause. The
    /// answer is how often it was "not now".
    pub fn goes_on_after_each_pause(&self) -> usize {
        let mut pauses = 0;
        for _ in 0..200 {
            match run(self.updates.go_on()) {
                Now::GoOn | Now::Over { .. } => {}
                Now::NotNow { .. } => pauses += 1,
                Now::NoUpdate => return pauses,
                other @ Now::WaitsForOwner(_) => panic!("{other:?}"),
            }
        }
        panic!("it never comes to an end");
    }

    /// How often the plain new app was built to see whose fault something is.
    pub fn looks(&self) -> usize {
        let calls = self.places.calls().into_iter();
        calls.filter(|call| call == "publish").count()
    }

    /// As far as the program comes before it ends.
    pub fn goes_as_far_as_it_can(&self) {
        while let Some(Now::GoOn) = until_it_ends(self.updates.go_on()) {}
    }
}

pub fn answer(question: &Question, is_fine: bool) -> OwnerSays {
    OwnerSays {
        version: question.version.clone(),
        build: question.build.clone(),
        by: person(OWNER),
        is_fine,
        also_unseen: false,
    }
}

pub fn id(name: &str) -> VersionId {
    version(name)
}
