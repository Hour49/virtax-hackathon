//! A read has a time, and a save has none (spec 02, "A read has 1.5 seconds"). The test says when the
//! time is up, so nothing here waits for a clock.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
#[path = "support/held.rs"]
mod held;
mod support;

use held::Held;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use support::*;
use yours_access::{Access, Error, Operation, Output, PageEnd};
use yours_core::Answer;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{self, Read};
use yours_core::formats::class_app_v2;
use yours_core::formats::pass::Pass;
use yours_core::ids::{MachineId, RequestId};
use yours_core::ports::live::{ReleaseState, Saved};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::text::Text;
use yours_testkit::build::*;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::run;

type Time = Pin<Box<dyn Future<Output = ()> + Send>>;
type Polled = Poll<Result<Output, Error>>;

struct Stage {
    rig: Rig,
    store: Arc<Held<FakeLive>>,
    ledger: Arc<Held<FakeLedger>>,
    access: Access,
    is_up: Arc<AtomicBool>,
}

/// Which of the two stands still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slow {
    Ledger,
    Store,
}

fn stage(rig: Rig, slow: Slow) -> Stage {
    let store = Held::new(&rig.live, slow == Slow::Store);
    let ledger = Held::new(&rig.ledger, slow == Slow::Ledger);
    let access = Access::new(
        key(),
        rig.clock.clone(),
        ledger.clone(),
        store.clone(),
        rig.pages.clone(),
    );
    Stage {
        rig,
        store,
        ledger,
        access,
        is_up: Arc::default(),
    }
}

fn poll(request: &mut Answer<'_, Output, Error>) -> Polled {
    let mut context = Context::from_waker(Waker::noop());
    request.as_mut().poll(&mut context)
}

const TOO_LONG: Polled = Poll::Ready(Err(Error::TookTooLong));

impl Stage {
    fn time(&self) -> Time {
        let is_up = self.is_up.clone();
        Box::pin(std::future::poll_fn(move |_| {
            match is_up.load(Ordering::SeqCst) {
                true => Poll::Ready(()),
                false => Poll::Pending,
            }
        }))
    }

    fn time_is_up(&self) {
        self.is_up.store(true, Ordering::SeqCst);
    }

    fn sends<'a>(
        &'a self,
        machine: &'a MachineId,
        wire: Option<&'a Secret<String>>,
        operation: &'a Operation,
    ) -> Answer<'a, Output, Error> {
        self.access
            .execute_within(machine, wire, operation, self.time())
    }

    fn send(&self) -> Answer<'_, Output, Error> {
        self.sends(&self.rig.caller, self.rig.wire.as_ref(), &self.rig.op)
    }

    fn page_knows(&self) -> bool {
        self.access.data_took_too_long(&self.rig.pass.request)
    }

    /// The four places of the page are free: a fifth request would be refused at once.
    fn has_all_places(&self) -> bool {
        self.store.holds.store(true, Ordering::SeqCst);
        let mut running: Vec<_> = (0..yours_access::MOST_RUNNING)
            .map(|_| {
                let (caller, wire) = (&self.rig.caller, self.rig.wire.as_ref());
                self.access.execute(caller, wire, &self.rig.op)
            })
            .collect();
        running.iter_mut().all(|one| poll(one).is_pending())
    }
}

/// Wherever it waits, and in both contracts. `Rig::current` reads a small record of its wish, so the
/// ledger is asked for the version and for the machine.
#[test]
fn a_read_is_given_up_when_its_time_is_over_and_its_page_knows() {
    for slow in [Slow::Ledger, Slow::Store] {
        for reads in [Operation::Read(Read::Me), Operation::ReadV2(Read::Me)] {
            let mut stage = stage(Rig::current(), slow);
            stage.rig.op = reads;
            let mut read = stage.send();
            assert_eq!(poll(&mut read), Poll::Pending, "{slow:?}");
            assert!(!stage.page_knows(), "{slow:?}");
            stage.time_is_up();
            assert_eq!(poll(&mut read), TOO_LONG, "{slow:?}");
            // Before its answer goes out, so the router hears it however fast the app gives up.
            assert!(stage.page_knows(), "{slow:?}");
            drop(read);
            stage.ledger.let_go();
            assert!(stage.has_all_places(), "{slow:?}");
            assert!(stage.page_knows(), "{slow:?}");
            let page = &stage.rig.pass.request;
            assert_eq!(stage.access.end(page, PageEnd::Finished), Ok(()));
            assert!(!stage.page_knows(), "the page is over");
        }
    }
}

