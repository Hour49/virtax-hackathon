#![allow(clippy::unwrap_used, clippy::panic)]

use rusqlite::{Connection, ErrorCode, OpenFlags};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub fn snapshot(directory: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (path.file_name().unwrap().into(), fs::read(path).unwrap())
        })
        .collect()
}

pub fn fixture(path: &Path, version: u32) {
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE witness(value TEXT NOT NULL); INSERT INTO witness VALUES ('before');",
        )
        .unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
}

pub fn integrity(path: &Path) {
    // Hot rollback journals need recovery before a read-only integrity query is possible.
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    let answer: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(answer, "ok");
}

pub fn write_is_locked(path: &Path) {
    let mut connection =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    connection.busy_handler(Some(|_| false)).unwrap();
    let error = connection.execute_batch("BEGIN IMMEDIATE").unwrap_err();
    assert_eq!(error.sqlite_error_code(), Some(ErrorCode::DatabaseBusy));
}

pub fn uncommitted_bytes(directory: &Path, before: &BTreeMap<PathBuf, Vec<u8>>) {
    let after = snapshot(directory);
    assert!(
        after.iter().any(|(path, bytes)| {
            page_records(path, bytes).is_some_and(|records| {
                before.get(path).and_then(|old| page_records(path, old)) != Some(records)
            })
        }),
        "changed journal/WAL page records must precede the pause; headers alone do not count"
    );
}

// SQLite's documented file envelopes only; no ledger schema or checksum logic.
fn page_records<'a>(path: &Path, bytes: &'a [u8]) -> Option<&'a [u8]> {
    let number = |offset| {
        let word: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(word) as usize)
    };
    let name = path.to_string_lossy();
    let (header, page, overhead) = if name.ends_with("-wal") {
        (32, number(8)?, 24)
    } else if name.ends_with("-journal") {
        let sector = number(20)?;
        if sector < 512 || !sector.is_power_of_two() {
            return None;
        }
        (sector, number(24)?, 8)
    } else {
        return None;
    };
    if !(512..=65536).contains(&page)
        || !page.is_power_of_two()
        || bytes.len() < header.checked_add(page + overhead)?
    {
        return None;
    }
    bytes.get(header..)
}

pub struct ReadOnly {
    saved: Vec<(PathBuf, Permissions)>,
}

impl ReadOnly {
    pub fn set(path: &Path) -> Self {
        let directory = path.parent().unwrap();
        let mut guard = Self { saved: vec![] };
        for entry in fs::read_dir(directory).unwrap() {
            guard.protect(&entry.unwrap().path(), 0o444);
        }
        guard.protect(directory, 0o555);
        let denied = OpenOptions::new().append(true).open(path).unwrap_err();
        assert_eq!(
            denied.kind(),
            std::io::ErrorKind::PermissionDenied,
            "read-only tests need an unprivileged user; root must not silently pass"
        );
        guard
    }

    fn protect(&mut self, path: &Path, mode: u32) {
        self.saved
            .push((path.to_owned(), fs::metadata(path).unwrap().permissions()));
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        for (path, permissions) in self.saved.drain(..).rev() {
            let _ = fs::set_permissions(path, permissions);
        }
    }
}
