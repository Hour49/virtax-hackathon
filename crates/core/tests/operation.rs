//! Crash tests for the operation runner: stop at every moment, start again, and look at what is
//! left. No clock and no runtime: every future here is ready at once.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::json;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::Answer;
use yours_core::ids::OperationId;
use yours_core::operation::{
    Found, Go, Hook, Made, Moment, NewOperation, NoHook, Operation, OperationState, Outcome,
    Resume, RunError, Runner, SoFar, Step, StepError, StepState, When,
};
use yours_core::ports::ledger::{LedgerError, OperationLog};

fn ready<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("nothing here waits"),
    }
}

fn id() -> OperationId {
    OperationId::new("op-1").unwrap()
}

/// Keeps operations in memory. It survives a "crash", as the ledger does.
#[derive(Default)]
struct Log(Mutex<BTreeMap<OperationId, Operation>>);

impl Log {
    fn change(
        &self,
        id: &OperationId,
        change: impl FnOnce(&mut Operation),
    ) -> Result<(), LedgerError> {
        let mut all = self.0.lock().unwrap();
        change(all.get_mut(id).ok_or(LedgerError::Missing)?);
        Ok(())
    }

    fn state(&self) -> OperationState {
        self.0.lock().unwrap()[&id()].state
    }
}

impl OperationLog for Log {
    fn add_operation<'a>(&'a self, new: &'a Operation) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            let mut all = self.0.lock().unwrap();
            if all.contains_key(&new.id) {
                return Err(LedgerError::AlreadyThere);
            }
            all.insert(new.id.clone(), new.clone());
            Ok(())
        })
    }

    fn set_step<'a>(
        &'a self,
        id: &'a OperationId,
        step: usize,
        state: &'a StepState,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move { self.change(id, |all| all.steps[step].state = state.clone()) })
    }

    fn set_state<'a>(
        &'a self,
        id: &'a OperationId,
        state: OperationState,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move { self.change(id, |all| all.state = state) })
    }

    fn operation<'a>(&'a self, id: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError> {
        Box::pin(async move { Ok(self.0.lock().unwrap().get(id).cloned()) })
    }

    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        Box::pin(async move {
            let all = self.0.lock().unwrap();
            let open = |state| matches!(state, OperationState::Open | OperationState::Undoing);
            Ok(all
                .values()
                .filter(|one| open(one.state))
                .cloned()
                .collect())
        })
    }
}

/// What a step does when it runs.
#[derive(Clone, Copy, PartialEq)]
enum Run {
    Works,
    Fails,
    /// It creates the thing, and the answer is lost.
    AnswerLost,
    /// The answer is lost, and the thing appears only later.
    Late,
}

/// What a step says when it is asked whether it happened.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// If it is not there, it never will be.
    Truth,
    /// If it is not there, it says that running again does no harm. It may still be on its way.
    TooEarly,
    Unsure,
}

/// The outside world: one entry for every thing that exists. Making one twice gives two entries.
type Things = Arc<Mutex<Vec<String>>>;

struct Make {
    name: &'static str,
    things: Things,
    run: Run,
    look: Look,
    no_return: bool,
}

impl Make {
    fn exists(&self) -> bool {
        self.things
            .lock()
            .unwrap()
            .iter()
            .any(|thing| thing == self.name)
    }
}

impl Step for Make {
    fn name(&self) -> &str {
        self.name
    }

    fn run<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            if self.run == Run::Fails {
                return Err(StepError::Failed { why: "no".into() });
            }
            if self.run != Run::Late {
                self.things.lock().unwrap().push(self.name.to_owned());
            }
            if self.run != Run::Works {
                return Err(StepError::Unknown { why: "lost".into() });
            }
            Ok(json!(self.name))
        })
    }

    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async move {
            Ok(match (self.look, self.exists()) {
                (Look::Unsure, _) => Found::Unsure,
                (_, true) => Found::Done(json!(self.name)),
                (Look::Truth, false) => Found::Never,
                (Look::TooEarly, false) => Found::RunAgain,
            })
        })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            self.things
                .lock()
                .unwrap()
                .retain(|thing| thing != self.name);
            Ok(())
        })
    }

    fn is_point_of_no_return(&self) -> bool {
        self.no_return
    }
}

fn make(name: &'static str, things: &Things) -> Make {
    Make {
        name,
        things: Arc::clone(things),
        run: Run::Works,
        look: Look::Truth,
        no_return: false,
    }
}

const NAMES: [&str; 3] = ["disk", "machine", "route"];