#[test]
fn an_answer_that_is_there_when_the_time_ends_counts() {
    let stage = stage(Rig::current(), Slow::Store);
    let mut read = stage.send();
    assert_eq!(poll(&mut read), Poll::Pending);
    stage.store.let_go();
    stage.time_is_up();
    assert_eq!(poll(&mut read), Poll::Ready(Rig::missing_record()));
    assert!(!stage.page_knows());
}

/// One read of a page is slow and the others are not. The page still knows.
#[test]
fn a_later_good_read_does_not_make_the_page_forget() {
    let stage = stage(Rig::current(), Slow::Store);
    let mut read = stage.send();
    assert_eq!(poll(&mut read), Poll::Pending);
    stage.time_is_up();
    assert_eq!(poll(&mut read), TOO_LONG);
    stage.store.let_go();
    assert_eq!(poll(&mut stage.send()), Poll::Ready(Rig::missing_record()));
    assert!(stage.page_knows());
}

/// Cut off, nobody would know whether it was done.
#[test]
fn a_save_is_never_given_up() {
    for slow in [Slow::Ledger, Slow::Store] {
        let mut stage = stage(Rig::current(), slow);
        stage.rig.op = message("teacher-1");
        stage.time_is_up();
        let mut save = stage.send();
        for _ in 0..3 {
            assert_eq!(poll(&mut save), Poll::Pending, "{slow:?}");
        }
        assert!(!stage.page_knows(), "{slow:?}");
        stage.ledger.let_go();
        stage.store.let_go();
        let saved = poll(&mut save);
        assert!(
            matches!(saved, Poll::Ready(Ok(Output::Saved(Saved::Now(_))))),
            "{slow:?}: {saved:?}"
        );
    }
}

/// A version can close its connection, be refused or meet a failure whenever it likes. Only our own
/// limit says "too long".
#[test]
fn nothing_but_our_own_limit_marks_a_page() {
    let mut stage = stage(Rig::current(), Slow::Store);
    let mut dropped = stage.send();
    assert_eq!(poll(&mut dropped), Poll::Pending);
    drop(dropped);
    assert!(!stage.page_knows());

    stage.store.let_go();
    stage.time_is_up();
    let foreign = Read::Extra(extra("foreign-wish", "tick"));
    stage.rig.op = Operation::Read(foreign);
    let refused = Poll::Ready(Err(Error::Refused(Refusal::OtherWish)));
    assert_eq!(poll(&mut stage.send()), refused);
    let faults = &stage.rig.live.faults;
    faults.next(LiveCall::Read, LiveFault::Lost);
    stage.rig.op = Operation::Read(Read::Me);
    let failed = Poll::Ready(Err(Error::StoreUnavailable));
    assert_eq!(poll(&mut stage.send()), failed);
    assert!(!stage.page_knows());
}

/// Each of them names the page in its pass, and none of them is a request of this page.
#[test]
fn a_stranger_can_not_mark_the_page_of_somebody() {
    let stage = stage(Rig::current(), Slow::Ledger);
    let with = |change: fn(&mut Pass)| {
        let mut pass = stage.rig.pass.clone();
        change(&mut pass);
        signed(&claims(&pass))
    };
    let altered = with(|pass| pass.action = action("another action"));
    let forged = Secret::new(format!("{}x", stage.rig.wire.as_ref().unwrap().expose()));
    let (caller, other) = (stage.rig.caller.clone(), machine("machine-2"));
    let read = Operation::Read(Read::Me);
    stage.time_is_up();
    for (machine, wire) in [
        (&caller, Some(&altered)),
        (&caller, Some(&forged)),
        (&caller, None),
        (&other, stage.rig.wire.as_ref()),
    ] {
        assert_eq!(poll(&mut stage.sends(machine, wire, &read)), TOO_LONG);
        assert!(!stage.page_knows(), "{machine} {wire:?}");
    }
    assert_eq!(poll(&mut stage.send()), TOO_LONG);
    assert!(stage.page_knows());
}

