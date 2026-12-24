//! Files and commands in a machine. All of it happens inside the guest, so a hostile one can only
//! fool us about itself: what it says is a claim, and none of it goes into an error.

use crate::error::{after_a_change, inside, not_now, refused, unknown};
use crate::{Virtax, within};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_stream::StreamExt;
use virtax::{Bytes, Ended, Entry, EntryType, Error, Exec, Fs, Missing, Read, Typed, Written};
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{CommandResult, Limits, Workspace};
use yours_core::ports::platform::{Phase, PlatformError};

/// The folders that `FilePath` allows.
const FOLDERS: [&str; 3] = ["pages", "lib", "public"];

/// A small app has a few dozen files. These limits keep a hostile one out of our memory.
const MOST_ENTRIES: usize = 1000;
const MOST_BYTES: u64 = 16 << 20;

/// In seconds.
const DAY: u64 = 86_400;

fn seconds(time: Option<SystemTime>) -> u64 {
    let time = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    time.map_or(0, |time| time.as_secs())
}

/// A time after `newest` and after every one that this gave before. `newest` is what a guest says,
/// and all machines share `last`. So it counts only up to a day from now, or one guest could push
/// the time so far that no other machine takes it.
fn next_time(last: &AtomicU64, newest: u64, now: u64) -> u64 {
    last.fetch_max(newest.min(now + DAY), Ordering::Relaxed);
    last.fetch_add(1, Ordering::Relaxed) + 1
}

/// What a command wrote, up to the limit. It is read to its end, because only then do we know how
/// the command ended.
struct Output {
    kept: Vec<u8>,
    most: usize,
    truncated: bool,
}

impl Output {
    fn add(&mut self, bytes: &[u8]) {
        let room = self.most - self.kept.len();
        self.truncated |= bytes.len() > room;
        self.kept.extend(bytes.iter().take(room));
    }
}

impl Virtax {
    /// Refuses a machine that is not ours, and one that does not run.
    pub(crate) async fn running(&self, machine: &MachineId) -> Result<(), PlatformError> {
        match self.stand(machine).await?.phase()? {
            Phase::Running => Ok(()),
            Phase::Moving | Phase::Asleep | Phase::Stopped | Phase::Failed => {
                Err(not_now("the machine does not run"))
            }
        }
    }

    fn files(&self, machine: &MachineId) -> Fs {
        self.client.machine(machine.as_str()).fs()
    }

    fn in_app(&self, path: &str) -> String {
        format!("{}/{path}", self.app.folder)
    }

