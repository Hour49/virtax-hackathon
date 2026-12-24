//! One program for each ledger. Two of them would each finish or take back what the other one is doing: each
//! start does that with everything that is open in the ledger (spec 01, "After a crash").

use super::WiringError;
use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The ledger is ours until this is dropped or the program ends, however it ends: the operating system holds
/// the lock, so nothing is left to clear up after a crash. A program that we have started does not hold it.
///
/// The lock is on an empty file beside the ledger, which stays there. The ledger itself can't be locked: SQLite
/// would lose its own locks when we close the file.
#[derive(Debug)]
#[must_use = "the lock ends when this is dropped"]
pub struct Alone {
    locked: File,
}

/// A program that is just being started has a copy of our open file for a moment. Closing ours would not end the
/// lock then.
impl Drop for Alone {
    fn drop(&mut self) {
        // If it can't, the end of the program does it.
        let _ = self.locked.unlock();
    }
}

impl Alone {
    pub fn with(ledger: &Path) -> Result<Self, WiringError> {
        let not_locked = |why: io::Error| WiringError::LedgerNotLocked {
            file: ledger.to_owned(),
            why: why.to_string(),
        };
        let lock = beside(ledger).map_err(not_locked)?;
        let file = File::create(&lock).map_err(not_locked)?;
        match file.try_lock() {
            Ok(()) => Ok(Self { locked: file }),
            Err(TryLockError::WouldBlock) => Err(WiringError::LedgerInUse {
                file: ledger.to_owned(),
                lock,
            }),
            Err(TryLockError::Error(why)) => Err(not_locked(why)),
        }
    }
}

/// The same for every way to write the name of the ledger, also through a symbolic link. A hard link is another
/// name that nobody can tell from the first one, so it gets another lock. Before the first start there is
/// no ledger yet, only its folder.
fn beside(ledger: &Path) -> io::Result<PathBuf> {
    let real = match fs::canonicalize(ledger) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let folder = ledger.parent().filter(|one| !one.as_os_str().is_empty());
            let folder = fs::canonicalize(folder.unwrap_or(Path::new(".")))?;
            folder.join(ledger.file_name().ok_or(ErrorKind::InvalidInput)?)
        }
        real => real?,
    };
    let mut name = OsString::from(real);
    name.push(".in-use");
    Ok(name.into())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::fs::symlink;
    use std::process::{Command, Stdio};

    /// Empty, and of this run only.
    fn folder(name: &str) -> PathBuf {
        let folder = format!("yours-alone-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        fs::create_dir(&folder).unwrap();
        folder
    }

    fn in_use(ledger: &Path, lock: &Path) -> WiringError {
        WiringError::LedgerInUse {
            file: ledger.to_owned(),
            lock: lock.to_owned(),
        }
    }

    #[test]
    fn the_second_one_is_refused_until_the_first_one_is_dropped() {
        let folder = folder("second");
        let (ledger, other) = (folder.join("ledger.sqlite"), folder.join("other.sqlite"));
        // The first start: there is no ledger yet.
        let first = Alone::with(&ledger).unwrap();
        let error = Alone::with(&ledger).unwrap_err();
        let lock = fs::canonicalize(&folder).unwrap();
        let lock = lock.join("ledger.sqlite.in-use");
        assert_eq!(error, in_use(&ledger, &lock));
        // Another ledger in the same folder is free.
        drop(Alone::with(&other).unwrap());

        // The ledger is there now, and it is the same one by every name.
        fs::write(&ledger, "").unwrap();
        let link = folder.join("link.sqlite");
        symlink(&ledger, &link).unwrap();
        let long = folder.join(".").join("ledger.sqlite");
        for name in [&ledger, &link, &long] {
            assert_eq!(Alone::with(name).unwrap_err(), in_use(name, &lock));
        }

        drop(first);
        drop(Alone::with(&link).unwrap());
        fs::remove_dir_all(folder).unwrap();
    }

    /// As while a program is being started: it has a copy of our open file until its own program runs.
    #[test]
    fn a_copy_of_the_open_file_does_not_keep_it() {
        let folder = folder("copy");
        let ledger = folder.join("ledger.sqlite");
        let first = Alone::with(&ledger).unwrap();
        let copy = first.locked.try_clone().unwrap();
        drop(first);
        drop(Alone::with(&ledger).unwrap());
        drop(copy);
        fs::remove_dir_all(folder).unwrap();
    }

    /// `claude -p` goes on for a while when `control` is killed, and the next `control` must not wait for it.
    #[test]
    fn a_program_that_we_have_started_does_not_hold_it() {
        let folder = folder("started");
        let ledger = folder.join("ledger.sqlite");
        let ours = Alone::with(&ledger).unwrap();
        // It ends when nobody writes to it any more.
        let mut started = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // `spawn` can come back before the system has closed our files in the new program (Linux 6.12 does). When
        // it answers, that is over.
        let mut answer = [0];
        started.stdin.as_mut().unwrap().write_all(b"x").unwrap();
        started
            .stdout
            .as_mut()
            .unwrap()
            .read_exact(&mut answer)
            .unwrap();
        let has_it = |process: u32| {
            let open = fs::read_dir(format!("/proc/{process}/fd")).unwrap();
            let mut files = open.filter_map(|one| fs::read_link(one.ok()?.path()).ok());
            files.any(|file| file == beside(&ledger).unwrap())
        };
        assert!(has_it(std::process::id()), "we look for the wrong file");
        assert!(!has_it(started.id()));
        drop(started.stdin.take());
        started.wait().unwrap();
        drop(ours);
        fs::remove_dir_all(folder).unwrap();
    }

    /// Nobody should look for another program then.
    #[test]
    fn a_folder_that_is_not_there_is_not_called_in_use() {
        let folder = folder("missing");
        let ledger = folder.join("nowhere").join("ledger.sqlite");
        let error = Alone::with(&ledger).unwrap_err();
        assert!(
            matches!(&error, WiringError::LedgerNotLocked { file, .. } if *file == ledger),
            "{error:?}"
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
