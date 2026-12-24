//! Click files: who opened a page, and when. Spec 09 has the format.

/// Is this how people really clicked?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Invented,
    Recorded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub at: u64,
    /// Until when something keeps the fork awake. The same as `at` for a simple click.
    pub until: u64,
    pub who: String,
}

/// Seconds from the beginning of the file. `visits` is in the order of `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clicks {
    pub origin: Origin,
    pub about: String,
    pub ends: u64,
    pub visits: Vec<Visit>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClicksError {
    /// Counted from 1, as an editor does.
    #[error("line {line}: {why}")]
    Line { line: usize, why: String },
    #[error("reading click files is not built yet (#52)")]
    NotBuilt,
}

impl Clicks {
    pub fn read(_text: &str) -> Result<Self, ClicksError> {
        Err(ClicksError::NotBuilt)
    }
}
