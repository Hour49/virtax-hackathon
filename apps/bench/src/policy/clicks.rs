//! Click files: who opened a page, and when. Spec 09 has the format.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use yours_core::time::Time;

/// Is this how people really clicked?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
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
}

impl Clicks {
    pub fn read(text: &str) -> Result<Self, ClicksError> {
        let mut lines = text.lines();
        let head: Head = parse(1, lines.next().unwrap_or_default())?;
        if head.format != 1 {
            return Err(refused(1, "this program reads format 1"));
        }
        if Time::from_seconds(head.ends).is_err() {
            return Err(refused(1, "the end is too late"));
        }
        let mut clicks = Self {
            origin: head.origin,
            about: head.about,
            ends: head.ends,
            visits: Vec::new(),
        };
        let mut before = 0;
        for (number, line) in (2..).zip(lines) {
            let Line { at, who, until } = parse(number, line)?;
            let until = until.unwrap_or(at);
            if at < before {
                return Err(refused(number, "earlier than the line before"));
            }
            if until < at || until > clicks.ends {
                return Err(refused(number, "ends before it begins, or after the file"));
            }
            if who.is_empty() {
                return Err(refused(number, "nobody has this name"));
            }
            before = at;
            clicks.visits.push(Visit { at, until, who });
        }
        Ok(clicks)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    format: u32,
    origin: Origin,
    about: String,
    ends: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    at: u64,
    who: String,
    until: Option<u64>,
}

fn parse<T: DeserializeOwned>(line: usize, text: &str) -> Result<T, ClicksError> {
    // serde_json sees one line only and calls it line 1.
    serde_json::from_str(text).map_err(|error| {
        let why = error.to_string().replace("at line 1 column", "at column");
        ClicksError::Line { line, why }
    })
}

fn refused(line: usize, why: &str) -> ClicksError {
    ClicksError::Line {
        line,
        why: why.to_owned(),
    }
}
