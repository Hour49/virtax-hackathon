//! The recorder: plays the same journeys in five worlds, and gives what it saw to the comparison (spec 05,
//! "Who makes the recordings"). It decides nothing about a page itself.

mod counts;
mod facts;
mod kept;
mod said;
mod styles;
mod world;

pub use facts::BadFacts;
pub use said::{compared, itself};

use crate::compare::{CompareInput, Comparison, LockedCheck, StepKey};
use std::collections::{BTreeMap, BTreeSet};
use std::future::poll_fn;
use std::iter::zip;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;
use world::{Request, Side, World};
use yours_core::Answer;
use yours_core::formats::Route;
use yours_core::formats::check::{Action, Check, Scene, Step, Submit};
use yours_core::formats::journey::{Journey, JourneyId, Source};
use yours_core::ids::PersonId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::live::{Names, StoreError};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{Compared, FourWay, Itself, NewRelease, Twice, Worlds};
use yours_core::ports::versions::{CheckError, Observations, VisitError};
use yours_core::serves;
use yours_core::version::Verdict as Said;

/// The places in the list of worlds whose address, or page, counts first: A+, A, A2, B, B+. What the tested
/// version says comes last. Of two worlds, the first one counts first.
const FIRST: [usize; 5] = [2, 0, 1, 3, 4];

/// The owner looks at no more pairs of pages than this for one version. (guess)
pub const MOST_KEPT_PAIRS: usize = 4;
/// Nor at more bytes, all pairs of a version together, old and new, with their style files. (guess)
pub const MOST_KEPT_BYTES: usize = 2 * 1024 * 1024;

/// The journey that is made from the check of the wish. No other one may have this ID.
pub const FROM_THE_CHECK: &str = "check";

/// Whoever uses the version and isn't in the check opens the pages where its steps ended. No other journey may
/// have this ID.
pub const PAGES_OF_THE_CHECK: &str = "check-pages";

/// How the IDs of the journeys begin that are made from the owner's checks: the first one is `owner-check-1`.
/// No journey of the owner may have one that begins like this.
pub const FROM_THE_OWNERS_CHECKS: &str = "owner-check-";

/// It stands in a recorded page wherever the app wrote the form ID that it was given for this page. So two
/// pages that differ only there are the same, and any other ID is a difference: the router would not take it.
pub const FORM_ID: &str = "the-form-id-of-this-page";

pub struct Outside {
    pub observations: Arc<dyn Observations>,
    /// Whose name is whose in the school that the test worlds are copies of.
    pub names: Arc<dyn Names>,
    pub clock: Arc<dyn Clock>,
    /// `compare::compare`. It has no input or output, so it is no port.
    pub compare: fn(&CompareInput) -> Comparison,
}

/// What the owner wrote down about the app. None of it comes from a version.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppFacts {
    /// Played after the one from the check, in this order.
    pub journeys: Vec<Journey>,
    /// As in `CompareInput`.
    pub shared_parts: Vec<String>,
    /// As in `CompareInput`.
    pub known_pages: BTreeSet<String>,
    /// As in `NewRelease`. Some of the known pages.
    pub endless_pages: BTreeSet<String>,
}

/// So that a hostile version can't keep an update busy. Only the two `of_the_owner` are about no version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// In all journeys together, for the comparison of one version.
    pub steps: usize,
    /// The same for the plain new app next to itself. There the checks of the owner and the journeys of everybody are
    /// played, once for each update, and no version has a say in it.
    pub steps_of_the_owner: usize,
    /// No request begins after it.
    pub time: Duration,
    /// Pages and style files, for each world.
    pub bytes: usize,
    /// The same for the plain new app next to itself. Pages grow with what people save, and an app that is over it can't
    /// be updated any more.
    pub bytes_of_the_owner: usize,
    /// Style files of one page, with the imported ones.
    pub styles: usize,
}

impl Default for Limits {
    /// Starting values.
    fn default() -> Self {
        Self {
            steps: 400,
            steps_of_the_owner: 2_000,
            time: Duration::from_mins(10),
            bytes: 32 * 1024 * 1024,
            bytes_of_the_owner: 64 * 1024 * 1024,
            styles: 20,
        }
    }
}

