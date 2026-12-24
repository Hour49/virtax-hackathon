//! The kept answers: one file each, in `answers/`.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::{process, thread};
use yours_core::ids::Hash;
use yours_core::ports::model::{Reply, Usage};

#[derive(Serialize, Deserialize)]
struct Kept {
    text: String,
    input_tokens: u64,
    output_tokens: u64,
}

pub(crate) struct Answers {
    folder: PathBuf,
}

impl Answers {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.join("answers"),
        }
    }

    /// `None` if there is no such file. One that can't be read is an error.
    pub fn find(&self, name: &Hash) -> io::Result<Option<Reply>> {
        let file = match fs::read(self.file(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let kept: Kept = serde_json::from_slice(&file)?;
        let usage = Usage {
            input_tokens: kept.input_tokens,
            output_tokens: kept.output_tokens,
            cost_micro_dollars: 0,
        };
        let text = kept.text;
        Ok(Some(Reply { text, usage }))
    }

    pub fn keep(&self, name: &Hash, reply: &Reply) -> io::Result<()> {
        let kept = serde_json::to_vec(&Kept {
            text: reply.text.clone(),
            input_tokens: reply.usage.input_tokens,
            output_tokens: reply.usage.output_tokens,
        })?;
        // Not the folder around it: if that one is missing, the path is wrong.
        match fs::create_dir(&self.folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        // Half a file must never have the right name. Two can keep the same answer at the same
        // moment, so each writes a file of its own.
        let (process, thread) = (process::id(), thread::current().id());
        let part = self.folder.join(format!("{name}.{process}.{thread:?}"));
        let done = write(&part, &kept).and_then(|()| fs::rename(&part, self.file(name)));
        if done.is_err() {
            let _ = fs::remove_file(&part);
        }
        done
    }

    fn file(&self, name: &Hash) -> PathBuf {
        self.folder.join(format!("{name}.json"))
    }
}

/// The file is on the disk when this returns.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
