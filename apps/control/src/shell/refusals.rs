//! What the log says about refused data requests. A version can be refused as often as it likes, and nobody cuts
//! our log. So each reason of each machine gets a line at once, and then at most one in `BETWEEN_LINES`, with the
//! number of those that got none. A flood of one reason hides neither another reason nor another machine.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use yours_core::ids::MachineId;
use yours_core::time::Time;

/// In seconds. The doorman waits as long.
const BETWEEN_LINES: u64 = 10;
/// Far more than machines and reasons at one time. Above it, a new machine shares its lines with the others that
/// came too late, one for each reason.
const MOST: usize = 1024;

/// The machine, if we know it, and the reason. The reasons are our own words, so there are only a few dozen.
type Of = (Option<MachineId>, String);

#[derive(Default)]
pub(super) struct Refusals(Mutex<Table>);

#[derive(Default)]
struct Table {
    said: BTreeMap<Of, Said>,
    looked: Option<Time>,
}

struct Said {
    last_line: Time,
    unsaid: u64,
}

/// What to write now.
#[derive(Debug, Default, PartialEq, Eq)]
struct Lines {
    /// This refusal gets a line, and so many before it got none.
    this: Option<u64>,
    /// So many of these got no line, and since then there was none.
    others: Vec<(Of, u64)>,
}

/// Also if the clock went back: better one line too many than silence until it is there again.
fn is_due(last_line: Time, now: Time) -> bool {
    now < last_line || now.since(last_line) >= BETWEEN_LINES
}

impl Refusals {
    pub fn say(&self, machine: Option<&MachineId>, error: &super::data::Error, now: Time) {
        let lines = self.count(machine, format!("{error:?}"), now);
        for ((machine, error), unsaid) in lines.others {
            let machine = machine.as_ref().map(tracing::field::display);
            tracing::warn!(machine, error, unsaid, "more data requests were refused");
        }
        if let Some(unsaid_before) = lines.this {
            let machine = machine.map(tracing::field::display);
            tracing::warn!(machine, ?error, unsaid_before, "data request refused");
        }
    }

    fn count(&self, machine: Option<&MachineId>, why: String, now: Time) -> Lines {
        // Nothing panics while it is locked.
        let mut table = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut of = (machine.cloned(), why);
        if table.said.len() >= MOST && !table.said.contains_key(&of) {
            of.0 = None;
        }
        let this = match table.said.get_mut(&of) {
            Some(said) if !is_due(said.last_line, now) => {
                said.unsaid = said.unsaid.saturating_add(1);
                None
            }
            Some(said) => Some(said.unsaid),
            None => Some(0),
        };
        if this.is_some() {
            table.said.insert(of, Said::now(now));
        }
        let others = table.forget(now);
        Lines { this, others }
    }
}

impl Said {
    fn now(last_line: Time) -> Self {
        let unsaid = 0;
        Self { last_line, unsaid }
    }
}

impl Table {
    /// Whoever was refused once and not again is forgotten, so a machine that is gone does not stay. If some of its
    /// refusals got no line, their number is said before that.
    fn forget(&mut self, now: Time) -> Vec<(Of, u64)> {
        // Once a second is enough, however many come.
        if self.looked.replace(now) == Some(now) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        self.said.retain(|of, said| {
            if !is_due(said.last_line, now) {
                return true;
            }
            let unsaid = said.unsaid;
            *said = Said::now(now);
            if unsaid > 0 {
                lines.push((of.clone(), unsaid));
            }
            unsaid > 0
        });
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::build::{machine, school_time};

    /// The answer for one refusal of this machine, so many seconds after the first one.
    fn count(refusals: &Refusals, name: &str, why: &str, seconds: u64) -> Lines {
        let now = school_time().plus(seconds);
        refusals.count(Some(&machine(name)), why.to_owned(), now)
    }

    fn line(unsaid_before: u64) -> Lines {
        Lines {
            this: Some(unsaid_before),
            others: vec![],
        }
    }

    #[test]
    fn a_flood_gets_a_line_at_once_and_then_one_in_ten_seconds_with_the_rest_counted() {
        let refusals = Refusals::default();
        assert_eq!(count(&refusals, "one", "a", 0), line(0));
        for seconds in 0..10 {
            assert_eq!(count(&refusals, "one", "a", seconds), Lines::default());
        }
        assert_eq!(count(&refusals, "one", "a", 10), line(10));
        assert_eq!(count(&refusals, "one", "a", 19), Lines::default());
    }

    #[test]
    fn a_flood_hides_no_other_reason_and_no_other_machine() {
        let refusals = Refusals::default();
        for _ in 0..1000 {
            count(&refusals, "one", "harmless", 0);
        }
        assert_eq!(count(&refusals, "one", "the one that matters", 0), line(0));
        assert_eq!(count(&refusals, "two", "harmless", 0), line(0));
    }

    #[test]
    fn a_machine_that_is_gone_is_forgotten_and_what_was_not_said_is_said_first() {
        let refusals = Refusals::default();
        for _ in 0..3 {
            count(&refusals, "gone", "a", 0);
        }
        count(&refusals, "quiet", "a", 0);
        let of = (Some(machine("gone")), "a".to_owned());
        let said = Lines {
            this: Some(0),
            others: vec![(of, 2)],
        };
        assert_eq!(count(&refusals, "new", "a", 10), said);
        assert_eq!(refusals.0.lock().unwrap().said.len(), 2, "without `quiet`");
        assert_eq!(count(&refusals, "new", "a", 20), line(0));
        assert_eq!(refusals.0.lock().unwrap().said.len(), 1);
    }

    #[test]
    fn the_table_has_an_end_and_so_has_the_log_when_it_is_full() {
        let refusals = Refusals::default();
        for number in 0..MOST {
            assert_eq!(count(&refusals, &format!("m-{number}"), "a", 0), line(0));
        }
        assert_eq!(count(&refusals, "late", "a", 0), line(0));
        for number in 0..MOST {
            let late = count(&refusals, &format!("late-{number}"), "a", 0);
            assert_eq!(late, Lines::default());
        }
        assert_eq!(count(&refusals, "late", "b", 0), line(0));
        assert_eq!(refusals.0.lock().unwrap().said.len(), MOST + 2);
    }

    #[test]
    fn a_clock_that_went_back_silences_nobody() {
        let refusals = Refusals::default();
        count(&refusals, "one", "a", 5000);
        assert_eq!(count(&refusals, "one", "a", 0), line(0));
        assert_eq!(count(&refusals, "one", "a", 1), Lines::default());
    }
}
