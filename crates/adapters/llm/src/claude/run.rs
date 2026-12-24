//! One run: its folder, its process group, and what came out. However a run ends, also when nobody waits for
//! it any more, its whole group is killed and its folder removed.

#[cfg(test)]
mod tests;

use super::ends::Ended;
use crate::OpenError;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::runtime::Handle;
use tokio::signal::unix::{SignalKind, signal};
use tracing::warn;

pub(super) const INSTRUCTIONS: &str = "instructions";
pub(super) const WORK: &str = "work";
pub(super) const HOME: &str = "home";
pub(super) const TEMPORARY: &str = "tmp";
const NAME: &str = "ask-";
/// In bytes. A real answer is far smaller.
const MAX_OUTPUT: usize = 4 << 20;
/// In bytes. Enough to see that it doesn't know one of our words.
const MAX_NOISE: usize = 1_000;
/// A killed process can still be writing for a moment, and then its folder can't be removed yet.
const TRIES: u32 = 50;
const PAUSE: Duration = Duration::from_millis(20);

/// The real path of `scratch`, without the folders that a crash left there.
pub(super) fn open(scratch: &Path) -> Result<PathBuf, OpenError> {
    let cleared = scratch.canonicalize().and_then(|real| {
        for entry in fs::read_dir(&real)? {
            let entry = entry?;
            // A link has a type of its own, so nothing outside is reached through one.
            if is_ours(entry.file_name().as_encoded_bytes()) && entry.file_type()?.is_dir() {
                gone(fs::remove_dir_all(entry.path()))?;
            }
        }
        Ok(real)
    });
    cleared.map_err(|error| OpenError::Scratch {
        path: scratch.to_owned(),
        why: error.to_string(),
    })
}

fn is_ours(name: &[u8]) -> bool {
    let number = name.strip_prefix(NAME.as_bytes()).unwrap_or_default();
    !number.is_empty() && number.iter().all(u8::is_ascii_digit)
}

/// What is already gone is removed too.
fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

/// The folder of one run. It goes away with this.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub fn new(scratch: &Path, instructions: &str) -> io::Result<Self> {
        // For the whole program: an old run may still be removing its folder when a new client opens.
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = scratch.join(format!("{NAME}{number}"));
        DirBuilder::new().mode(0o700).create(&path)?;
        let folder = Self(path);
        for name in [WORK, HOME, TEMPORARY] {
            fs::create_dir(folder.0.join(name))?;
        }
        fs::write(folder.0.join(INSTRUCTIONS), instructions)?;
        Ok(folder)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    async fn remove(self) {
        for _ in 1..TRIES {
            if gone(fs::remove_dir_all(&self.0)).is_ok() {
                return;
            }
            tokio::time::sleep(PAUSE).await;
        }
        if let Err(error) = gone(fs::remove_dir_all(&self.0)) {
            warn!(%error, "the folder of a run of `claude` stays until the next start");
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // The last chance. What stays is removed at the next start.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A process with its group, and the folder that they use.
struct Running(Option<(Child, Folder)>);

impl Running {
    /// Only while nobody has asked for the exit code of the first process: after that, its number can belong
    /// to somebody else.
    fn group(&self) -> Option<Pid> {
        let (child, _) = self.0.as_ref()?;
        Pid::from_raw(child.id()?.try_into().ok()?)
    }

    fn kill(&self) {
        if let Some(group) = self.group() {
            // It fails if nobody is left.
            let _ = kill_process_group(group, Signal::KILL);
        }
    }

    async fn end(mut self) -> io::Result<ExitStatus> {
        self.kill();
        let Some((mut child, folder)) = self.0.take() else {
            return Err(io::Error::other("it has ended already"));
        };
        let status = child.wait().await;
        folder.remove().await;
        status
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.kill();
        let Some((mut child, folder)) = self.0.take() else {
            return;
        };
        // Nobody can wait here. Without a runtime, both go away as well as they can at the end of this.
        if let Ok(runtime) = Handle::try_current() {
            runtime.spawn(async move {
                let _ = child.wait().await;
                folder.remove().await;
            });
        }
    }
}

/// An error means that it was asked nothing.
pub(super) async fn run(mut command: Command, folder: Folder, input: &[u8]) -> io::Result<Ended> {
    // Before the start, so that no end is missed.
    let mut a_child_ends = signal(SignalKind::child())?;
    let mut child = command
        .process_group(0)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let running = Running(Some((child, folder)));
    let (Some(mut stdin), Some(mut stdout), Some(mut stderr)) = pipes else {
        return Err(io::Error::other("it has no pipes"));
    };
    let first = running.group().ok_or(ErrorKind::NotFound)?;

    let feeds = async {
        // This fails if it doesn't read, and then the result says why.
        let _ = stdin.write_all(input).await;
        drop(stdin);
    };
    let listens = async {
        let mut output = Vec::new();
        let most = MAX_OUTPUT as u64 + 1;
        let read = (&mut stdout).take(most).read_to_end(&mut output).await;
        if output.len() > MAX_OUTPUT {
            running.kill();
            return Err(io::Error::other("it said more than 4 MiB"));
        }
        read.map(|_| output)
    };
    let ends = async {
        while is_running(first) && a_child_ends.recv().await.is_some() {}
        // Whoever is left could hold the pipes open for ever.
        running.kill();
    };
    let ((), output, noise, ()) = tokio::join!(feeds, listens, beginning(&mut stderr), ends);
    let status = running.end().await;
    Ok(Ended {
        status,
        output,
        noise,
    })
}

/// Leaves the exit code where it is, so that the number of the group is still ours when we kill the rest.
fn is_running(first: Pid) -> bool {
    let only_look = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
    matches!(waitid(WaitId::Pid(first), only_look), Ok(None))
}

/// Reads all of it and keeps only the beginning.
async fn beginning(from: &mut (impl AsyncRead + Unpin)) -> Vec<u8> {
    let mut kept = Vec::new();
    // If this fails, there is less to say about a failure, and nothing else.
    let _ = from.take(MAX_NOISE as u64).read_to_end(&mut kept).await;
    let _ = tokio::io::copy(from, &mut tokio::io::sink()).await;
    kept
}