    /// What is at this path of the app, or `None`. A link on the way there could lead out of the
    /// app's folder, so it is refused.
    async fn without_links(&self, files: &Fs, path: &str) -> Result<Option<Entry>, PlatformError> {
        let ends = path.match_indices('/').map(|(end, _)| end);
        let mut found = None;
        for end in ends.chain([path.len()]) {
            let part = path.get(..end).unwrap_or(path);
            let entry = match files.stat(self.in_app(part)).await {
                Ok(entry) => entry,
                Err(Error::Missing(Missing::NotFound { .. })) => return Ok(None),
                Err(error) => return Err(inside(error)),
            };
            let expected = if end == path.len() {
                matches!(entry.r#type, EntryType::File | EntryType::Directory)
            } else {
                entry.r#type == EntryType::Directory
            };
            if !expected {
                return Err(refused(format!("a {} is in the way", entry.r#type)));
            }
            found = Some(entry);
        }
        Ok(found)
    }

    /// Nothing is left out: a file that we cannot name, or a link, fails the whole answer.
    async fn read_app(&self, machine: &MachineId) -> Result<Vec<SourceFile>, PlatformError> {
        self.running(machine).await?;
        let files = self.files(machine);
        let mut folders = Vec::new();
        for folder in FOLDERS {
            let entry = self.without_links(&files, folder).await?;
            if entry.is_none_or(|entry| entry.r#type != EntryType::Directory) {
                return Err(refused(format!("the app has no folder {folder}")));
            }
            folders.push(folder.to_owned());
        }
        let (mut all, mut entries, mut room) = (Vec::new(), 0, MOST_BYTES);
        while let Some(folder) = folders.pop() {
            let mut list = files.list(self.in_app(&folder)).await.map_err(inside)?;
            while let Some(entry) = list.next().await {
                let entry = entry.map_err(inside)?;
                entries += 1;
                if entries > MOST_ENTRIES {
                    return Err(refused("the app has too many files"));
                }
                let name = String::from_utf8_lossy(&entry.name);
                let path = format!("{folder}/{name}");
                if entry.r#type == EntryType::Directory {
                    folders.push(path);
                    continue;
                }
                let named = FilePath::new(path.clone()).ok();
                let named = named.filter(|_| entry.r#type == EntryType::File);
                let path =
                    named.ok_or_else(|| refused("the app has a link or a strange file name"))?;
                let content = self.read_file(&files, &path, &mut room).await?;
                all.push(SourceFile { path, content });
            }
        }
        all.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(all)
    }

    async fn read_file(
        &self,
        files: &Fs,
        path: &FilePath,
        room: &mut u64,
    ) -> Result<Vec<u8>, PlatformError> {
        let read = files.read(self.in_app(path.as_str()), None, None).await;
        let mut read = read.map_err(inside)?;
        let mut content = Vec::new();
        while let Some(part) = read.next().await {
            match part.map_err(inside)? {
                Read::Chunk(bytes) => {
                    let left = room.checked_sub(bytes.len() as u64);
                    *room = left.ok_or_else(|| refused("the app is too large"))?;
                    content.extend(bytes);
                }
                Read::End { sent } if sent.whole() == content.len() as u128 => return Ok(content),
                Read::End { .. } => break,
                Read::Entry(_) | _ => {}
            }
        }
        Err(unknown("a file was cut off"))
    }

    async fn write_app(
        &self,
        machine: &MachineId,
        changes: &[SourceFile],
    ) -> Result<(), PlatformError> {
        self.running(machine).await?;
        let files = self.files(machine);
        let mut newest = 0;
        for file in changes {
            let old = self.without_links(&files, file.path.as_str()).await?;
            newest = newest.max(seconds(old.and_then(|old| old.modified)));
        }
        let mut changed = false;
        for file in changes {
            let size = Some(Bytes::new(file.content.len() as u64));
            let content = tokio_stream::once(file.content.clone());
            let path = self.in_app(file.path.as_str());
            match files.write(path, content, None, size).await {
                Ok(written) => newest = newest.max(seconds(written.modified)),
                Err(error) if changed => return Err(after_a_change(inside(error))),
                Err(error) => return Err(inside(error)),
            }
            changed = true;
        }
        if changed {
            let dated = self.give_new_time(machine, changes, newest).await;
            dated.map_err(after_a_change)?;
        }
        Ok(())
    }

    /// PHP keeps a file in its memory as long as the file has the same time, in whole seconds. So
    /// every write gets a time that no file here had before, also twice within one second.
    async fn give_new_time(
        &self,
        machine: &MachineId,
        changes: &[SourceFile],
        newest: u64,
    ) -> Result<(), PlatformError> {
        let time = next_time(&self.file_time, newest, seconds(Some(SystemTime::now())));
        let paths = changes.iter().map(|file| self.in_app(file.path.as_str()));
        let command = ["touch".to_owned(), "-d".to_owned(), format!("@{time}")];
        let command: Vec<_> = command.into_iter().chain(paths).collect();
        let limits = Limits {
            time: self.short,
            bytes: 1000,
        };
        let done = self.command(machine, &command, limits).await?;
        if done.exit_code == 0 {
            return Ok(());
        }
        let code = done.exit_code;
        Err(refused(format!(
            "the files keep their old time: touch ended with {code}"
        )))
    }

    async fn remove_file(&self, machine: &MachineId, path: &FilePath) -> Result<(), PlatformError> {
        self.running(machine).await?;
        let files = self.files(machine);
        if self.without_links(&files, path.as_str()).await?.is_none() {
            return Ok(());
        }
        match files.remove(self.in_app(path.as_str()), false).await {
            Ok(_) | Err(Error::Missing(Missing::NotFound { .. })) => Ok(()),
            Err(error) => Err(inside(error)),
        }
    }

    /// In the app's folder. virtax ends the program when we stop listening.
    async fn command(
        &self,
        machine: &MachineId,
        command: &[String],
        limits: Limits,
    ) -> Result<CommandResult, PlatformError> {
        // In case virtax does not see that we stopped listening.
        let latest = Duration::from_secs(limits.time.as_secs().saturating_add(5));
        let exec = Exec::new(command).cwd(&self.app.folder).timeout(latest);
        let machine = self.client.machine(machine.as_str());
        let started = machine.exec(exec, tokio_stream::once(Typed::End)).await;
        let mut written = started.map_err(inside)?;
        let mut output = Output {
            kept: Vec::new(),
            most: limits.bytes,
            truncated: false,
        };
        while let Some(part) = written.next().await {
            let part = part.map_err(inside).map_err(after_a_change)?;
            match part {
                Written::Output(bytes) | Written::Errors(bytes) => output.add(&bytes),
                Written::Exited(ended) => {
                    return Ok(CommandResult {
                        exit_code: match ended {
                            Ended::Code(code) => code,
                            // A signal ended it, so it has no code of its own.
                            Ended::Signal(_) => -1,
                        },
                        output: output.kept,
                        truncated: output.truncated,
                    });
                }
                Written::Taken | _ => return Err(unknown("somebody else took the command over")),
            }
        }
        Err(unknown("the command did not say how it ended"))
    }
}

impl Workspace for Virtax {
    fn read_all<'a>(
        &'a self,
        machine: &'a MachineId,
    ) -> Answer<'a, Vec<SourceFile>, PlatformError> {
        Box::pin(within(self.long, self.read_app(machine)))
    }

    fn write<'a>(
        &'a self,
        machine: &'a MachineId,
        files: &'a [SourceFile],
    ) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.long, self.write_app(machine, files)))
    }

    fn remove<'a>(
        &'a self,
        machine: &'a MachineId,
        file: &'a FilePath,
    ) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.short, self.remove_file(machine, file)))
    }

    fn run<'a>(
        &'a self,
        machine: &'a MachineId,
        command: &'a [String],
        limits: Limits,
    ) -> Answer<'a, CommandResult, PlatformError> {
        Box::pin(within(limits.time, async move {
            if command.is_empty() {
                return Err(refused("the command is empty"));
            }
            self.running(machine).await?;
            self.command(machine, command, limits).await
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_time_is_always_new() {
        let last = AtomicU64::new(0);
        let now = 1_000_000;
        assert_eq!(next_time(&last, now, now), now + 1);
        assert_eq!(next_time(&last, now, now), now + 2);
        assert_eq!(next_time(&last, now + 9, now), now + 10);
    }

    #[test]
    fn one_guest_cannot_spoil_the_file_time_of_the_others() {
        let last = AtomicU64::new(0);
        let now = 1_000_000;
        next_time(&last, u64::MAX, now);
        assert_eq!(next_time(&last, now, now), now + DAY + 2);
    }

    #[test]
    fn output_is_kept_up_to_the_limit() {
        let mut output = Output {
            kept: Vec::new(),
            most: 5,
            truncated: false,
        };
        output.add(b"abc");
        output.add(b"de");
        assert_eq!(
            (output.kept.as_slice(), output.truncated),
            (&b"abcde"[..], false)
        );
        output.add(b"f");
        assert_eq!(
            (output.kept.as_slice(), output.truncated),
            (&b"abcde"[..], true)
        );
    }
}
