//! Time and random IDs.

use crate::time::Time;

pub trait Clock: Send + Sync {
    fn now(&self) -> Time;
}

pub trait Ids: Send + Sync {
    /// 16 random bytes that nobody can guess. The IDs in `core::ids` are made from them.
    fn random(&self) -> [u8; 16];
}
