//! In place of `run.rs` where there are no process groups: the client refuses this way when it opens.

use super::ends::Ended;
use crate::OpenError;
use std::io;
use std::path::{Path, PathBuf};
use tokio::process::Command;

pub(super) const INSTRUCTIONS: &str = "instructions";
pub(super) const WORK: &str = "work";
pub(super) const HOME: &str = "home";
pub(super) const TEMPORARY: &str = "tmp";

pub(super) enum Folder {}

pub(super) fn open(_: &Path) -> Result<PathBuf, OpenError> {
    let why = "`claude` is asked only on Linux".to_owned();
    Err(OpenError::Io { why })
}

impl Folder {
    pub fn new(_: &Path, _: &str) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn path(&self) -> &Path {
        match *self {}
    }
}

pub(super) async fn run(_: Command, folder: Folder, _: &[u8]) -> io::Result<Ended> {
    match folder {}
}
