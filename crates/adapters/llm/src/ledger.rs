//! What is spent, in `spent.jsonl`. A question writes one line before it is asked, with the most it
//! can cost, and one when its cost is known. A crash in between can only make the amount too high.

#[cfg(test)]
mod tests;

use crate::{OpenError, refused};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;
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

pub(crate) struct Ledger {
    /// It stays locked while it is open, so no other process spends from it. After a line that can't
    /// be written this is the reason: nobody knows what is in the file then, so nothing is paid.
    file: Result<File, String>,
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
        let mut file = match OpenOptions::new().read(true).write(true).open(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(OpenError::NoLedger { path });
            }
            file => file.map_err(unusable)?,
        };
        file.try_lock().map_err(not_locked)?;
        let mut lines = Vec::new();
        file.read_to_end(&mut lines).map_err(unusable)?;
        // A crash cut what comes after the last line break. The request of that line never went out,
        // or its reservation stands.
        let end = lines.iter().rposition(|byte| *byte == b'\n');
        lines.truncate(end.map_or(0, |end| end + 1));
        let (spent, calls) = add_up(&lines)?;
        file.set_len(lines.len() as u64).map_err(unusable)?;
        file.seek(SeekFrom::End(0)).map_err(unusable)?;
        Ok(Self {
            file: Ok(file),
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
        append(file, line).map_err(|error| {
            let why =
                format!("the ledger can't be written, so nothing is paid until a restart: {error}");
            self.file = Err(why.clone());
            error!("{why}");
            refused(why)
        })
    }
}

fn append(file: &mut File, line: &Line) -> io::Result<()> {
    let mut line = serde_json::to_vec(line)?;
    line.push(b'\n');
    file.write_all(&line)?;
    file.sync_all()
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
