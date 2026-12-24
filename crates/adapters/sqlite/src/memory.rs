//! Rows that the thread has read, for readers who must not stand behind the writes of others: a commit can take
//! the disk a second, and a page of a person asks for their machine and their version several times.
//!
//! - Only a read on the thread puts a row in here. A write never does, so nothing in here was not committed.
//! - From the call of a write until the thread is done with it, its row is not answered from here. Whoever asks
//!   stands behind the write, as for everything else. That also holds when the caller of the write has gone.
//! - Then the row is forgotten, however the write ended: also after an error, which can mean "stored all the same",
//!   and after `Changed`. Only then does the caller of the write get the answer.
//! - Nobody remembers that a row does not exist.
//!
//! So nobody gets an older row than without it, as long as a file has one living `SqliteLedger`.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A table and the key of a row. Without a key: the list of all its rows.
pub type Name = (&'static str, Option<String>);

#[derive(Debug, Default)]
struct Kept {
    answers: BTreeMap<Name, Box<dyn Any + Send>>,
    /// One for each write that was called and is not over.
    writes: Vec<Name>,
}

#[derive(Debug, Clone, Default)]
pub struct Memory(Arc<Mutex<Kept>>);

/// A write that was called. Without `over`, its row is never answered from memory again: if the thread breaks in the
/// middle, nobody knows what is on the disk.
#[must_use]
pub struct Writing {
    memory: Memory,
    row: Name,
}

impl Memory {
    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None`: ask the thread.
    pub fn find<T: Clone + 'static>(&self, name: &Name) -> Option<T> {
        let kept = self.lock();
        let (table, key) = name;
        let mut writes = kept.writes.iter();
        if writes.any(|(its, row)| its == table && (key.is_none() || row == key)) {
            return None;
        }
        kept.answers.get(name)?.downcast_ref::<T>().cloned()
    }

    /// Only for the thread, with what it has just read outside of a transaction.
    pub fn keep<T: Send + 'static>(&self, name: Name, answer: T) {
        self.lock().answers.insert(name, Box::new(answer));
    }

    pub fn write(&self, table: &'static str, key: String) -> Writing {
        let row = (table, Some(key));
        self.lock().writes.push(row.clone());
        Writing {
            memory: self.clone(),
            row,
        }
    }
}

impl Writing {
    /// Only for the thread, after the commit or the error, and before the answer.
    pub fn over(self) {
        let mut kept = self.memory.lock();
        kept.answers.remove(&self.row);
        kept.answers.remove(&(self.row.0, None));
        // One of them: another write of the same row can still wait.
        if let Some(at) = kept.writes.iter().position(|write| *write == self.row) {
            kept.writes.swap_remove(at);
        }
    }
}