/// A journey of the owner can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BadJourney {
    /// Otherwise one step would hide another. Also an ID that we give to a check.
    #[error("two journeys have the ID {0}")]
    IdTwice(JourneyId),
    #[error("a scene of the journey {0} does not start with `open`")]
    NotOpened(JourneyId),
    /// It belongs into a copy of their own.
    #[error("the journey {0} is one of a real person")]
    OfAPerson(JourneyId),
}

pub struct Recorder {
    outside: Outside,
    app: AppFacts,
    limits: Limits,
}

impl AppFacts {
    /// Could the plain new app be played next to itself, with these checks of its release? If not, no update can go to
    /// it, and that is known before the update begins.
    pub fn can_be_played(&self, checks: &[Check], limits: &Limits) -> Result<(), CheckError> {
        self.steps_of_the_owner(checks, limits).map(|_| ())
    }

    /// The owner's checks and then all journeys: everybody uses the plain new app.
    fn steps_of_the_owner<'a>(
        &'a self,
        checks: &'a [Check],
        limits: &Limits,
    ) -> Result<Vec<Planned<'a>>, CheckError> {
        let mut steps = Vec::new();
        for (number, check) in (1..).zip(checks) {
            plan_check(
                &format!("{FROM_THE_OWNERS_CHECKS}{number}"),
                check,
                &mut steps,
            )?;
        }
        for journey in &self.journeys {
            plan_journey(journey, &mut steps);
        }
        let (count, most) = (steps.len(), limits.steps_of_the_owner);
        if count > most {
            return Err(bad(&format!(
                "the owner's checks and journeys have {count} steps together, and an update plays at most {most}"
            )));
        }
        Ok(steps)
    }
}

fn check_journeys(journeys: &[Journey]) -> Result<(), BadJourney> {
    let mut ids = BTreeSet::from([FROM_THE_CHECK, PAGES_OF_THE_CHECK]);
    for journey in journeys {
        let id = &journey.id;
        if id.as_str().starts_with(FROM_THE_OWNERS_CHECKS) || !ids.insert(id.as_str()) {
            return Err(BadJourney::IdTwice(id.clone()));
        }
        if matches!(journey.source, Source::Person { .. }) {
            return Err(BadJourney::OfAPerson(id.clone()));
        }
        let is_opened =
            |scene: &Scene<Action>| matches!(scene.steps.as_slice().first(), Some(Action::Open(_)));
        if !journey.scenes.as_slice().iter().all(is_opened) {
            return Err(BadJourney::NotOpened(id.clone()));
        }
    }
    Ok(())
}

impl Recorder {
    pub fn new(outside: Outside, app: AppFacts, limits: Limits) -> Result<Self, BadJourney> {
        check_journeys(&app.journeys)?;
        Ok(Self {
            outside,
            app,
            limits,
        })
    }

    /// What the comparison gets. After an `Err` nobody knows anything about the version, and it is not its
    /// fault.
    pub async fn record(&self, worlds: &Worlds<'_>) -> Result<CompareInput, CheckError> {
        let five = [
            (worlds.old, Side::Old),
            (worlds.old_again, Side::Old),
            (worlds.old_with_wish, Side::Old),
            (worlds.new, Side::New),
            (worlds.new_with_wish, Side::New),
        ];
        if share_a_machine(&five.map(|(world, _)| world)) {
            return Err(VisitError::NotATest.into());
        }
        let mut steps = plan_both(worlds)?;
        let scenes = worlds.old_check.scenes.as_slice();
        let not_in_it = |person: &&PersonId| scenes.iter().all(|scene| scene.person != **person);
        let others: Vec<_> = worlds.people.iter().filter(not_in_it).collect();
        let journeys = self.journeys_of(worlds.people);
        // Every step of the check can end at another page.
        self.if_not_too_many(steps.len() * (1 + others.len()) + journeys.len())?;
        let people = self.people_of(worlds.old).await?;

        let begin = self.outside.clock.now();
        let mut five = five.map(|(world, side)| {
            World::new(&self.outside, &self.limits, begin, (&world.app, side))
        });
        let mut pages = Vec::new();
        for step in &steps {
            if let Some(page) = play(&mut five, step).await?.map(Action::Open)
                && !pages.contains(&page)
            {
                pages.push(page);
            }
        }
        let id = JourneyId::new(PAGES_OF_THE_CHECK).map_err(|error| bad(&error.to_string()))?;
        let opens = others
            .iter()
            .map(|person| (*person, pages.iter().collect()));
        let mut after = Vec::new();
        plan(&id, opens, &mut after);
        after.extend(journeys);
        for step in &after {
            play(&mut five, step).await?;
        }
        let by_the_check = typed(&steps).into_values().flatten().collect();
        steps.extend(after);
        let mut typed = typed(&steps);
        typed.insert(id, by_the_check);
        let [a, a2, a_plus, b, b_plus] = five.map(|world| world.into_run(steps.len()));
        Ok(CompareInput {
            a,
            a2,
            a_plus,
            b,
            b_plus,
            steps: steps.into_iter().map(|step| step.key).collect(),
            shared_parts: self.app.shared_parts.clone(),
            renames: worlds.release.renames.clone(),
            // It ran before, in a world of its own, and nobody moves to a version that did not pass it.
            locked_check: LockedCheck::Passed,
            known_pages: self.app.known_pages.clone(),
            people,
            typed,
        })
    }

