//! Several troubles in one update, at random places: calls that fail, answers that get lost or come late, and ends of the
//! program. Somebody saves something all the time. Each number is one update. `TROUBLES=217` plays one again, and
//! `TROUBLES=1-5000` plays more than the usual ones:
//!
//! `TROUBLES=217 cargo test --locked -p yours-updates --test run several_troubles -- --nocapture`
//!
//! The fleet and the machine of the live database are fakes. So green says nothing about room, the regular tidying or how
//! the live database really goes back. `way_back_beside.rs` of `control` has these.

use crate::by_number::{Luck, caught, play};
use crate::outside::until_it_ends;
use crate::stage::{BREAKS_APP, BROKEN, GOOD, NEW, Now, Program, Stage, UNANSWERED, Wish, a_wish};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Range, RangeInclusive};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::{Epoch, PointId};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{DataError, Gate, LiveStore, Saved};
use yours_core::ports::platform::{Points, Seen, Which};
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{UpdateState, Verdict};
use yours_testkit::build::{Visitor, person, put, release, school_time, step};
use yours_testkit::fleet::{FakeFleet, FleetCall, FleetFault};
use yours_testkit::gate::FakeGate;
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::live_database::{DatabaseCall, DatabaseFault, FakeDatabase};
use yours_testkit::places::{Place, Places};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::run::NotBegun;
use yours_updates::{copy, switch};

const USUAL: RangeInclusive<usize> = 1..=500;
/// So many times it is "not now" at most, or the program starts again.
const PATIENCE: usize = 60;

const SCHOOL: [Wish; 4] = [
    a_wish("top", &["pupil-1"], &[GOOD, GOOD, GOOD], Some(Unsafe)),
    Wish {
        parent: "top",
        ..a_wish("child", &["pupil-2"], &[GOOD, GOOD, GOOD], None)
    },
    a_wish(
        "stays",
        &["pupil-3"],
        &[BROKEN, UNANSWERED, BREAKS_APP],
        Some(Safe),
    ),
    a_wish(
        "goes",
        &["pupil-4"],
        &[BROKEN, UNANSWERED, BREAKS_APP],
        Some(Unsafe),
    ),
];

#[derive(Debug, Clone, Copy)]
enum Trouble {
    End,
    Live(LiveCall, LiveFault),
    Ledger(LedgerCall, LedgerFault),
    Fleet(FleetCall, FleetFault),
    Platform(PlatformCall, PlatformFault),
    Back(DatabaseFault),
    /// No trouble: somebody saves a small record in their version, so it is not in the copy of now.
    Saves(&'static str, &'static str),
}

/// What is there twice is hit twice as often.
const LIVE_CALLS: [LiveCall; 11] = [
    LiveCall::Everyone,
    LiveCall::Live,
    LiveCall::Gate,
    LiveCall::CloseGate,
    LiveCall::CloseGate,
    LiveCall::OpenGate,
    LiveCall::OpenGate,
    LiveCall::Migrate,
    LiveCall::Migrate,
    LiveCall::Switch,
    LiveCall::Switch,
];
const PLATFORM_CALLS: [PlatformCall; 6] = [
    PlatformCall::Capture,
    PlatformCall::PointReady,
    PlatformCall::Pause,
    PlatformCall::Resume,
    PlatformCall::RemovePoint,
    PlatformCall::ListPoints,
];

