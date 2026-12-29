//! The places where a program can end: before and after every call to the outside, and at every
//! moment of the `Runner`. A test counts them and lets the program end at each one. It needs no names
//! of steps, so the code is free to choose them.

use crate::lock;
use std::future::pending;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use yours_core::operation::{Go, Hook, Moment, When};

/// Whether a call that never comes back has done its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hangs {
    Before,
    After,
}

/// Where a place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Before the call, which has done nothing yet.
    BeforeCall,
    /// The call is done, and the program has not heard so.
    AfterCall,
    /// A moment of a step.
    Step(When),
}

/// One place where the program can end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// The first is 1.
    pub number: usize,
    pub at: At,
    /// The name of the call or of the step.
    pub name: &'a str,
}

pub type Watch = Box<dyn Fn(&Place<'_>) + Send + Sync>;

/// Somebody else does this before the next calls with this name.
struct Meanwhile {
    name: String,
    times: usize,
    happens: Box<dyn FnMut() + Send>,
}

#[derive(Default)]
pub struct Places {
    /// It ends at this one. The first is 1.
    ends_at: Option<usize>,
    hangs: Option<(String, Hangs)>,
    meanwhile: Mutex<Option<Meanwhile>>,
    is_hanging: AtomicBool,
    passed: AtomicUsize,
    calls: Mutex<Vec<String>>,
    watch: Option<Watch>,
}

impl Places {
    pub fn ending_at(place: usize) -> Self {
        Self {
            ends_at: Some(place),
            ..Self::default()
        }
    }

    /// Hears of every place that the program comes to, also of the one where it ends, just before that. It
    /// hears nothing of an ended program.
    pub fn watched(self, watch: Watch) -> Self {
        Self {
            watch: Some(watch),
            ..self
        }
    }

    /// The first call with this name never comes back. The program goes on.
    pub fn hanging_at(name: &str, when: Hangs) -> Self {
        Self {
            hangs: Some((name.to_owned(), when)),
            ..Self::default()
        }
    }

    /// Somebody else does this right before each of the first calls with this name. The program does not
    /// notice.
    pub fn meanwhile(name: &str, times: usize, happens: impl FnMut() + Send + 'static) -> Self {
        let meanwhile = Meanwhile {
            name: name.to_owned(),
            times,
            happens: Box::new(happens),
        };
        Self {
            meanwhile: Mutex::new(Some(meanwhile)),
            ..Self::default()
        }
    }

    fn let_it_happen(&self, name: &str) {
        let mut meanwhile = lock(&self.meanwhile);
        if let Some(one) = meanwhile.as_mut()
            && one.name == name
            && one.times > 0
        {
            one.times -= 1;
            (one.happens)();
        }
    }

    pub fn is_hanging(&self) -> bool {
        self.is_hanging.load(Ordering::Relaxed)
    }

    pub fn passed(&self) -> usize {
        self.passed.load(Ordering::Relaxed)
    }

    /// The names of the calls, in order.
    pub fn calls(&self) -> Vec<String> {
        lock(&self.calls).clone()
    }

    pub fn note(&self, name: &str) {
        lock(&self.calls).push(name.to_owned());
    }

    fn is_the_end(&self, at: At, name: &str) -> bool {
        let number = self.passed.fetch_add(1, Ordering::Relaxed) + 1;
        let is_ended = self.ends_at.is_some_and(|end| number > end);
        if let Some(watch) = &self.watch
            && !is_ended
        {
            watch(&Place { number, at, name });
        }
        self.ends_at.is_some_and(|end| number >= end)
    }

    async fn hang(&self, name: &str, when: Hangs) {
        let is_meant = self
            .hangs
            .as_ref()
            .is_some_and(|hangs| *hangs == (name.to_owned(), when));
        if is_meant && !self.is_hanging.swap(true, Ordering::Relaxed) {
            pending::<()>().await;
        }
    }

    /// The program can end before the call, and after it without having heard the answer. Then this
    /// never comes back: drop it.
    pub async fn around<T>(&self, name: &str, call: impl Future<Output = T>) -> T {
        if self.is_the_end(At::BeforeCall, name) {
            pending::<()>().await;
        }
        self.note(name);
        self.hang(name, Hangs::Before).await;
        self.let_it_happen(name);
        let answer = call.await;
        self.hang(name, Hangs::After).await;
        if self.is_the_end(At::AfterCall, name) {
            pending::<()>().await;
        }
        answer
    }
}

/// Between the ledger and the steps.
impl Hook for Places {
    fn at(&self, moment: &Moment<'_>) -> Go {
        if self.is_the_end(At::Step(moment.when), moment.step) {
            Go::Stop
        } else {
            Go::On
        }
    }
}
