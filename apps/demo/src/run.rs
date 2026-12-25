//! Which start of the demo made something, and whether its program has ended.

use std::fmt;
use std::io::{self, ErrorKind};
use std::path::Path;

#[cfg(test)]
mod hidden;

const PROC: &str = "/proc";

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
        let process = std::process::id();
        let now = Process::read(&stat(Path::new(PROC), process).ok()?)?;
        Some(Self {
            process,
            started: now.started,
        })
    }

    /// The other way round than `Display`. `None`: not a label of ours.
    pub fn read(label: &str) -> Option<Self> {
        let (process, started) = label.split_once('-')?;
        let run = Self {
            process: process.parse().ok()?,
            started: started.parse().ok()?,
        };
        // Rust reads "+1" and "007" as numbers too, and we never write them.
        (run.to_string() == label).then_some(run)
    }

    /// When we can't find out, it is not over, so nobody removes its things.
    pub fn is_over(&self) -> bool {
        self.is_over_in(Path::new(PROC))
    }

    /// The same for any folder that looks like `/proc`.
    fn is_over_in(&self, proc: &Path) -> bool {
        match stat(proc, self.process) {
            Ok(text) => {
                Process::read(&text).is_some_and(|now| now.has_ended || now.started != self.started)
            }
            // `/proc` can hide the processes of other people. Then it hides the first one too.
            Err(error) => error.kind() == ErrorKind::NotFound && proc.join("1").exists(),
        }
    }
}

impl fmt::Display for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.process, self.started)
    }
}

fn stat(proc: &Path, process: u32) -> io::Result<String> {
    std::fs::read_to_string(proc.join(process.to_string()).join("stat"))
}

struct Process {
    /// It is there only until its parent asks how it ended.
    has_ended: bool,
    started: u64,
}

impl Process {
    /// The name of the program is the second field, in brackets, and can have spaces and brackets of its own.
    fn read(stat: &str) -> Option<Self> {
        let (_, fields) = stat.rsplit_once(") ")?;
        let mut fields = fields.split(' ');
        let state = fields.next()?;
        Some(Self {
            has_ended: matches!(state, "Z" | "X"),
            // Field 22. The state was field 3.
            started: fields.nth(18)?.parse().ok()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_only_waits_for_its_parent_has_ended() {
        let stat = |state| {
            format!("7 (a) b (c)) {state} 1 7 7 0 -1 4194304 0 0 0 0 0 0 0 0 20 0 1 0 4711 0 0")
        };
        for (state, has_ended) in [("S", false), ("R", false), ("Z", true), ("X", true)] {
            let process = Process::read(&stat(state)).unwrap();
            assert_eq!(process.has_ended, has_ended, "{state}");
            assert_eq!(process.started, 4711);
        }
        assert!(Process::read("7 (a) S 1").is_none());
    }
}