fn trouble(luck: &Luck) -> Trouble {
    match luck.below(14) {
        0..=2 => Trouble::End,
        3..=5 => Trouble::Live(
            luck.one_of(&LIVE_CALLS),
            luck.one_of(&[
                LiveFault::Fails,
                LiveFault::Lost,
                LiveFault::LostButDone,
                LiveFault::Late,
            ]),
        ),
        6 | 7 => Trouble::Ledger(
            luck.one_of(&[
                LedgerCall::Read,
                LedgerCall::Save,
                LedgerCall::ReadOperation,
                LedgerCall::SaveOperation,
            ]),
            luck.one_of(&[LedgerFault::Fails, LedgerFault::FailsButDone]),
        ),
        8 => Trouble::Fleet(
            luck.one_of(&[
                FleetCall::BuildBase,
                FleetCall::Publish,
                FleetCall::Lease,
                FleetCall::CopyWorld,
                FleetCall::Retire,
            ]),
            luck.one_of(&[
                FleetFault::Full,
                FleetFault::StillStarting,
                FleetFault::Lost,
                FleetFault::LostButDone,
            ]),
        ),
        9 | 10 => Trouble::Platform(
            luck.one_of(&PLATFORM_CALLS),
            luck.one_of(&[
                PlatformFault::Refused,
                PlatformFault::NotNow,
                PlatformFault::Full,
                PlatformFault::Lost,
                PlatformFault::LostButDone,
            ]),
        ),
        11 => Trouble::Back(luck.one_of(&[
            DatabaseFault::Fails,
            DatabaseFault::Lost,
            DatabaseFault::LostButDone,
        ])),
        _ => {
            let wish = luck.one_of(&SCHOOL);
            Trouble::Saves(wish.people[0], wish.id)
        }
    }
}

/// One update with its troubles. The places are counted from the first program to the last one.
struct Trial {
    plan: Vec<(usize, Trouble)>,
    /// Somebody saves at every so many places.
    every: usize,
    /// In these places no door closes, so a few saves are enough. Each one makes all later ones slower.
    quiet: Range<usize>,
    passed: AtomicUsize,
    names: Mutex<Vec<String>>,
    answered: Mutex<Vec<String>>,
    refused: Mutex<Vec<String>>,
    /// Small records: the person, the wish and the key.
    records: Mutex<Vec<(&'static str, &'static str, String)>>,
    left_by_the_fake: AtomicUsize,
    live: Arc<FakeLive>,
    ledger: Arc<FakeLedger>,
    fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    database: Arc<FakeDatabase>,
    /// The gate of the program that runs now, except while `only_the_copy_is_left`.
    gate: Mutex<Option<FakeGate>>,
}

impl Trial {
    fn new(
        stage: &Stage,
        plan: Vec<(usize, Trouble)>,
        every: usize,
        quiet: Range<usize>,
    ) -> Arc<Self> {
        Arc::new(Self {
            plan,
            every,
            quiet,
            passed: AtomicUsize::new(0),
            names: Mutex::default(),
            answered: Mutex::default(),
            refused: Mutex::default(),
            records: Mutex::default(),
            left_by_the_fake: AtomicUsize::new(0),
            live: stage.live.clone(),
            ledger: stage.ledger.clone(),
            fleet: stage.fleet.clone(),
            platform: stage.platform.clone(),
            database: stage.database.clone(),
            gate: Mutex::default(),
        })
    }

    /// Another program, and the place where it will end by itself.
    fn starts(self: &Arc<Self>, stage: &Stage) -> (Program, Option<usize>) {
        let passed = self.passed.load(Ordering::SeqCst);
        let ends = self.plan.iter().filter_map(|(place, what)| {
            matches!(what, Trouble::End)
                .then(|| place.checked_sub(passed))
                .flatten()
        });
        let end = ends.filter(|place| *place > 0).min();
        let places = end.map_or_else(Places::default, Places::ending_at);
        *self.gate.lock().unwrap() = None;
        let trial = self.clone();
        let hears = move |place: &Place<'_>| trial.comes_to(place.name);
        let program = stage.start(places.watched(Box::new(hears)));
        (program, end)
    }

