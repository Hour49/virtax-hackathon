//! How much room is left, with everything that is about to start.
//!
//! The platform says what is taken now. While a call that makes or wakes a machine is on its way,
//! nobody knows if that number has the machine in it already. Counting it twice would send people
//! away, and not counting it would start too many. So we remember what the others took before, and
//! believe the new number only as far as it cannot be one of ours.
//!
//! In the same way, a machine that is going to sleep counts as there until its answer has come. Its
//! place is for whoever put it to sleep, and nobody finds it free earlier.
//!
//! Nothing is locked while we ask the platform.

use super::coordinator::lock;
use std::sync::{Arc, Mutex};
use yours_core::ports::platform::{Capacity, PlatformError, Room};

#[derive(Default)]
struct State {
    /// Goes up when something changed that an answer on its way may not know yet.
    changes: u64,
    /// Reserved, and the call that takes it was not sent yet.
    planned: u64,
    /// The call is on its way: the platform counts it, or not yet.
    sent: u64,
    /// The call that puts it to sleep or removes it is on its way: the platform counts it still, or not any more.
    leaving: u64,
    /// What everything else takes, with all of `leaving`.
    others: Option<Taken>,
}

#[derive(Clone, Copy)]
struct Taken {
    used: u64,
    declared: u64,
}

#[derive(Default)]
pub(super) struct Book {
    state: Mutex<State>,
}

impl State {
    /// What the platform would say if everything had happened that is reserved or on its way.
    fn expect(&mut self, seen: &Room) -> Room {
        let (sent, leaving) = (self.sent, self.leaving);
        let others = |seen: u64, before: Option<u64>| {
            let (least, most) = (seen.saturating_sub(sent), seen.saturating_add(leaving));
            before.map_or(seen, |before| before.clamp(least, most))
        };
        let used = seen.total_bytes.saturating_sub(seen.free_bytes);
        let others = Taken {
            used: others(used, self.others.map(|before| before.used)),
            declared: others(
                seen.declared_bytes,
                self.others.map(|before| before.declared),
            ),
        };
        self.others = Some(others);
        let ours = self.planned.saturating_add(self.sent);
        let taken = others.used.saturating_add(ours);
        Room {
            free_bytes: seen.total_bytes.saturating_sub(taken),
            declared_bytes: others.declared.saturating_add(ours),
            ..*seen
        }
    }

    fn change_others(&mut self, change: impl Fn(u64) -> u64) {
        self.changes += 1;
        if let Some(others) = &mut self.others {
            others.used = change(others.used);
            others.declared = change(others.declared);
        }
    }
}

impl Book {
    /// Asks the platform, and again if the answer is from before a change that we know of.
    async fn look<T>(
        &self,
        capacity: &dyn Capacity,
        then: impl FnOnce(&mut State, Room) -> T,
    ) -> Result<T, PlatformError> {
        loop {
            let before = lock(&self.state).changes;
            let seen = capacity.room().await?;
            let mut state = lock(&self.state);
            if state.changes == before {
                let expected = state.expect(&seen);
                return Ok(then(&mut state, expected));
            }
        }
    }

    pub async fn left(&self, capacity: &dyn Capacity) -> Result<u64, PlatformError> {
        self.look(capacity, |_, room| room.left_bytes()).await
    }

    pub async fn reserve(
        self: &Arc<Self>,
        capacity: &dyn Capacity,
        bytes: u64,
    ) -> Result<Result<Reservation, NoRoom>, PlatformError> {
        let reserve = |state: &mut State, expected: Room| {
            if !expected.fits(bytes) {
                return Err(NoRoom(expected));
            }
            state.planned = state.planned.saturating_add(bytes);
            Ok(Reservation {
                book: self.clone(),
                left: Mutex::new(bytes),
            })
        };
        self.look(capacity, reserve).await
    }

    /// Call this right before the call that puts a machine of this size to sleep or removes it. It asks the
    /// platform, because what we remember of the others can be old when nothing was on its way.
    pub async fn leave(
        self: &Arc<Self>,
        capacity: &dyn Capacity,
        bytes: u64,
    ) -> Result<Leaving, PlatformError> {
        let leave = |state: &mut State, _| state.leaving = state.leaving.saturating_add(bytes);
        self.look(capacity, leave).await?;
        Ok(Leaving {
            book: self.clone(),
            bytes,
            left: false,
        })
    }
}

/// What the platform would say now, and it is not enough.
pub(super) struct NoRoom(Room);

