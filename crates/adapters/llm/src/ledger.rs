//! What is spent, in `spent.jsonl`. A question writes one line before it is asked, with the most it
//! can cost, and one when its cost is known. A crash in between can only make the amount too high.
//!
//! Edit the file only while no client runs. The lock belongs to the open file and not to its name, so
//! an editor or `mv` can put another one there. Before each line the client compares the length of the
//! file with that name, and stops if it is another one. A new file of the same length is noticed one
//! call later, and that call is missing in it.

#[cfg(test)]
mod tests;

use crate::{OpenError, refused};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use tracing::error;
use yours_core::ids::Hash;
use yours_core::ports::model::{ModelError, Question, Usage};

/// A person writes this line, once.
#[derive(Deserialize)]
struct First {
    spent_before_micro_dollars: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Line {
    Reserved {
        /// Counts from 1, without a gap.
        call: u64,
        reserved: u64,
        question: Hash,
        prompt: String,
        prompt_version: u32,
        try_number: u8,
        model: String,
    },
    Cost {
        call: u64,
        cost: u64,
        input_tokens: u64,
        output_tokens: u64,
        request_id: Option<String>,
    },
}

/// A program that we start has copies of our open files for a moment, and the lock would last until the
/// last copy is closed. So we give it back ourselves.
struct Locked(File);

impl Drop for Locked {
    fn drop(&mut self) {
        // If this fails, the lock ends with the last copy of the file.
        let _ = self.0.unlock();
    }
}

pub(crate) struct Ledger {
    /// It stays locked while it is open, so no other process spends from it. After `stop` this is the
    /// reason, and nothing is paid.
    file: Result<Locked, String>,
    path: PathBuf,
    /// Of the file, with all that we wrote.
    length: u64,
    cap: u64,
    /// With the whole amount of every call that has no cost yet.
    spent: u64,
    calls: u64,
}

/// A call whose amount is on the disk. `settle` takes it away, so it gets only one cost.
pub(crate) struct Reserved {
    number: u64,
    amount: u64,
}

fn unusable(error: io::Error) -> OpenError {
    let why = format!("the ledger can't be used: {error}");
    OpenError::Io { why }
}

fn not_locked(error: TryLockError) -> OpenError {
    match error {
        TryLockError::WouldBlock => OpenError::InUse,
        TryLockError::Error(error) => unusable(error),
    }
}

impl Ledger {
    pub fn open(folder: &Path, cap: u64) -> Result<Self, OpenError> {
        let path = std::path::absolute(folder.join("spent.jsonl")).map_err(unusable)?;
        let file = match OpenOptions::new().read(true).write(true).open(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(OpenError::NoLedger { path });
            }
            file => file.map_err(unusable)?,
        };
        file.try_lock().map_err(not_locked)?;
        let mut file = Locked(file);
        let mut lines = Vec::new();
        file.0.read_to_end(&mut lines).map_err(unusable)?;
        // A crash can cut the last line. Half a line is removed: its request never went out, or its
        // reservation stands. A whole one that only misses its line break stays, because an editor can
        // have taken that. Too much may count, too little may not.
        let end = lines.iter().rposition(|byte| *byte == b'\n');
        let end = end.map_or(0, |end| end + 1);
        let last = lines.get(end..).unwrap_or_default();
        let is_whole = serde_json::from_slice::<Line>(last).is_ok();
        match is_whole {
            true => lines.push(b'\n'),
            false => lines.truncate(end),
        }
        let (spent, calls) = add_up(&lines)?;
        let length = lines.len() as u64;
        let mended = match is_whole {
            true => file.0.write_all(b"\n"),
            false => file.0.set_len(length),
        };
        mended.map_err(unusable)?;
        file.0.seek(SeekFrom::End(0)).map_err(unusable)?;
        Ok(Self {
            file: Ok(file),
            path,
            length,
            cap,
            spent,
            calls,
        })
    }

    pub fn spent(&self) -> u64 {
        self.spent
    }

    /// Checks the cap and writes the amount down. Both need the ledger for themselves (`&mut`), so
    /// many questions together can't go over the cap.
    pub fn reserve(
        &mut self,
        amount: u64,
        name: &Hash,
        question: &Question,
    ) -> Result<Reserved, ModelError> {
        let spent = self.spent.checked_add(amount);
        let spent = spent
            .filter(|spent| *spent <= self.cap)
            .ok_or(ModelError::CapReached)?;
        let number = self.calls + 1;
        self.write(&Line::Reserved {
            call: number,
            reserved: amount,
            question: name.clone(),
            prompt: question.prompt.clone(),
            prompt_version: question.prompt_version,
            try_number: question.try_number,
            model: question.model.clone(),
        })?;
        (self.spent, self.calls) = (spent, number);
        Ok(Reserved { number, amount })
    }

    /// Writes down what a call cost. If that fails, all that was reserved still counts.
    pub fn settle(&mut self, call: Reserved, usage: Usage, request_id: Option<String>) {
        let cost = usage.cost_micro_dollars;
        let line = Line::Cost {
            call: call.number,
            cost,
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            request_id,
        };
        if self.write(&line).is_ok() {
            self.spent = (self.spent - call.amount).saturating_add(cost);
        }
    }

    /// The line is on the disk when this returns.
    fn write(&mut self, line: &Line) -> Result<(), ModelError> {
        let file = self.file.as_mut().map_err(|why| refused(why.clone()))?;
        match append(&mut file.0, &self.path, self.length, line) {
            Ok(length) => {
                self.length = length;
                Ok(())
            }
            Err(error) => Err(self.stop(&format!("the ledger can't be written: {error}"))),
        }
    }

    /// From now on nothing is paid. Returns what each later question gets.
    pub fn stop(&mut self, why: &str) -> ModelError {
        let why = format!("{why}. Nothing is paid until a restart");
        error!("{why}");
        self.file = Err(why.clone());
        refused(why)
    }
}

/// The new length of the file.
fn append(file: &mut File, path: &Path, length: u64, line: &Line) -> io::Result<u64> {
    if fs::metadata(path)?.len() != length {
        return Err(io::Error::other("somebody else changed it"));
    }
    let mut line = serde_json::to_vec(line)?;
    line.push(b'\n');
    file.write_all(&line)?;
    file.sync_all()?;
    Ok(length + line.len() as u64)
}

/// What is spent, and how many calls there are.
fn add_up(lines: &[u8]) -> Result<(u64, u64), OpenError> {
    let damaged = |line| OpenError::Damaged { line };
    let mut lines = (1..).zip(lines.split_inclusive(|byte| *byte == b'\n'));
    let (_, first) = lines.next().ok_or(damaged(1))?;
    let first: First = serde_json::from_slice(first).map_err(|_| damaged(1))?;
    let mut spent = first.spent_before_micro_dollars;
    let mut calls = 0;
    // The calls without a cost.
    let mut open = BTreeMap::new();
    for (number, line) in lines {
        match serde_json::from_slice(line).map_err(|_| damaged(number))? {
            Line::Reserved { call, reserved, .. } => {
                if call != calls + 1 {
                    return Err(damaged(number));
                }
                calls = call;
                open.insert(call, reserved);
            }
            Line::Cost { call, cost, .. } => {
                open.remove(&call).ok_or(damaged(number))?;
                spent = spent.saturating_add(cost);
            }
        }
    }
    let spent = open.into_values().fold(spent, u64::saturating_add);
    Ok((spent, calls))
}