    fn comes_to(&self, name: &str) {
        let place = self.passed.fetch_add(1, Ordering::SeqCst) + 1;
        self.names.lock().unwrap().push(name.to_owned());
        let every = if self.quiet.contains(&place) {
            self.every.max(25)
        } else {
            self.every
        };
        if place.is_multiple_of(every) {
            self.somebody_saves(place);
        }
        for (_, what) in self.plan.iter().filter(|(at, _)| *at == place) {
            match *what {
                Trouble::End => {}
                Trouble::Live(call, fault) => self.live.faults.next(call, fault),
                Trouble::Ledger(call, fault) => self.ledger.faults.next(call, fault),
                Trouble::Fleet(call, fault) => self.fleet.faults.next(call, fault),
                Trouble::Platform(call, fault) => self.platform.faults.next(call, fault),
                Trouble::Back(fault) => self.database.faults.next(DatabaseCall::GoBack, fault),
                Trouble::Saves(name, wish) => self.saves_a_record(name, wish, place),
            }
        }
    }

    /// Somebody who uses the main app of the release that is live. The gate of the router is asked as little as a save
    /// that runs already asks it.
    fn somebody_saves(&self, place: usize) {
        let text = format!("saved at {place}");
        let rows = self.live.point(&World::Live).unwrap();
        // Nobody may send too much in one hour, so each save has a day of its own.
        let day = school_time().plus(100_000 * u64::try_from(place).unwrap());
        let mut who = Visitor::new("teacher-1").sends(&text).at(day);
        who.release = rows.release().clone();
        if *rows.release() == release(NEW) {
            who.epoch = Epoch::FIRST.next().unwrap();
        }
        let write = Write::CreateMessage(NewMessage {
            to: person("pupil-1"),
            about_pupil: person("pupil-1"),
            text: Text::new(text.clone()).unwrap(),
        });
        match run(self.live.save(&who.arrive(), step(1), &write, who.now)) {
            Ok(Saved::Now(_)) => self.answered.lock().unwrap().push(text),
            Err(DataError::GateClosed) => {
                self.refused.lock().unwrap().push(text);
                let gate = self.gate.lock().unwrap();
                if let Some(gate) = &*gate {
                    assert!(
                        !lets_saves_in(gate),
                        "place {place}: the router lets saves in, and the database refuses them"
                    );
                }
            }
            other => panic!("place {place}: {other:?}"),
        }
    }

    fn saves_a_record(&self, name: &'static str, wish: &'static str, place: usize) {
        // A trouble that was planned for the program can come here.
        let Ok(Some(access)) = run(self.live.access(&World::Live, &person(name))) else {
            return;
        };
        let AppVersion::Wish(version) = access.version() else {
            return;
        };
        let key = format!("late{place}");
        let mut who = Visitor::new(name).sends(&key);
        who.release = self.live.point(&World::Live).unwrap().release().clone();
        let who = who.on(version.as_str(), wish, access.epoch());
        let write = put(wish, &key, serde_json::json!(key));
        match run(self.live.save(&who.arrive(), step(1), &write, who.now)) {
            Ok(Saved::Now(_)) => self.records.lock().unwrap().push((name, wish, key)),
            // The plan has the same save twice.
            Ok(Saved::Before(_)) | Err(DataError::GateClosed) => {}
            other => panic!("place {place}: {other:?}"),
        }
    }

    /// A start could not repair a copy that still pauses saves, and no switch was cut off. People are let in all the same,
    /// because reading does no harm (`end_what_was_cut_off`), and the database refuses what they save.
    fn only_the_copy_is_left(&self) -> bool {
        // As after a start: none of the planned failures is in it.
        let open = run(self.ledger.open_again().open_operations()).unwrap();
        let is_there = |kind: &str| open.iter().any(|one| one.kind == kind);
        is_there(copy::KIND) && !is_there(switch::KIND)
    }

    fn forgets_the_rest(&self) {
        self.live.faults.forget();
        self.ledger.faults.forget();
        self.fleet.faults.forget();
        self.platform.faults.forget();
        self.database.faults.forget();
    }
}