/// Three steps. `change` can alter each of them.
fn plan(things: &Things, change: impl Fn(&mut Make)) -> Vec<Box<dyn Step>> {
    NAMES
        .into_iter()
        .map(|name| {
            let mut step = make(name, things);
            change(&mut step);
            Box::new(step) as Box<dyn Step>
        })
        .collect()
}

/// Lets `left` moments pass and stops at the next. Remembers all it saw.
struct StopAfter {
    left: Mutex<usize>,
    seen: Mutex<Vec<(String, When)>>,
}

impl StopAfter {
    fn new(moments: usize) -> Arc<Self> {
        Arc::new(Self {
            left: Mutex::new(moments),
            seen: Mutex::default(),
        })
    }
}

impl Hook for StopAfter {
    fn at(&self, moment: &Moment<'_>) -> Go {
        self.seen
            .lock()
            .unwrap()
            .push((moment.step.to_owned(), moment.when));
        let mut left = self.left.lock().unwrap();
        if *left == 0 {
            return Go::Stop;
        }
        *left -= 1;
        Go::On
    }
}

fn start(
    log: &Arc<Log>,
    hook: Arc<dyn Hook>,
    steps: &[Box<dyn Step>],
) -> Result<Outcome, RunError> {
    let new = NewOperation {
        id: id(),
        kind: "test".into(),
        input: json!(null),
    };
    ready(Runner::new(log.clone(), hook).start(new, steps))
}

/// A new runner each time, as after a restart.
fn resume(
    log: &Arc<Log>,
    hook: Arc<dyn Hook>,
    steps: &[Box<dyn Step>],
    how: Resume,
) -> Result<Outcome, RunError> {
    ready(Runner::new(log.clone(), hook).resume(&id(), steps, how))
}

fn left(things: &Things) -> Vec<String> {
    things.lock().unwrap().clone()
}

fn is_past_no_return(steps: &[Box<dyn Step>], things: &Things) -> bool {
    let things = left(things);
    steps
        .iter()
        .any(|step| step.is_point_of_no_return() && things.iter().any(|one| one == step.name()))
}

/// Stops at every moment of the first run and at every moment of the repair, then lets a second
/// repair finish. Returns how many pairs of crashes it tried.
fn crash_everywhere(how: Resume, change: impl Fn(&mut Make) + Copy) -> usize {
    let mut tried = 0;
    for first in 0.. {
        for second in 0.. {
            let (log, things) = (Arc::new(Log::default()), Things::default());
            let steps = plan(&things, change);
            let crashed = start(&log, StopAfter::new(first), &steps) == Err(RunError::Stopped);
            if !crashed {
                assert!(first > 0);
                return tried;
            }
            let mut no_way_back = is_past_no_return(&steps, &things);
            let again = resume(&log, StopAfter::new(second), &steps, how);
            no_way_back |= is_past_no_return(&steps, &things);
            let end = resume(&log, Arc::new(NoHook), &steps, how).unwrap();
            tried += 1;

            let context = format!("crashes at {first} and {second}, {how:?}");
            match end {
                Outcome::Done(_) => {
                    assert_eq!(left(&things), NAMES, "{context}");
                    assert_eq!(log.state(), OperationState::Done, "{context}");
                }
                Outcome::Undone { .. } => {
                    assert!(
                        !no_way_back,
                        "undone after the point of no return: {context}"
                    );
                    assert_eq!(left(&things), [""; 0], "{context}");
                    assert_eq!(log.state(), OperationState::Undone, "{context}");
                }
                Outcome::StillOpen { .. } => panic!("still open: {context}"),
            }
            assert_eq!(ready(log.open_operations()).unwrap(), []);
            if again != Err(RunError::Stopped) {
                break;
            }
        }
    }
    unreachable!()
}

#[test]
fn a_crash_at_any_moment_is_finished_or_undone() {
    assert!(crash_everywhere(Resume::Finish, |_| {}) > 12);
    assert!(crash_everywhere(Resume::Undo, |_| {}) > 12);
}

#[test]
fn a_crash_while_undoing_a_failure_leaves_nothing() {
    let last_fails = |step: &mut Make| {
        if step.name == "route" {
            step.run = Run::Fails;
        }
    };
    assert!(crash_everywhere(Resume::Finish, last_fails) > 12);
}

#[test]
fn a_crash_around_the_point_of_no_return_ends_on_one_side() {
    let middle = |step: &mut Make| step.no_return = step.name == "machine";
    assert!(crash_everywhere(Resume::Finish, middle) > 12);
    assert!(crash_everywhere(Resume::Undo, middle) > 12);
}