#[test]
fn a_page_does_not_know_about_another_page() {
    let mut rig = Rig::current();
    let mut other = rig.pages[0].clone();
    other.pass.request = RequestId::new("request-second").unwrap();
    let second = other.pass.request.clone();
    rig.pages.push(other);
    let stage = stage(rig, Slow::Store);
    stage.time_is_up();
    assert_eq!(poll(&mut stage.send()), TOO_LONG);
    assert!(stage.page_knows());
    assert!(!stage.access.data_took_too_long(&second));
}

/// In a test world a slow server must not count against the version.
#[test]
fn a_watched_page_says_that_it_was_our_failure() {
    let mut rig = Rig::current();
    let page = std::mem::take(&mut rig.pages).remove(0);
    let stage = stage(rig, Slow::Store);
    stage.access.open_watched(page, 10).unwrap();
    stage.time_is_up();
    assert_eq!(poll(&mut stage.send()), TOO_LONG);
    let watched = stage.access.end_watched(&stage.rig.pass.request).unwrap();
    assert_eq!(watched.failure, Some(Error::TookTooLong));
    assert!(!watched.operations[0].allowed);
}

/// Every save that there is. Our page "This is taking longer than usual" stands on this: it loads a page
/// view again, and that is safe only if the first one can't have saved anything.
#[test]
fn a_page_view_can_not_save_whatever_the_app_sends() {
    let (old, new) = every_save();
    let saves: Vec<_> = old.into_iter().chain(new).collect();
    assert_eq!(saves.len(), 10);
    for form_of_page in [None, Some(form())] {
        let mut rig = Rig::current();
        run(rig.live.migrate(&World::Live, &[contract_2()])).unwrap();
        rig.pages[0].may_write = false;
        rig.pages[0].form = form_of_page;
        // The store would stand still, so a save that reached it would not come back.
        let stage = stage(rig, Slow::Store);
        for save in &saves {
            let (caller, wire) = (&stage.rig.caller, stage.rig.wire.as_ref());
            let answer = poll(&mut stage.access.execute(caller, wire, save));
            let refused = Err(Error::Refused(Refusal::OperationNotAllowed));
            assert_eq!(answer, Poll::Ready(refused), "{save:?}");
        }
        assert_eq!(stage.store.calls(), 0);
    }
}

/// All that both contracts have. When contract 1 gets a new one, the `match` no longer compiles.
fn every_save() -> (Vec<Operation>, Vec<Operation>) {
    use class_app_v1::Write as V1;
    use class_app_v2::Write as V2;
    let deadline = || serde_json::from_value(serde_json::json!("2027-01-10T12:00:00Z")).unwrap();
    let value = || serde_json::from_value(serde_json::json!(true)).unwrap();
    let record = || extra("version-steps", "tick");
    let hand_in = || class_app_v1::NewSubmission {
        assignment: row(1),
        work: Text::new("done").unwrap(),
    };
    let old = [
        V1::CreateAssignment(class_app_v1::NewAssignment {
            class: "class-7a".to_owned().try_into().unwrap(),
            title: Text::new("title").unwrap(),
            instructions: Text::new("text").unwrap(),
            deadline: deadline(),
        }),
        V1::CreateSubmission(hand_in()),
        V1::CreateMessage(class_app_v1::NewMessage {
            to: person("teacher-1"),
            about_pupil: person("pupil-1"),
            text: Text::new("text").unwrap(),
        }),
        V1::PutExtra(record(), value()),
        V1::DeleteExtra(record()),
    ];
    let new = old.clone().map(|write| match write {
        V1::CreateAssignment(it) => V2::ScheduleAssignment(class_app_v2::NewAssignment {
            class: it.class,
            title: it.title,
            instructions: it.instructions,
            due_at: it.deadline,
        }),
        V1::CreateSubmission(_) => V2::CreateSubmission(hand_in()),
        V1::CreateMessage(it) => V2::CreateMessage(class_app_v2::NewMessage {
            to: it.to,
            about_pupil: it.about_pupil,
            text: it.text,
            teacher_only: false,
        }),
        V1::PutExtra(record, value) => V2::PutExtra(record, value),
        V1::DeleteExtra(record) => V2::DeleteExtra(record),
    });
    let (step, form) = (step(1), form());
    let old = old.map(|write| {
        let form = form.clone();
        Operation::Save { step, form, write }
    });
    let new = new.map(|write| {
        let form = form.clone();
        Operation::SaveV2 { step, form, write }
    });
    (old.into(), new.into())
}