/// Would the router send a save to a machine now?
fn lets_saves_in(gate: &FakeGate) -> bool {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    let mut save = std::pin::pin!(gate.save());
    let answer = save.as_mut().poll(&mut context);
    answer.is_ready()
}

/// The update until it is over, over all pauses and starts. How often it had to wait or to start again.
fn goes_through(trial: &Arc<Trial>, stage: &Stage) -> (Program, usize) {
    let (mut troubles, mut pieces, mut is_there) = (0, 0, false);
    'start: loop {
        let (program, end) = trial.starts(stage);
        let mut is_recovered = false;
        loop {
            assert!(troubles < PATIENCE, "it never comes to an end");
            pieces += 1;
            assert!(pieces < 600, "it goes round and round");
            // `None`: it has no answer.
            let is_fine = if !is_recovered {
                // `Recovering` asks again until it is through, and nothing else is done before that.
                until_it_ends(program.updates.recover()).map(|recovered| {
                    is_recovered = recovered.is_ok();
                    let mut gate = Some(program.pages.gate.clone());
                    if !is_recovered && trial.only_the_copy_is_left() {
                        gate = None;
                        program.pages.let_in.lock().unwrap().clear();
                    }
                    *trial.gate.lock().unwrap() = gate;
                    is_recovered
                })
            } else if !is_there {
                // The owner presses the button, and again if it did not work.
                until_it_ends(program.updates.begin(&release(NEW))).map(|begun| {
                    is_there = matches!(begun, Ok(_) | Err(NotBegun::OtherUpdate(_)));
                    is_there
                })
            } else {
                match until_it_ends(program.updates.go_on()) {
                    Some(Now::GoOn | Now::Over { .. }) => Some(true),
                    Some(Now::NotNow { .. }) => Some(false),
                    Some(Now::NoUpdate) => return (program, troubles),
                    Some(other @ Now::WaitsForOwner(_)) => panic!("{other:?}"),
                    None => None,
                }
            };
            // An end at a step has an answer all the same, but nothing of this program goes on.
            if end.is_some_and(|end| program.places.passed() >= end) {
                troubles += 1;
                continue 'start;
            }
            assert!(is_fine.is_some(), "a call never comes back");
            if is_fine == Some(false) {
                troubles += 1;
            }
        }
    }
}

/// The points that nobody names.
fn points_left(stage: &Stage) -> Vec<Seen<PointId>> {
    let versions = run(stage.ledger.versions()).unwrap().into_iter();
    let bases = run(stage.ledger.bases()).unwrap().into_iter();
    let named: BTreeSet<_> = versions
        .filter_map(|version| Some(version.build?.clean_point))
        .chain(bases.flat_map(|base| [base.point, base.school]))
        .collect();
    let all = run(Points::list(&*stage.platform, &Which::AllOurs)).unwrap();
    all.into_iter()
        .filter(|point| !named.contains(&point.id))
        .collect()
}

/// Each of them with the operation that made it.
fn who_made(stage: &Stage, points: Vec<Seen<PointId>>) -> String {
    let all = points.into_iter().map(|point| {
        let made_by = point.tag.map(|tag| {
            let operation = run(stage.ledger.operation(&tag.operation)).unwrap();
            let operation = operation.map(|one| format!("{} {:?}", one.kind, one.state));
            format!("{} step {}: {operation:?}", tag.operation, tag.step)
        });
        format!("{} by {made_by:?}", point.id)
    });
    all.collect::<Vec<_>>().join(", ")
}