impl NoRoom {
    /// Would it be enough if this went away?
    pub fn is_enough_without(&self, leaves: u64, bytes: u64) -> bool {
        let Self(expected) = self;
        let without = Room {
            free_bytes: expected.free_bytes.saturating_add(leaves),
            declared_bytes: expected.declared_bytes.saturating_sub(leaves),
            ..*expected
        };
        without.fits(bytes)
    }
}

/// Settle it when the answer is there. Without a clear "yes", the machine counts as awake.
pub(super) struct Leaving {
    book: Arc<Book>,
    bytes: u64,
    left: bool,
}

impl Leaving {
    pub fn settle(self, answer: &Result<(), PlatformError>) {
        if answer.is_ok() {
            self.has_left();
        }
    }

    pub fn has_left(mut self) {
        self.left = true;
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        let mut state = lock(&self.book.state);
        state.leaving -= self.bytes;
        if self.left {
            state.change_others(|taken| taken.saturating_sub(self.bytes));
        }
    }
}

/// Room for machines that will start. What was not used goes back when it is dropped.
pub(super) struct Reservation {
    book: Arc<Book>,
    left: Mutex<u64>,
}

impl Reservation {
    /// Call this right before the call that makes or wakes a machine of this size.
    pub fn send(&self, bytes: u64) -> Sent {
        let mut left = lock(&self.left);
        let bytes = bytes.min(*left);
        *left -= bytes;
        let mut state = lock(&self.book.state);
        state.planned -= bytes;
        state.sent += bytes;
        Sent {
            book: self.book.clone(),
            bytes,
            happened: true,
        }
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let left = *lock(&self.left);
        lock(&self.book.state).planned -= left;
    }
}

/// Drop it when the answer is there. Without a clear "no", the machine counts as there: the platform
/// will say so when nothing else is on its way.
pub(super) struct Sent {
    book: Arc<Book>,
    bytes: u64,
    happened: bool,
}

impl Sent {
    pub fn settle<T>(mut self, answer: &Result<T, PlatformError>) {
        self.happened = matches!(answer, Ok(_) | Err(PlatformError::Unknown { .. }));
    }
}