#[test]
fn every_step_has_a_hook_before_and_after() {
    use When::{Acted, Before, BeforeUndo, Recorded, Started, UndoActed, UndoRecorded};
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let hook = StopAfter::new(usize::MAX);
    let steps = plan(&things, |step| {
        if step.name == "route" {
            step.run = Run::Fails;
        }
    });
    start(&log, hook.clone(), &steps).unwrap();

    let mut expected = Vec::new();
    let mut add = |name: &str, moments: &[When]| {
        expected.extend(moments.iter().map(|when| (name.to_owned(), *when)));
    };
    add("disk", &[Before, Started, Acted, Recorded]);
    add("machine", &[Before, Started, Acted, Recorded]);
    add("route", &[Before, Started]);
    for name in ["route", "machine", "disk"] {
        add(name, &[BeforeUndo, UndoActed, UndoRecorded]);
    }
    assert_eq!(*hook.seen.lock().unwrap(), expected);
}

#[test]
fn a_failure_gives_the_reason_and_takes_everything_back() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = plan(&things, |step| {
        if step.name == "route" {
            step.run = Run::Fails;
        }
    });
    let why = Some(StepError::Failed { why: "no".into() });
    assert_eq!(
        start(&log, Arc::new(NoHook), &steps),
        Ok(Outcome::Undone { why })
    );
    assert_eq!(left(&things), [""; 0]);
}

/// The step would work the second time. Half of the operation may be gone by then.
#[test]
fn an_operation_that_is_being_undone_never_goes_forward_again() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = |last: Run| {
        plan(&things, |step| {
            if step.name == "route" {
                step.run = last;
            }
        })
    };
    // Four moments for each of the first two steps, two for the one that fails.
    let crashed = start(&log, StopAfter::new(10), &steps(Run::Fails));
    assert_eq!(crashed, Err(RunError::Stopped));
    let end = resume(&log, Arc::new(NoHook), &steps(Run::Works), Resume::Finish);
    assert_eq!(end, Ok(Outcome::Undone { why: None }));
    assert_eq!(left(&things), [""; 0]);
}

#[test]
fn a_lost_answer_is_looked_up_and_not_repeated() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = plan(&things, |step| step.run = Run::AnswerLost);
    let end = start(&log, Arc::new(NoHook), &steps).unwrap();
    assert!(matches!(end, Outcome::Done(made) if made.len() == 3));
    assert_eq!(left(&things), NAMES);
}

#[test]
fn without_any_answer_it_stays_open_then_is_taken_back() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = plan(&things, |step| {
        if step.name == "machine" {
            (step.run, step.look) = (Run::AnswerLost, Look::Unsure);
        }
    });
    let end = start(&log, Arc::new(NoHook), &steps).unwrap();
    assert!(matches!(end, Outcome::StillOpen { step, .. } if step == "machine"));
    assert_eq!(left(&things), ["disk", "machine"]);

    let end = resume(&log, Arc::new(NoHook), &steps, Resume::Finish);
    assert_eq!(end, Ok(Outcome::Undone { why: None }));
    assert_eq!(left(&things), [""; 0]);
}

#[test]
fn an_unclear_point_of_no_return_stays_open_in_both_directions() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = plan(&things, |step| {
        if step.name == "machine" {
            (step.run, step.look, step.no_return) = (Run::AnswerLost, Look::Unsure, true);
        }
    });
    start(&log, Arc::new(NoHook), &steps).unwrap();
    for how in [Resume::Finish, Resume::Undo] {
        let end = resume(&log, Arc::new(NoHook), &steps, how).unwrap();
        assert!(matches!(end, Outcome::StillOpen { .. }), "{how:?}");
        assert_eq!(left(&things), ["disk", "machine"], "{how:?}");
    }
}

/// The commit of a switch is still on its way when we look, and lands later. Going back in between
/// would lose what people saved after it.
#[test]
fn a_point_of_no_return_that_happens_late_is_never_undone() {
    for how in [Resume::Finish, Resume::Undo] {
        // What a second run would do: work, or fail because the first one did its job.
        for second in [Run::Works, Run::Fails] {
            let (log, things) = (Arc::new(Log::default()), Things::default());
            let steps = |run: Run| {
                plan(&things, |step| {
                    if step.name == "machine" {
                        (step.run, step.look, step.no_return) = (run, Look::TooEarly, true);
                    }
                })
            };
            let first = start(&log, Arc::new(NoHook), &steps(Run::Late)).unwrap();
            assert!(matches!(first, Outcome::StillOpen { .. }));

            let early = resume(&log, Arc::new(NoHook), &steps(second), how).unwrap();
            assert!(matches!(early, Outcome::StillOpen { .. }), "{how:?}");
            assert_eq!(left(&things), ["disk"], "nothing undone, nothing run twice");

            things.lock().unwrap().push("machine".to_owned());
            let end = resume(&log, Arc::new(NoHook), &steps(second), how).unwrap();
            assert!(matches!(end, Outcome::Done(_)), "{how:?}");
            assert_eq!(left(&things), NAMES, "{how:?}");
        }
    }
}

