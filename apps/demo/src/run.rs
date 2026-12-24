//! Which start of the demo made something, and whether its program has ended.

use std::fmt;

/// The value of the label. A process ID alone is used again after a while, so the start time is there too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Run {
    pub process: u32,
    /// As `/proc/<process>/stat` has it: field 22.
    pub started: u64,
}

impl Run {
    /// This program. `None`: `/proc` doesn't say when it began.
    pub fn this() -> Option<Self> {
        None
    }

    /// The other way round than `Display`. `None`: not a label of ours.
    pub fn read(_label: &str) -> Option<Self> {
        None
    }

    /// Not built yet. When we can't find out, it is not over, so nobody removes its things.
    pub fn is_over(&self) -> bool {
        false
    }
}

impl fmt::Display for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.process, self.started)
    }
}