    /// The same for the plain new app next to itself. Everything but `a2` is its first recording, so whatever
    /// the comparison finds is a difference between the two.
    pub async fn record_twice(&self, twice: &Twice<'_>) -> Result<CompareInput, CheckError> {
        let two = [twice.one, twice.other];
        if share_a_machine(&two) {
            return Err(VisitError::NotATest.into());
        }
        let checks = &twice.release.owner_checks;
        let steps = self.app.steps_of_the_owner(checks, &self.limits)?;
        let begin = self.outside.clock.now();
        let limits = Limits {
            bytes: self.limits.bytes_of_the_owner,
            ..self.limits.clone()
        };
        let mut two =
            two.map(|world| World::new(&self.outside, &limits, begin, (&world.app, Side::New)));
        for step in &steps {
            play(&mut two, step).await?;
        }
        // How near it came to its limits. The pages are the owner's own app on a copy, and only their size is said.
        let seconds = self.outside.clock.now().since(begin);
        tracing::info!(
            steps = steps.len(),
            seconds,
            bytes = ?two.each_ref().map(World::bytes),
            "the plain new app was recorded twice"
        );
        // A second time would take as long again, for ever, and nobody has lost anything by a stop here.
        let done = two.iter().map(World::done).min().unwrap_or_default();
        if done < steps.len() && seconds > limits.time.as_secs() {
            return Err(bad(&format!(
                "after {} minutes, only {done} of {} steps were done, and there is no more time",
                limits.time.as_secs() / 60,
                steps.len()
            )));
        }
        let [first, second] = two.map(|world| world.into_run(steps.len()));
        Ok(CompareInput {
            a: first.clone(),
            a2: second,
            a_plus: first.clone(),
            b: first.clone(),
            b_plus: first,
            steps: steps.into_iter().map(|step| step.key).collect(),
            shared_parts: self.app.shared_parts.clone(),
            renames: vec![],
            // The new app has passed all of them, or nobody would look at it here.
            locked_check: LockedCheck::Passed,
            known_pages: self.app.known_pages.clone(),
            people: BTreeMap::new(),
            typed: BTreeMap::new(),
        })
    }

    /// All that is left to do with what `record` gives: the comparison, and the pages that the owner will see. It asks
    /// nobody and stores nothing, and with large pages it takes a while. So call it where that blocks nobody.
    pub fn judges(
        &self,
        input: &CompareInput,
        people: &[PersonId],
    ) -> Result<Compared, CheckError> {
        let comparison = (self.outside.compare)(input);
        counts::logs_a_failure(input, &comparison);
        let mut compared = compared(input, &comparison)?;
        if matches!(compared.verdict, Said::Passed | Said::LooksDifferent) {
            let journeys = self.app.journeys.iter();
            let left = journeys.filter(|journey| !is_played(journey, people));
            compared.not_seen.journeys = left.map(|journey| journey.id.clone()).collect();
        }
        Ok(compared)
    }

    /// The same for what `record_twice` gives.
    pub fn judges_itself(&self, input: &CompareInput) -> Result<Itself, CheckError> {
        itself(input, &(self.outside.compare)(input))
    }

