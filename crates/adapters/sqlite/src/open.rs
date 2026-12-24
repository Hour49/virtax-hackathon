//! Opening the file. A file that is not ours, not whole or of another format is left as it is.

use crate::OpenError;
use rusqlite::{Connection, ErrorCode, MAIN_DB, OpenFlags, ffi};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

const FORMAT: u32 = 1;
const SCHEMA: &str = include_str!("schema.sql");
/// How long a call waits for another process that is writing.
const BUSY: Duration = Duration::from_secs(5);

fn damaged(why: impl ToString) -> OpenError {
    OpenError::Damaged {
        why: why.to_string(),
    }
}

fn io(error: std::io::Error) -> OpenError {
    let why = error.to_string();
    if matches!(
        error.kind(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
    ) {
        OpenError::ReadOnly { why }
    } else {
        OpenError::Io { why }
    }
}

fn sql(error: rusqlite::Error) -> OpenError {
    let why = error.to_string();
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => OpenError::Damaged { why },
        Some(ErrorCode::ReadOnly) => OpenError::ReadOnly { why },
        _ => OpenError::Io { why },
    }
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    name.into()
}

/// A file for this attempt only: two attempts at once must not share one.
fn own_file(path: &Path, what: &str) -> Result<PathBuf, OpenError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let own = beside(path, &format!(".{what}-{}-{number}", std::process::id()));
    // Left by a crash of a process that had our number.
    remove(&own)?;
    Ok(own)
}

/// Removes a file of ours and its journal.
fn remove(own: &Path) -> Result<(), OpenError> {
    for file in [own, &beside(own, "-journal")] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(io(error)),
            Ok(()) | Err(_) => {}
        }
    }
    Ok(())
}

pub fn open(path: &Path) -> Result<Connection, OpenError> {
    // Closing a file ends all locks that this process holds on it, so while one opening reads the
    // file without SQLite (`look_at_copy`), no other one may be in the middle of its recovery.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    match fs::metadata(path) {
        Ok(file) if file.len() == 0 => return Err(damaged("the file is empty")),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => create(path)?,
        Err(error) => return Err(io(error)),
    }
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    look(path)?;
    let connection = connect(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    check(&connection)?;
    if connection.is_readonly(MAIN_DB).map_err(sql)? {
        return Err(OpenError::ReadOnly {
            why: "we may not write to the file".to_owned(),
        });
    }
    make_durable(&connection)?;
    Ok(connection)
}

fn connect(path: &Path, mode: OpenFlags) -> Result<Connection, OpenError> {
    let flags = mode | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).map_err(sql)?;
    connection.busy_timeout(BUSY).map_err(sql)?;
    Ok(connection)
}

/// Checks the file and changes nothing, neither in it nor beside it. A connection that may write
/// would first undo an interrupted write, also in a file that we then refuse.
fn look(path: &Path) -> Result<(), OpenError> {
    refuse_wal(path)?;
    let reader = connect(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let first = reader.pragma_query_value(None, "schema_version", |row| row.get::<_, i64>(0));
    match first {
        // A reader does not undo it, but says that there is one.
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.extended_code.get() == ffi::SQLITE_READONLY_ROLLBACK =>
        {
            look_at_copy(path)
        }
        // `check` finds out what is wrong.
        Ok(_) | Err(_) => check(&reader),
    }
}

/// The ledger never uses a write-ahead log. Even a reader of such a file would make files beside it.
/// Without locks there is no shared memory, and SQLite refuses the file before that.
fn refuse_wal(path: &Path) -> Result<(), OpenError> {
    let mut uri = "file:".to_owned();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/._-".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri.push_str("?mode=ro&nolock=1");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    let peek = Connection::open_with_flags(uri, flags).map_err(sql)?;
    let first = peek.pragma_query_value(None, "schema_version", |row| row.get::<_, i64>(0));
    match first {
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::CannotOpen) => Err(damaged(
            "it has a write-ahead log, which the ledger never has",
        )),
        Ok(_) | Err(_) => Ok(()),
    }
}

/// Undoes the interrupted write in a copy, and checks that. Nobody is writing: SQLite calls a
/// journal left over only if no process holds the lock for writing.
fn look_at_copy(path: &Path) -> Result<(), OpenError> {
    let copy = own_file(path, "check")?;
    let copied = fs::copy(path, &copy)
        .and_then(|_| fs::copy(beside(path, "-journal"), beside(&copy, "-journal")));
    let looked = match copied {
        Ok(_) => connect(&copy, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .and_then(|connection| check(&connection)),
        // Another process has undone the write meanwhile. `open` still checks the file itself.
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io(error)),
    };
    let removed = remove(&copy);
    looked.and(removed)
}

fn check(connection: &Connection) -> Result<(), OpenError> {
    // First of all: the header of a half-written file reads as format 0.
    let answer = connection.pragma_query_value(None, "integrity_check", |row| row.get(0));
    let answer: String = answer.map_err(sql)?;
    if answer != "ok" {
        return Err(damaged(answer));
    }
    let version = connection.pragma_query_value(None, "user_version", |row| row.get(0));
    let (found, supported) = (version.map_err(sql)?, FORMAT);
    if found < supported {
        return Err(OpenError::OldFormat { found, supported });
    }
    if found > supported {
        return Err(OpenError::NewerFormat { found, supported });
    }
    let expected = Connection::open_in_memory().map_err(sql)?;
    expected.execute_batch(SCHEMA).map_err(sql)?;
    if tables(connection)? != tables(&expected)? {
        return Err(damaged("its tables are not those of the ledger"));
    }
    Ok(())
}

fn tables(connection: &Connection) -> Result<Vec<(String, Option<String>)>, OpenError> {
    let select = "SELECT name, sql FROM sqlite_schema ORDER BY name";
    let mut statement = connection.prepare(select).map_err(sql)?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.map_err(sql)?.collect::<Result<_, _>>().map_err(sql)
}

/// A commit ends by deleting the journal. EXTRA is FULL, and also puts that deletion on the disk:
/// after a power cut the journal could otherwise be back and undo a write that we had confirmed.
fn make_durable(connection: &Connection) -> Result<(), OpenError> {
    let set = connection.pragma_update(None, "synchronous", "EXTRA");
    set.map_err(sql)
}

/// The file gets its name only when it is whole. A crash on the way leaves no ledger, and two
/// processes that start together end up with the same one.
fn create(path: &Path) -> Result<(), OpenError> {
    for ending in ["-journal", "-wal"] {
        if beside(path, ending).exists() {
            return Err(damaged(format!("the file is gone, but not its {ending}")));
        }
    }
    let new = own_file(path, "new")?;
    let written = write_new(&new);
    let named = written.and_then(|()| match fs::hard_link(&new, path) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(io(error)),
        Ok(()) | Err(_) => Ok(()),
    });
    let removed = remove(&new);
    named.and(removed)?;
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    let folder = File::open(folder.unwrap_or(Path::new("."))).map_err(io)?;
    folder.sync_all().map_err(io)
}

fn write_new(path: &Path) -> Result<(), OpenError> {
    let connection = Connection::open(path).map_err(sql)?;
    make_durable(&connection)?;
    connection.execute_batch(SCHEMA).map_err(sql)?;
    connection.close().map_err(|(_, error)| sql(error))
}