/// `FakeFleet` forgets the point of an app if it is taken and then can't be used, and the real fleet removes it
/// (`undo_point`). So such a trouble can leave one point here, and only one that the fleet made: each operation of the
/// update has a row in the ledger.
fn removes_what_only_the_fake_leaves(trial: &Trial, stage: &Stage) {
    let leaves_one = |what: &Trouble| {
        let Trouble::Platform(call, _) = what else {
            return false;
        };
        matches!(call, PlatformCall::Capture | PlatformCall::PointReady)
    };
    let at_most = trial.plan.iter().filter(|(_, what)| leaves_one(what));
    let is_the_fleets = |point: &Seen<PointId>| {
        let tag = point.tag.as_ref();
        tag.is_some_and(|tag| {
            run(stage.ledger.operation(&tag.operation))
                .unwrap()
                .is_none()
        })
    };
    let left = points_left(stage).into_iter().filter(is_the_fleets);
    for point in left.take(at_most.count()) {
        run(Points::remove(&*stage.platform, &point.id)).unwrap();
        trial.left_by_the_fake.fetch_add(1, Ordering::SeqCst);
    }
}

/// What came of it, for the numbers at the end.
fn is_as_it_should_be(trial: &Trial, stage: &Stage, program: &Program) -> String {
    removes_what_only_the_fake_leaves(trial, stage);
    let is_new = stage.check(program);
    let school = stage.live.point(&World::Live).unwrap();
    let times = |text: &String| {
        let all = school.school().messages.iter();
        all.filter(|one| one.text.as_str() == text).count()
    };
    let answered = trial.answered.lock().unwrap();
    let lost: Vec<_> = answered.iter().filter(|text| times(text) != 1).collect();
    assert!(lost.is_empty(), "answered, and not there once: {lost:?}");
    let refused = trial.refused.lock().unwrap();
    let there: Vec<_> = refused.iter().filter(|text| times(text) != 0).collect();
    assert!(there.is_empty(), "refused, and there: {there:?}");
    for (name, wish, key) in trial.records.lock().unwrap().iter() {
        assert!(
            stage.has(name, wish, key),
            "answered, and not there: {key} of {name}"
        );
    }
    for (release, gate) in program.pages.let_in.lock().unwrap().iter() {
        assert_eq!(*gate, Gate::Open, "pages were let in to {release}");
    }
    let record = stage.record();
    let mut now = vec![];
    for wish in SCHOOL {
        let (name, uses) = (wish.people[0], stage.uses(wish.people[0]));
        assert!(stage.has(name, wish.id, "kept"), "a save of {name} is lost");
        let (old, new) = (format!("{}, old", wish.id), format!("{}, new", wish.id));
        if !is_new {
            assert_eq!(uses, old, "nobody was moved");
        } else if uses == new {
            let tested = stage.candidate(wish.id).unwrap();
            let access = run(stage.live.access(&World::Live, &person(name)));
            let access = access.unwrap().unwrap();
            assert_eq!(*access.version(), AppVersion::Wish(tested.version.clone()));
            let mut verdicts = tested
                .found
                .values()
                .chain(tested.records_of.get(&person(name)));
            assert!(tested.found.len() >= 3 && tested.records_of.contains_key(&person(name)));
            assert!(
                verdicts.all(|one| *one == Verdict::Passed),
                "{uses}: {tested:?}"
            );
        } else if uses == old {
            assert_eq!(wish.old, Some(Safe), "{uses}: it is not safe");
        } else {
            assert_eq!(uses, "main");
        }
        now.push(uses);
    }
    let state = if is_new { "switched" } else { "stopped" };
    assert_eq!(record.state == UpdateState::Done, is_new);
    let why = record.why_stopped.unwrap_or_default();
    let forgotten = match trial.left_by_the_fake.load(Ordering::SeqCst) {
        0 => String::new(),
        many => format!(" (and {many} points that only the fake forgets)"),
    };
    format!("{state}: {} {why}{forgotten}", now.join(" | "))
}

/// Where an update without trouble copies and switches: its places, from the first one to the last one.
struct Usual {
    all: usize,
    copy: (usize, usize),
    switch: (usize, usize),
}