    /// Everybody in the school that this world is a copy of. Without them the comparison would find no name that
    /// is too much, and nobody would hear of it.
    async fn people_of(&self, world: &TestWorld) -> Result<BTreeMap<PersonId, String>, CheckError> {
        let world = serves::World::Test(world.id.clone());
        let people = self.outside.names.names(&world).await;
        let people = people.map_err(CheckError::NotBegun)?;
        if people.is_empty() {
            let why = "there is nobody in the school".to_owned();
            return Err(CheckError::NotBegun(StoreError::Damaged { why }));
        }
        Ok(people)
    }

    /// Every step of the owner's journeys that these people can play alone, in order. Each scene begins with
    /// `open`, so nobody goes on from a page of the scene before.
    fn journeys_of(&self, people: &[PersonId]) -> Vec<Planned<'_>> {
        let mut steps = Vec::new();
        for journey in &self.app.journeys {
            if is_played(journey, people) {
                plan_journey(journey, &mut steps);
            }
        }
        steps
    }

    fn if_not_too_many(&self, count: usize) -> Result<(), CheckError> {
        let most = self.limits.steps;
        if count > most {
            return Err(bad(&format!(
                "the check of the wish and the journeys have {count} steps together, and at most {most} are played for a \
                 version"
            )));
        }
        Ok(())
    }
}

impl FourWay for Recorder {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            let input = self.record(worlds).await?;
            self.judges(&input, worlds.people)
        })
    }

    /// The recorder has the facts of one release, and whoever made it chose them.
    fn people<'a>(&'a self, _: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError> {
        let journeys = self.app.journeys.iter();
        let scenes = journeys.flat_map(|journey| journey.scenes.as_slice());
        let people = scenes.map(|scene| scene.person.clone()).collect();
        Box::pin(async move { Ok(people) })
    }

    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async move {
            let input = self.record_twice(twice).await?;
            self.judges_itself(&input)
        })
    }
}

/// Only they use the version in its worlds, so nobody else can play there.
fn is_played(journey: &Journey, people: &[PersonId]) -> bool {
    let mut scenes = journey.scenes.as_slice().iter();
    scenes.all(|scene| people.contains(&scene.person))
}

/// The saves of one would show in the other.
fn share_a_machine(worlds: &[&TestWorld]) -> bool {
    let mut machines = BTreeSet::new();
    let all = worlds
        .iter()
        .flat_map(|world| [&world.app, &world.database]);
    !all.into_iter().all(|machine| machines.insert(machine))
}

/// It is one step, also if the two releases call a label by two names. All else in it is the same.
struct Planned<'a> {
    key: StepKey,
    old: &'a Action,
    new: &'a Action,
}

impl Planned<'_> {
    fn action(&self, side: Side) -> &Action {
        match side {
            Side::Old => self.old,
            Side::New => self.new,
        }
    }
}

fn values(submit: &Submit) -> impl Iterator<Item = &String> {
    submit.fields.as_slice().iter().map(|field| &field.value)
}

/// What we planned, and never what a version saved: it could save all names and then show them.
fn typed(steps: &[Planned]) -> BTreeMap<JourneyId, Vec<String>> {
    let mut typed = BTreeMap::<_, Vec<_>>::new();
    for step in steps {
        // Both releases get the same.
        if let Action::Submit(submit) = step.new {
            let words = typed.entry(step.key.journey.clone()).or_default();
            words.extend(values(submit).cloned());
        }
    }
    typed
}

fn bad(why: &str) -> CheckError {
    let why = why.to_owned();
    CheckError::BadCheck { why }
}

/// The check of the wish, as the old build has it and as the new one has it.
fn plan_both<'a>(worlds: &Worlds<'a>) -> Result<Vec<Planned<'a>>, CheckError> {
    let (mut steps, mut in_new) = (Vec::new(), Vec::new());
    plan_check(FROM_THE_CHECK, worlds.old_check, &mut steps)?;
    plan_check(FROM_THE_CHECK, worlds.new_check, &mut in_new)?;
    // Otherwise one key would stand for two steps, and nobody could compare what they did.
    if steps.len() != in_new.len() || !zip(&steps, &in_new).all(|(old, new)| is_one_step(old, new))
    {
        return Err(bad(
            "the old build and the new one have checks with different steps",
        ));
    }
    for (step, Planned { new, .. }) in zip(&mut steps, in_new) {
        step.new = new;
    }
    Ok(steps)
}

