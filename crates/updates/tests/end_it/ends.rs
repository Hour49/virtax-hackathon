//! The program `end-it`: an update that ends at any place, and what became of everybody (spec 09, "The page
//! 'End our server'"). A command goes in, JSON lines come out.

use crate::outside::until_it_ends;
use crate::stage::{BROKEN, GOOD, NEW, Program, Stage, Wish, a_wish};
use serde_json::{Value, json};
use std::num::NonZeroUsize;
use std::ops::RangeInclusive;
use std::sync::{Arc, LazyLock, Mutex};
use yours_core::machine::MachineState;
use yours_core::operation::When;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::LiveStore;
use yours_core::ports::platform::{Points, Which};
use yours_core::serves::{AppVersion, World};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::UpdateState;
use yours_testkit::build::{person, release};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{At, Place, Places};
use yours_testkit::run;

/// Everybody here has a wish, so everybody has something of their own to save.
const SCHOOL: [Wish; 3] = [
    a_wish("fits", &["pupil-3"], &[GOOD], None),
    a_wish("rebuilt", &["pupil-1"], &[BROKEN, GOOD], Some(Safe)),
    a_wish("stays", &["pupil-2"], &[BROKEN; 3], Some(Safe)),
];
/// Somebody saves at so many places before the end, and after the restart. The fake copies its whole
/// database for each save, so more would only be slow.
const NEAR: usize = 60;

/// The words are no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage;

enum Command {
    Places,
    At(usize),
    From { first: usize, step: usize },
}

/// Whether saves have to wait from before the backup until after the switch.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pause {
    On,
    Off,
}

fn parse(words: &[&str]) -> Result<(Command, Pause), Usage> {
    let (words, pause) = match words {
        [words @ .., "off"] => (words, Pause::Off),
        _ => (words, Pause::On),
    };
    let number = |word: &str| word.parse().map(NonZeroUsize::get).map_err(|_| Usage);
    let command = match words {
        ["places"] => Command::Places,
        ["at", place] => Command::At(number(place)?),
        ["from", first, step] => Command::From {
            first: number(first)?,
            step: number(step)?,
        },
        _ => return Err(Usage),
    };
    Ok((command, pause))
}

/// Looks at everything once the update has ended at this place and the repair is done. It panics if something is wrong.
pub type Look<'a> = &'a dyn Fn(usize, &Stage, &Program);

/// Carries out one command, such as `["at", "7", "off"]`, and says each line as soon as it is known. After every end
/// comes `look`, before the line for that place.
pub fn answer(words: &[&str], look: Look<'_>, say: &mut dyn FnMut(String)) -> Result<(), Usage> {
    let (command, pause) = parse(words)?;
    match command {
        Command::Places => {
            for (number, (when, what)) in (1..).zip(all_places()) {
                say(json!([number, when, what]).to_string());
            }
        }
        Command::At(place) => say(end_at(place, pause, look)
            .map_or(Value::Null, End::story)
            .to_string()),
        Command::From { first, step } => {
            let mut next = Some(first);
            while let Some(end) = next.and_then(|place| end_at(place, pause, look)) {
                say(end.short().to_string());
                next = end.place.checked_add(step);
            }
        }
    }
    Ok(())
}

/// When, and the name of the call or of the step.
type Named = (&'static str, String);

fn named(place: &Place<'_>) -> Named {
    let when = match place.at {
        At::BeforeCall => "before",
        At::AfterCall => "after",
        At::Step(When::Before) => "step-before",
        At::Step(When::Started) => "step-started",
        At::Step(When::Acted) => "step-acted",
        At::Step(When::Recorded) => "step-recorded",
        At::Step(When::BeforeUndo) => "undo-before",
        At::Step(When::UndoActed) => "undo-acted",
        At::Step(When::UndoRecorded) => "undo-recorded",
    };
    (when, place.name.to_owned())
}

fn all_places() -> Vec<Named> {
    let heard = Arc::new(Mutex::new(vec![]));
    let hears = heard.clone();
    let places = Places::default().watched(Box::new(move |place| {
        hears.lock().unwrap().push(named(place));
    }));
    begins(&Stage::new(&SCHOOL), places);
    std::mem::take(&mut *heard.lock().unwrap())
}

/// The last place where versions are tested. A save before it makes the run take a new copy (spec 05, "Whoever saves
/// during the tests"), so everything after it would come later than in `places`.
static LAST_OF_THE_TESTS: LazyLock<usize> = LazyLock::new(|| {
    let stage = Arc::new(Stage::new(&SCHOOL));
    let last = Arc::new(Mutex::new(0));
    let (looks_at, hears) = (stage.clone(), last.clone());
    let places = Places::default().watched(Box::new(move |place| {
        let all = run(Ledger::updates(&*looks_at.ledger)).unwrap();
        if all.iter().any(|one| one.state == UpdateState::Migrated) {
            *hears.lock().unwrap() = place.number;
        }
    }));
    begins(&stage, places);
    let last = *last.lock().unwrap();
    last
});

/// Where somebody saves before an end at this place.
fn near(place: usize) -> RangeInclusive<usize> {
    let first = place.saturating_sub(NEAR - 1);
    let tests = *LAST_OF_THE_TESTS;
    let first = if place > tests {
        first.max(tests + 1)
    } else {
        first
    };
    first..=place
}

/// A program that begins the update and comes as far as it can.
fn begins(stage: &Stage, places: Places) -> Program {
    let program = stage.start(places);
    until_it_ends(async {
        if program.updates.recover().await.is_ok() {
            let _ = program.updates.begin(&release(NEW)).await;
        }
    });
    program.goes_as_far_as_it_can();
    program
}

struct Save {
    /// After the restart the places count on: the first one after an end at 7 is 8.
    place: usize,
    wish: &'static Wish,
    key: String,
    is_answered: bool,
}

impl Save {
    fn person(&self) -> &'static str {
        self.wish.people[0]
    }
}