impl Drop for Sent {
    fn drop(&mut self) {
        let mut state = lock(&self.book.state);
        state.sent -= self.bytes;
        if self.happened {
            state.change_others(|taken| taken.saturating_add(self.bytes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use yours_core::Answer;

    /// Says these numbers of taken places, one after the other, on a server with this many.
    struct Says(u64, Mutex<VecDeque<u64>>);

    impl Capacity for Says {
        fn room(&self) -> Answer<'_, Room, PlatformError> {
            let taken = lock(&self.1).pop_front().unwrap();
            let room = Room {
                total_bytes: self.0,
                free_bytes: self.0 - taken,
                declared_bytes: taken,
                ratio_percent: 100,
            };
            Box::pin(async move { Ok(room) })
        }
    }

    fn ask(book: &Arc<Book>, places: u64, taken: u64) -> Option<Reservation> {
        let says = Says(places, Mutex::new([taken].into()));
        yours_testkit::run(book.reserve(&says, 1)).unwrap().ok()
    }

    fn leave(book: &Arc<Book>, places: u64, taken: u64) -> Leaving {
        let says = Says(places, Mutex::new([taken].into()));
        yours_testkit::run(book.leave(&says, 1)).unwrap()
    }

    #[test]
    fn what_is_planned_counts_and_goes_back() {
        let book = Arc::<Book>::default();
        let first = ask(&book, 2, 1);
        assert!(first.is_some());
        assert!(ask(&book, 2, 1).is_none());
        drop(first);
        assert!(ask(&book, 2, 1).is_some());
    }

    #[test]
    fn what_is_planned_is_not_left() {
        let book = Arc::<Book>::default();
        let left = || {
            let says = Says(3, Mutex::new([1].into()));
            yours_testkit::run(book.left(&says)).unwrap()
        };
        assert_eq!(left(), 2);
        let _planned = ask(&book, 3, 1).unwrap();
        assert_eq!(left(), 1);
    }

    /// The platform may count it already or not. Both times there is one place left, not two or none.
    #[test]
    fn what_is_on_its_way_counts_once() {
        for seen in [0, 1] {
            let book = Arc::<Book>::default();
            let first = ask(&book, 2, 0).unwrap();
            let sent = first.send(1);
            let second = ask(&book, 2, seen);
            assert!(second.is_some(), "{seen}");
            assert!(ask(&book, 2, seen).is_none(), "{seen}");
            sent.settle(&Ok(()));
            assert!(ask(&book, 2, 1).is_none(), "{seen}");
        }
    }

    #[test]
    fn a_call_that_did_not_happen_gives_its_room_back() {
        let book = Arc::<Book>::default();
        let (one, two) = (ask(&book, 2, 0).unwrap(), ask(&book, 2, 0).unwrap());
        // The other one is on its way all the time, so the platform's number says little.
        let _other = two.send(1);
        one.send(1).settle(&Err::<(), _>(PlatformError::Gone));
        assert!(ask(&book, 2, 1).is_some());
    }

    #[test]
    fn without_an_answer_it_counts() {
        let book = Arc::<Book>::default();
        let (one, two) = (ask(&book, 2, 0).unwrap(), ask(&book, 2, 0).unwrap());
        let _other = two.send(1);
        let why = String::new();
        one.send(1)
            .settle(&Err::<(), _>(PlatformError::Unknown { why }));
        assert!(ask(&book, 2, 1).is_none());
    }

    #[test]
    fn a_machine_that_went_to_sleep_makes_room_while_another_one_starts() {
        let book = Arc::<Book>::default();
        let first = ask(&book, 2, 1).unwrap();
        let _sent = first.send(1);
        assert!(ask(&book, 2, 2).is_none());
        leave(&book, 2, 2).settle(&Ok(()));
        assert!(ask(&book, 2, 1).is_some());
    }

    /// Two places, both taken. One machine goes to sleep, and its answer comes late. So the second
    /// person sees a free place, and the first one hears later that there is one. It is the same.
    #[test]
    fn a_sleep_that_others_saw_first_is_counted_once() {
        let book = Arc::<Book>::default();
        assert!(ask(&book, 2, 2).is_none());
        let leaving = leave(&book, 2, 2);
        let _busy = ask(&book, 3, 1).unwrap().send(1);
        assert!(ask(&book, 3, 1).is_none(), "it is not free yet");
        leaving.settle(&Ok(()));
        let first = ask(&book, 3, 1);
        assert!(first.is_some());
        assert!(ask(&book, 3, 1).is_none(), "one place, not two");
    }

    /// What we remember is from a time when nobody was there.
    #[test]
    fn a_machine_that_leaves_counts_also_when_nobody_asked_for_long() {
        let book = Arc::<Book>::default();
        drop(ask(&book, 2, 0));
        let _leaving = leave(&book, 2, 2);
        assert!(ask(&book, 2, 1).is_none());
    }

    #[test]
    fn a_machine_that_did_not_go_to_sleep_still_counts() {
        let why = String::new;
        for error in [
            PlatformError::NotNow { why: why() },
            PlatformError::Unknown { why: why() },
        ] {
            let book = Arc::<Book>::default();
            let _other = ask(&book, 3, 1).unwrap().send(1);
            leave(&book, 3, 2).settle(&Err(error));
            // Nobody knows which of the two the platform counts.
            let _last = ask(&book, 3, 1).unwrap();
            assert!(ask(&book, 3, 1).is_none());
        }
    }

    /// Somebody else's machines come and go while ours keep starting.
    #[test]
    fn machines_of_others_are_seen_as_soon_as_they_cannot_be_ours() {
        let book = Arc::<Book>::default();
        let _sent = ask(&book, 5, 0).unwrap().send(1);
        assert!(ask(&book, 5, 4).is_some(), "3 of others, 1 on its way");
        let _full = ask(&book, 5, 5);
        assert!(ask(&book, 5, 5).is_none());
        assert!(ask(&book, 5, 1).is_some(), "they are gone again");
    }

    /// The answer was given before the machine was there, and comes after.
    #[test]
    fn an_old_answer_is_asked_for_again() {
        struct Slow(Arc<Book>, Mutex<Option<Sent>>, Says);
        impl Capacity for Slow {
            fn room(&self) -> Answer<'_, Room, PlatformError> {
                let old = self.2.room();
                if let Some(sent) = lock(&self.1).take() {
                    sent.settle(&Ok(()));
                }
                old
            }
        }
        let book = Arc::<Book>::default();
        let sent = ask(&book, 1, 0).unwrap().send(1);
        let says = Says(1, Mutex::new([0, 1].into()));
        let slow = Slow(book.clone(), Mutex::new(Some(sent)), says);
        assert!(
            yours_testkit::run(slow.0.reserve(&slow, 1))
                .unwrap()
                .is_err()
        );
    }
}