/// Any other step may simply run again.
#[test]
fn a_harmless_step_is_run_again_after_a_crash() {
    let too_early = |step: &mut Make| step.look = Look::TooEarly;
    assert!(crash_everywhere(Resume::Finish, too_early) > 12);
}

#[test]
fn after_the_point_of_no_return_a_failure_is_never_undone() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps = |last: Run| {
        plan(&things, |step| match step.name {
            "machine" => step.no_return = true,
            "route" => step.run = last,
            _ => {}
        })
    };
    let end = start(&log, Arc::new(NoHook), &steps(Run::Fails)).unwrap();
    assert!(matches!(end, Outcome::StillOpen { step, .. } if step == "route"));
    assert_eq!(left(&things), ["disk", "machine"]);

    let end = resume(&log, Arc::new(NoHook), &steps(Run::Works), Resume::Undo).unwrap();
    assert!(matches!(end, Outcome::Done(_)));
    assert_eq!(left(&things), NAMES);
}

#[test]
fn a_later_step_sees_what_an_earlier_one_made_after_a_restart() {
    struct Reads;
    impl Step for Reads {
        fn name(&self) -> &str {
            "reads"
        }
        fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
            Box::pin(async move { Ok(json!([so_far.made("disk"), so_far.tag.step])) })
        }
        fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
            Box::pin(async { Ok(Found::RunAgain) })
        }
        fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
            Box::pin(async { Ok(()) })
        }
    }
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let steps: [Box<dyn Step>; 2] = [Box::new(make("disk", &things)), Box::new(Reads)];
    // Four moments belong to the first step.
    assert_eq!(
        start(&log, StopAfter::new(4), &steps),
        Err(RunError::Stopped)
    );
    let Ok(Outcome::Done(made)) = resume(&log, Arc::new(NoHook), &steps, Resume::Finish) else {
        panic!("not done")
    };
    assert_eq!(made["reads"], json!(["disk", 1]));
}

/// Tries to resume the operation from inside itself, as the regular cleanup could.
#[test]
fn a_running_operation_is_not_resumed_a_second_time() {
    struct Meddle {
        runner: Mutex<Option<Arc<Runner>>>,
        seen: Mutex<Vec<RunError>>,
    }
    impl Hook for Meddle {
        fn at(&self, moment: &Moment<'_>) -> Go {
            if let Some(runner) = self.runner.lock().unwrap().take() {
                let error = ready(runner.resume(moment.operation, &[], Resume::Undo)).unwrap_err();
                self.seen.lock().unwrap().push(error);
            }
            Go::On
        }
    }
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let hook = Arc::new(Meddle {
        runner: Mutex::default(),
        seen: Mutex::default(),
    });
    let runner = Arc::new(Runner::new(log, hook.clone()));
    *hook.runner.lock().unwrap() = Some(runner.clone());
    let new = NewOperation {
        id: id(),
        kind: "test".into(),
        input: json!(null),
    };
    let steps = plan(&things, |_| {});
    ready(runner.start(new, &steps)).unwrap();
    assert_eq!(*hook.seen.lock().unwrap(), [RunError::AlreadyRunning]);

    // When it has ended, the claim is gone.
    let end = ready(runner.resume(&id(), &steps, Resume::Finish)).unwrap();
    assert!(matches!(end, Outcome::Done(_)));
}

#[test]
fn a_plan_that_does_not_fit_is_refused() {
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let twice: [Box<dyn Step>; 2] = [
        Box::new(make("disk", &things)),
        Box::new(make("disk", &things)),
    ];
    assert_eq!(
        start(&log, Arc::new(NoHook), &twice),
        Err(RunError::SameName)
    );

    let steps = plan(&things, |_| {});
    let missing = resume(&log, Arc::new(NoHook), &steps, Resume::Finish);
    assert_eq!(missing, Err(RunError::NotFound));

    start(&log, StopAfter::new(1), &steps).unwrap_err();
    let fewer = resume(&log, Arc::new(NoHook), &steps[..2], Resume::Finish);
    assert_eq!(fewer, Err(RunError::OtherPlan));
}

/// The real program runs these on several threads.
#[test]
fn the_futures_can_move_between_threads() {
    fn movable<T: Send>(value: T) -> T {
        value
    }
    let (log, things) = (Arc::new(Log::default()), Things::default());
    let runner = Runner::new(log, Arc::new(NoHook));
    let steps = plan(&things, |_| {});
    let id = id();
    drop(movable(runner.resume(&id, &steps, Resume::Finish)));
}
