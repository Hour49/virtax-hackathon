//! Time as a value. Core never reads a clock: whoever calls it brings the time along.

use crate::text::Invalid;
use serde::{Deserialize, Serialize};

const DAY: u64 = 86_400;
/// The first second of the year 10000, which the text form cannot show.
const END: u64 = 253_402_300_800;

/// Whole seconds since 1 January 1970, UTC. In JSON this is a number, as in the pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct Time(u64);

impl Time {
    pub fn from_seconds(seconds: u64) -> Result<Self, Invalid> {
        if seconds < END {
            Ok(Self(seconds))
        } else {
            Err(Invalid { what: "time" })
        }
    }

    pub fn seconds(self) -> u64 {
        self.0
    }

    /// This time and `seconds` more. It stops at the end of the year 9999.
    pub fn plus(self, seconds: u64) -> Self {
        Self(self.0.saturating_add(seconds).min(END - 1))
    }

    /// How many seconds have passed since `earlier`. A clock that went back gives 0.
    pub fn since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

impl TryFrom<u64> for Time {
    type Error = Invalid;
    fn try_from(seconds: u64) -> Result<Self, Invalid> {
        Self::from_seconds(seconds)
    }
}

impl From<Time> for u64 {
    fn from(time: Time) -> Self {
        time.0
    }
}

/// The same moment as the app's data writes it: `2026-12-23T12:00:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TextTime(pub Time);

fn days_in_year(year: u64) -> u64 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    if leap { 366 } else { 365 }
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => days_in_year(year) - 337,
        _ => 31,
    }
}

impl From<TextTime> for String {
    fn from(TextTime(time): TextTime) -> Self {
        let (mut days, second) = (time.0 / DAY, time.0 % DAY);
        let mut year = 1970;
        while days >= days_in_year(year) {
            days -= days_in_year(year);
            year += 1;
        }
        let mut month = 1;
        while days >= days_in_month(year, month) {
            days -= days_in_month(year, month);
            month += 1;
        }
        format!(
            "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
            days + 1,
            second / 3600,
            second / 60 % 60,
            second % 60
        )
    }
}

impl TryFrom<String> for TextTime {
    type Error = Invalid;

    fn try_from(text: String) -> Result<Self, Invalid> {
        parse(&text)
            .filter(|time| String::from(*time) == text)
            .ok_or(Invalid { what: "time" })
    }
}

/// Reads the numbers. The caller writes the result out again and compares, which catches wrong
/// separators and dates that don't exist.
fn parse(text: &str) -> Option<TextTime> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    let days = (1970..year).map(days_in_year).sum::<u64>()
        + (1..month).map(|m| days_in_month(year, m)).sum::<u64>()
        + (day - 1);
    let seconds = days * DAY + hour * 3600 + minute * 60 + second;
    Time::from_seconds(seconds).ok().map(TextTime)
}
