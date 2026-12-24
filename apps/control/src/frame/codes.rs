//! The codes that carry a session from `app` to `try` or `manage`. They are in memory only.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use yours_core::ids::Hash;
use yours_core::ports::live::Session;
use yours_core::secret::Secret;
use yours_core::time::Time;

/// The addresses that get a session with a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum To {
    Try,
    Manage,
}

impl To {
    pub fn label(self) -> &'static str {
        match self {
            Self::Try => "try",
            Self::Manage => "manage",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        [Self::Try, Self::Manage]
            .into_iter()
            .find(|to| to.label() == label)
    }
}

pub(super) struct Code {
    pub code: Secret<String>,
    pub to: To,
    /// The hash of what the browser that asked has in a cookie.
    pub asked: Hash,
    pub session: Session,
    pub until: Time,
}

/// Oldest first.
pub(super) struct Codes {
    waiting: Mutex<VecDeque<Code>>,
    of_one_person: usize,
    of_all: usize,
}

impl Codes {
    pub fn new(of_one_person: usize, of_all: usize) -> Self {
        Self {
            waiting: Mutex::default(),
            of_one_person,
            of_all,
        }
    }

    fn waiting(&self, now: Time) -> MutexGuard<'_, VecDeque<Code>> {
        let waiting = self.waiting.lock();
        let mut waiting = waiting.unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|one| now < one.until);
        waiting
    }

    pub fn add(&self, new: Code, now: Time) {
        let mut waiting = self.waiting(now);
        let is_theirs = |one: &Code| one.session.person == new.session.person;
        if waiting.iter().filter(|one| is_theirs(one)).count() >= self.of_one_person
            && let Some(oldest) = waiting.iter().position(is_theirs)
        {
            waiting.remove(oldest);
        }
        if waiting.len() >= self.of_all {
            waiting.pop_front();
        }
        waiting.push_back(new);
    }

    /// The session, once. Another browser gets nothing, and doesn't use the code up.
    pub fn take(&self, code: &str, to: To, asked: &Hash, now: Time) -> Option<Session> {
        let mut waiting = self.waiting(now);
        let fits = |one: &Code| one.code.expose() == code && one.to == to && one.asked == *asked;
        let place = waiting.iter().position(fits)?;
        waiting.remove(place).map(|one| one.session)
    }
}
