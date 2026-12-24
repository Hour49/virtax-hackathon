//! The fake gate passes the suite of its port.
#![allow(clippy::unwrap_used)]

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_testkit::gate::{FakeGate, OpenPage};
use yours_testkit::run;
use yours_testkit::suite::gate::{self, Setup, Visitors};

/// With `true` for a page view.
type Comes = Pin<Box<dyn Future<Output = (OpenPage, bool)> + Send>>;

/// Pages that wait, and pages that are in a machine.
#[derive(Default)]
struct People {
    gate: FakeGate,
    waiting: Mutex<Vec<Comes>>,
    pages: Mutex<Vec<(OpenPage, bool)>>,
}

impl People {
    fn asks_for_a_page(&self) {
        let gate = self.gate.clone();
        let comes = Box::pin(async move { (gate.page().await, true) });
        self.waiting.lock().unwrap().push(comes);
    }
}

impl Visitors for People {
    fn one_comes(&self) {
        self.asks_for_a_page();
    }

    fn one_saves(&self) {
        let gate = self.gate.clone();
        let comes = Box::pin(async move { (gate.save().await, false) });
        self.waiting.lock().unwrap().push(comes);
    }

    fn in_machines(&self) -> usize {
        self.gate.in_machines()
    }

    fn one_is_done(&self) {
        self.pages.lock().unwrap().pop();
    }

    fn saves_take_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async { self.gate.saves_take_too_long() })
    }

    fn hold_takes_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async { self.gate.hold_takes_too_long() })
    }

    fn settle(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            let ended = |(page, _): &mut (OpenPage, bool)| page.was_ended();
            let ended: Vec<_> = self.pages.lock().unwrap().extract_if(.., ended).collect();
            for (_, is_view) in ended {
                if is_view {
                    self.asks_for_a_page();
                }
            }
            let mut context = Context::from_waker(Waker::noop());
            let mut pages = self.pages.lock().unwrap();
            let mut waiting = self.waiting.lock().unwrap();
            waiting.retain_mut(|comes| match comes.as_mut().poll(&mut context) {
                Poll::Ready(page) => {
                    pages.push(page);
                    false
                }
                Poll::Pending => true,
            });
        })
    }
}

#[test]
fn the_fake_passes_the_suite() {
    run(gate::run(async || {
        let people = People::default();
        Setup {
            gate: Arc::new(people.gate.clone()),
            visitors: Arc::new(people),
        }
    }));
}