/// The people, who save one after the other, and what the program passes meanwhile.
struct Watcher {
    stage: Arc<Stage>,
    pause: Pause,
    saves: Mutex<Vec<Save>>,
}

impl Watcher {
    /// Writes down each place, and at the `near` ones somebody tries to save something. `before`: so many
    /// places were passed before this start.
    fn watches(
        self: &Arc<Self>,
        places: Places,
        near: RangeInclusive<usize>,
        before: usize,
    ) -> (Places, Arc<Mutex<Vec<Named>>>) {
        let (watcher, passed) = (self.clone(), Arc::new(Mutex::new(vec![])));
        let hears = passed.clone();
        let places = places.watched(Box::new(move |place| {
            hears.lock().unwrap().push(named(place));
            if near.contains(&place.number) {
                watcher.saves_at(before + place.number);
            }
        }));
        (places, passed)
    }

    fn saves_at(&self, place: usize) {
        let mut saves = self.saves.lock().unwrap();
        let wish = &SCHOOL[saves.len() % SCHOOL.len()];
        let key = format!("save-{}", saves.len());
        if self.pause == Pause::Off {
            let faults = &self.stage.live.faults;
            faults.next(LiveCall::Save, LiveFault::ThroughThePause);
        }
        let is_answered = self.stage.saves(wish.people[0], wish.id, &key);
        saves.push(Save {
            place,
            wish,
            key,
            is_answered,
        });
    }
}

/// What became of everybody after an end at this place.
struct End {
    place: usize,
    at: Named,
    how: &'static str,
    died: Value,
    repair: Vec<Named>,
    after: Value,
    tried: usize,
    answered: usize,
    /// Where, and who.
    lost: Vec<(usize, &'static str)>,
}

impl End {
    fn short(&self) -> Value {
        json!([self.place, self.how, self.answered, self.lost.len()])
    }

    fn story(self) -> Value {
        let (when, what) = self.at;
        json!({
            "place": self.place,
            "when": when,
            "what": what,
            "how": self.how,
            "died": self.died,
            "repair": self.repair,
            "after": self.after,
            "saves": { "tried": self.tried, "answered": self.answered, "lost": self.lost },
        })
    }
}

/// `None`: the update has no such place.
fn end_at(place: usize, pause: Pause, look: Look<'_>) -> Option<End> {
    let stage = Arc::new(Stage::new(&SCHOOL));
    let watcher = Arc::new(Watcher {
        stage: stage.clone(),
        pause,
        saves: Mutex::default(),
    });
    let (places, passed) = watcher.watches(Places::ending_at(place), near(place), 0);
    drop(begins(&stage, places));
    let at = passed.lock().unwrap().get(place - 1).cloned()?;
    let died = found(&stage);

    let (places, repair) = watcher.watches(Places::default(), 1..=NEAR, place);
    let program = stage.start(places);
    assert_eq!(run(program.updates.recover()), Ok(()));
    program.goes_on();
    let after = found(&stage);
    look(place, &stage, &program);
    assert_eq!(stage.live.faults.left(), 0, "a save that nobody tried");

    let saves = watcher.saves.lock().unwrap();
    let answered: Vec<_> = saves.iter().filter(|save| save.is_answered).collect();
    let is_lost = |save: &&&Save| !stage.has(save.person(), save.wish.id, &save.key);
    let lost = answered.iter().filter(is_lost);
    let repair = repair.lock().unwrap().clone();
    Some(End {
        place,
        at,
        how: how(&stage),
        died,
        repair,
        after,
        tried: saves.len(),
        answered: answered.len(),
        lost: lost.map(|save| (save.place, save.person())).collect(),
    })
}

fn has_an_update(stage: &Stage) -> bool {
    !run(Ledger::updates(&*stage.ledger)).unwrap().is_empty()
}

fn how(stage: &Stage) -> &'static str {
    if !has_an_update(stage) {
        "none"
    } else if stage.live_release() == release(NEW) {
        "new"
    } else {
        "old"
    }
}

/// What somebody finds who looks from outside.
fn found(stage: &Stage) -> Value {
    let machines = run(stage.ledger.machines()).unwrap();
    let is_there = |state: &MachineState| *state != MachineState::Gone;
    let snapshots = run(Points::list(&*stage.platform, &Which::AllOurs)).unwrap();
    let open = run(stage.ledger.open_operations()).unwrap();
    let half_done: Vec<_> = open.into_iter().map(|one| one.kind).collect();
    json!({
        "release": stage.live_release(),
        "machines": machines.iter().filter(|row| is_there(&row.state)).count(),
        "test_worlds": stage.worlds(),
        "snapshots": snapshots.len(),
        "half_done": half_done,
        "people": SCHOOL.map(|wish| has_now(stage, wish.people[0])),
    })
}

/// The person, their version and its release.
fn has_now(stage: &Stage, name: &str) -> Value {
    let access = run(stage.live.access(&World::Live, &person(name)));
    match access.unwrap().unwrap().version() {
        AppVersion::Main => json!([name, "main", stage.live_release()]),
        AppVersion::Wish(id) => {
            let record = stage.version(id.as_str());
            json!([name, record.family, record.build.unwrap().release])
        }
    }
}

/// The checks of the crash tests, after the repair. It panics if one of them fails.
pub fn check(stage: &Stage, program: &Program) {
    if has_an_update(stage) {
        stage.check(program);
    } else {
        stage.nothing_is_left();
    }
}
