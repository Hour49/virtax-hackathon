//! Several people look around at the same time. Every visit waits here until nothing else can happen, and then
//! the test chooses which one is answered. So each order can be played, without a clock.

use crate::stage::{ALL_PEOPLE, App, Stage};
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use yours_core::Answer;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{MachineId, PersonId, TestWorldId};
use yours_core::ports::guest::{DialError, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, Observation, Observations, VisitError};
use yours_core::version::OldVersionSafety::{self, Safe, Unsafe};

/// Which of the visits that wait is answered next.
#[derive(Debug, Clone, Copy)]
enum Next {
    Oldest,
    Newest,
    /// Of whoever comes last in the order of the people.
    LastPerson,
}

struct Waits {
    number: usize,
    machine: MachineId,
    person: PersonId,
    waker: Waker,
}

#[derive(Default)]
struct Queue {
    waiting: Vec<Waits>,
    /// How many there were so far.
    visits: usize,
    /// These may go on.
    called: Vec<usize>,
    /// The most that ever waited: for one machine, and in all.
    most: (usize, usize),
}

/// In front of the pages.
struct Turnstile {
    pages: Arc<dyn Observations>,
    queue: Arc<Mutex<Queue>>,
}

impl Observations for Turnstile {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            let mut its_number = None;
            poll_fn(|context| {
                let queue = &mut *self.queue.lock().unwrap();
                let number = *its_number.get_or_insert_with(|| {
                    queue.visits += 1;
                    queue.visits
                });
                if queue.called.contains(&number) {
                    return Poll::Ready(());
                }
                queue.waiting.retain(|one| one.number != number);
                queue.waiting.push(Waits {
                    number,
                    machine: machine.clone(),
                    person: person.clone(),
                    waker: context.waker().clone(),
                });
                queue.waiting.sort_by_key(|one| one.number);
                Poll::Pending
            })
            .await;
            self.pages.visit(machine, person, request).await
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<serde_json::Value>, StoreError> {
        self.pages.record(world, person, record)
    }
}

impl Queue {
    fn call(&mut self, next: Next) {
        let mut machines = BTreeMap::<_, usize>::new();
        for one in &self.waiting {
            *machines.entry(&one.machine).or_default() += 1;
        }
        let at_one = machines.into_values().max().unwrap();
        self.most.0 = self.most.0.max(at_one);
        self.most.1 = self.most.1.max(self.waiting.len());

        let waiting = 0..self.waiting.len();
        let which = match next {
            Next::Oldest => 0,
            Next::Newest => self.waiting.len() - 1,
            Next::LastPerson => waiting.max_by_key(|at| &self.waiting[*at].person).unwrap(),
        };
        let one = self.waiting.remove(which);
        self.called.push(one.number);
        one.waker.wake();
    }
}

type Ended = Result<Option<OldVersionSafety>, CheckError>;

fn plays(stage: &Stage, next: Next) -> (Ended, (usize, usize)) {
    let queue = Arc::new(Mutex::new(Queue::default()));
    let its = queue.clone();
    let through = |pages| -> Arc<dyn Observations> { Arc::new(Turnstile { pages, queue: its }) };
    let ended = stage.test_through(through, || queue.lock().unwrap().call(next));
    let most = queue.lock().unwrap().most;
    (ended, most)
}

/// Two people at one machine, and the machines of both apps.
#[test]
fn only_a_few_look_at_the_same_time() {
    for next in [Next::Oldest, Next::Newest, Next::LastPerson] {
        let (ended, most) = plays(&Stage::new(|_| {}), next);
        assert_eq!(ended, Ok(Some(Safe)), "{next:?}");
        assert_eq!(most, (2, 4), "{next:?}");
    }
}

/// Two things go wrong, and each alone would give another answer. It is the first person in the first app who
/// counts, as if they had looked one after the other.
#[test]
fn whoever_is_faster_changes_nothing() {
    let why = || "planned".to_owned();
    let silent = || VisitError::from(DialError::NoAnswer { why: why() });
    let broken = || VisitError::NotShown { why: why() };
    let gone = || VisitError::from(DialError::NotReached { why: why() });
    let store = || VisitError::from(StoreError::Failed { why: why() });
    let failed = |error: VisitError| Err(CheckError::Visit(error));

    let [first, second, .., last] = ALL_PEOPLE_IN_ORDER;
    let (old, new) = (App::Old, App::New);
    let cases = [
        ((old, first, silent()), (old, second, broken()), Ok(None)),
        (
            (old, first, broken()),
            (old, second, silent()),
            Ok(Some(Unsafe)),
        ),
        (
            (old, first, broken()),
            (old, second, gone()),
            Ok(Some(Unsafe)),
        ),
        ((old, first, gone()), (old, second, store()), failed(gone())),
        (
            (old, first, store()),
            (old, second, gone()),
            failed(store()),
        ),
        // The old app comes first before anything is typed, although its last person does not.
        (
            (old, last, broken()),
            (new, first, gone()),
            Ok(Some(Unsafe)),
        ),
        ((old, last, silent()), (new, first, store()), Ok(None)),
        ((old, last, gone()), (new, first, silent()), failed(gone())),
    ];
    for (one, other, expected) in cases {
        for next in [Next::Oldest, Next::Newest, Next::LastPerson] {
            for both in [[&one, &other], [&other, &one]] {
                let stage = Stage::new(|plan| plan.page_for = both.map(Clone::clone).into());
                let (ended, _) = plays(&stage, next);
                assert_eq!(ended, expected, "{both:?}, {next:?}");
            }
        }
    }
}

/// The test goes through the people in this order.
const ALL_PEOPLE_IN_ORDER: [&str; 4] = {
    let [six, five, first, second] = ALL_PEOPLE;
    [five, six, first, second]
};