fn is_one_step(old: &Planned, new: &Planned) -> bool {
    let does_the_same = match (old.old, new.new) {
        (Action::Submit(old), Action::Submit(new)) => values(old).eq(values(new)),
        (old, new) => old == new,
    };
    old.key == new.key && does_the_same
}

/// What a check does. What it expects was looked at before, in a world of its own.
fn plan_check<'a>(
    id: &str,
    check: &'a Check,
    steps: &mut Vec<Planned<'a>>,
) -> Result<(), CheckError> {
    let id = JourneyId::new(id).map_err(|error| bad(&error.to_string()))?;
    let scenes = check.scenes.as_slice();
    let is_opened = |scene: &Scene<Step>| {
        let first = scene.steps.as_slice().first();
        matches!(first, Some(Step::Do(Action::Open(_))))
    };
    if !scenes.iter().all(is_opened) {
        return Err(bad("a scene does not start with `open`"));
    }
    let scenes = scenes.iter().map(|scene| {
        let actions = scene.steps.as_slice().iter().filter_map(|step| match step {
            Step::Do(action) => Some(action),
            Step::Expect(_) => None,
        });
        (&scene.person, actions.collect())
    });
    plan(&id, scenes, steps);
    Ok(())
}

fn plan_journey<'a>(journey: &'a Journey, steps: &mut Vec<Planned<'a>>) {
    let scenes = journey.scenes.as_slice().iter();
    let scenes = scenes.map(|scene| (&scene.person, scene.steps.as_slice().iter().collect()));
    plan(&journey.id, scenes, steps);
}

/// Steps are counted through all scenes of a journey.
fn plan<'a>(
    journey: &JourneyId,
    scenes: impl Iterator<Item = (&'a PersonId, Vec<&'a Action>)>,
    steps: &mut Vec<Planned<'a>>,
) {
    let mut numbers = 1..;
    for (person, actions) in scenes {
        for (action, step) in actions.into_iter().zip(&mut numbers) {
            let key = StepKey {
                journey: journey.clone(),
                step,
                person: person.clone(),
            };
            steps.push(Planned {
                key,
                old: action,
                new: action,
            });
        }
    }
}

/// One step in all worlds: first in those that can do it, and then the others open the address where it
/// ended. `None`: it ended nowhere.
async fn play(worlds: &mut [World<'_>], step: &Planned<'_>) -> Result<Option<Route>, CheckError> {
    let (mut can, mut cannot) = (Vec::new(), Vec::new());
    for (number, world) in worlds.iter_mut().enumerate() {
        if world.is_over() {
            continue;
        }
        // Before anything is sent: a check that can't be used is no step in any world.
        match world.request(step)? {
            Some(request) => can.push((number, world, request)),
            None => cannot.push(world),
        }
    }
    let done = can.into_iter().map(|(number, world, request)| {
        let work = async move {
            let address = world.go(&step.key, request, true).await?;
            Ok((number, address))
        };
        Box::pin(work) as Answer<'_, (usize, Option<Route>), StoreError>
    });
    let mut ends = BTreeMap::new();
    for end in side_by_side(done).await {
        let (number, address) = end.map_err(VisitError::from)?;
        ends.extend(address.map(|address| (number, address)));
    }
    let Some(address) = FIRST.iter().find_map(|number| ends.get(number)) else {
        for world in cannot {
            world.stay(&step.key);
        }
        return Ok(None);
    };
    let done = cannot.into_iter().map(|world| {
        let request = Request::get(address.clone());
        Box::pin(world.go(&step.key, request, false)) as Answer<'_, Option<Route>, StoreError>
    });
    let address = address.clone();
    for end in side_by_side(done).await {
        end.map_err(VisitError::from)?;
    }
    Ok(Some(address))
}

/// Waits for all of them, and gives the answers in the same order.
async fn side_by_side<T, E>(work: impl Iterator<Item = Answer<'_, T, E>>) -> Vec<Result<T, E>> {
    let mut work: Vec<_> = work.map(|one| (one, None)).collect();
    poll_fn(|context| {
        for (one, answer) in &mut work {
            if answer.is_none()
                && let Poll::Ready(done) = one.as_mut().poll(context)
            {
                *answer = Some(done);
            }
        }
        if work.iter().all(|(_, answer)| answer.is_some()) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    work.into_iter().filter_map(|(_, answer)| answer).collect()
}
