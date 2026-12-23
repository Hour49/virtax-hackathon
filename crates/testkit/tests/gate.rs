//! The fake gate passes the suite of its port.
#![allow(clippy::unwrap_used)]

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_testkit::gate::{FakeGate, OpenPage};
use yours_testkit::run;
use yours_testkit::suite::gate::{self, Setup, Visitors};

type Comes = Pin<Box<dyn Future<Output = OpenPage> + Send>>;

/// Pages that wait, and pages that are in a machine.
#[derive(Default)]
struct People {
    gate: FakeGate,
    waiting: Mutex<Vec<Comes>>,
    pages: Mutex<Vec<OpenPage>>,
}

impl Visitors for People {
    fn one_comes(&self) {
        let gate = self.gate.clone();
        let comes = Box::pin(async move { gate.page().await });
        self.waiting.lock().unwrap().push(comes);
    }

    fn in_machines(&self) -> usize {
        self.gate.in_machines()
    }

    fn one_is_done(&self) {
        self.pages.lock().unwrap().pop();
    }

    fn settle(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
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
