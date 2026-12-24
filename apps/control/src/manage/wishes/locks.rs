//! One thing at a time for each person, and nobody waits for somebody else.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::sync::OwnedMutexGuard;
use yours_core::ids::PersonId;

type Lock = tokio::sync::Mutex<()>;

/// Only who is at it now, or waits for that. What is left of the others goes when the next one comes.
#[derive(Default)]
pub struct Locks(Mutex<BTreeMap<PersonId, Weak<Lock>>>);

impl Locks {
    /// Waits until nobody else holds the one of this person. Whoever drops the answer lets the next one go on.
    pub async fn of(&self, person: &PersonId) -> OwnedMutexGuard<()> {
        self.find(person).lock_owned().await
    }

    fn find(&self, person: &PersonId) -> Arc<Lock> {
        let mut locks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        locks.retain(|_, lock| lock.strong_count() > 0);
        let lock = locks.get(person).and_then(Weak::upgrade);
        let lock = lock.unwrap_or_default();
        locks.insert(person.clone(), Arc::downgrade(&lock));
        lock
    }
}

#[cfg(test)]
mod tests {
    use super::Locks;
    use std::time::Duration;
    use tokio::time::timeout;
    use yours_testkit::build::person;

    /// Nor does anybody who gave up while they waited.
    #[tokio::test]
    async fn nobody_stays_on_the_list() {
        let locks = Locks::default();
        let first = locks.of(&person("pupil-1")).await;
        let second = timeout(Duration::ZERO, locks.of(&person("pupil-1"))).await;
        assert!(second.is_err(), "two of them at a time");
        drop(first);
        for number in 2..9 {
            drop(locks.of(&person(&format!("pupil-{number}"))).await);
        }
        let left: Vec<_> = locks.0.lock().unwrap().keys().cloned().collect();
        assert_eq!(left, [person("pupil-8")]);
    }
}