fn usual() -> Usual {
    let stage = Stage::new(&SCHOOL);
    let trial = Trial::new(&stage, vec![], 7, 0..0);
    let (program, waits) = goes_through(&trial, &stage);
    let outcome = is_as_it_should_be(&trial, &stage, &program);
    let names = trial.names.lock().unwrap();
    let first = |name: &str| names.iter().position(|one| one == name).unwrap() + 1;
    let (copy, switch) = (first("hold saves"), first("hold pages"));
    eprintln!(
        "without trouble: {outcome}. {} places, the copy from {copy}, the switch from {switch}, {waits} waits",
        names.len()
    );
    Usual {
        all: names.len(),
        copy: (copy.saturating_sub(4).max(1), copy + 40),
        switch: (switch.saturating_sub(6), (switch + 60).min(names.len())),
    }
}

fn plan(luck: &Luck, usual: &Usual) -> Vec<(usize, Trouble)> {
    let mut plan = vec![];
    let mut place = 0;
    for number in 0..=luck.below(4) {
        place = if number > 0 && luck.below(3) > 0 {
            // Soon after the last one: in the repair, or on the way back.
            place + luck.below(25)
        } else {
            let (from, to) = match luck.below(6) {
                0 => (1, usual.all),
                1 => usual.copy,
                _ => usual.switch,
            };
            from + luck.below(to - from)
        };
        plan.push((place, trouble(luck)));
    }
    plan
}

/// What such an update says that does not count.
const NOT_COUNTED: &str = "not counted: a planned failure came to the stage itself";

/// The stage looks into the ledger itself, and a failure that was planned for the program can come there.
fn hit_the_stage(why: &str) -> bool {
    let is_planned =
        why.contains("called `Result::unwrap()` on an `Err` value") && why.contains("a planned ");
    is_planned && why.contains("stage.rs:")
}

/// What came of it. `Err`: what went wrong, and the troubles.
fn plays(number: usize, usual: &Usual) -> Result<String, String> {
    let luck = Luck::new(number);
    let plan = plan(&luck, usual);
    let every = luck.one_of(&[1, 1, 2, 3, 7, 1000]);
    let stage = Stage::new(&SCHOOL);
    // The copy can be over later than usual, and the switch only begins later.
    let quiet = usual.copy.1 + 100..usual.switch.0;
    let trial = Trial::new(&stage, plan.clone(), every, quiet);
    let played = caught(|| {
        let (program, _) = goes_through(&trial, &stage);
        trial.forgets_the_rest();
        is_as_it_should_be(&trial, &stage, &program)
    });
    if let Err(why) = &played
        && hit_the_stage(why)
    {
        return Ok(NOT_COUNTED.to_owned());
    }
    played.map_err(|why| {
        let names = trial.names.lock();
        let names = names.map_or_else(|error| error.into_inner().clone(), |all| all.clone());
        let plan = plan.iter().map(|(place, what)| {
            let name = names.get(place - 1).map_or("not reached", String::as_str);
            format!("{what:?} at {place} ({name})")
        });
        let plan = plan.collect::<Vec<_>>().join(", ");
        trial.forgets_the_rest();
        let left = who_made(&stage, points_left(&stage));
        format!("{why}\nsaves at every {every}: {plan}\npoints that nobody names: {left}")
    })
}

#[test]
fn several_troubles_at_once_lose_nothing() {
    let usual = caught(usual).unwrap_or_else(|why| panic!("an update without trouble: {why}"));
    let test = "-p yours-updates --test run several_troubles";
    let all = play(USUAL, test, |number| plays(number, &usual));
    let mut outcomes = BTreeMap::<&str, usize>::new();
    for outcome in all.values() {
        *outcomes.entry(outcome).or_default() += 1;
    }
    for (outcome, times) in &outcomes {
        eprintln!("{times:5} times {outcome}");
    }
    // It was one of 959 on 26 December 2026. If it were many, green would say little.
    let not_counted = outcomes.get(NOT_COUNTED).copied().unwrap_or(0);
    assert!(
        not_counted <= 1 + all.len() / 50,
        "{not_counted} of {} are not counted",
        all.len()
    );
}
