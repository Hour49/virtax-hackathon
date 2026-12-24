//! Reaching into a machine, and finding out which machine is calling.

use crate::Answer;
use crate::formats::change::{FilePath, SourceFile};
use crate::ids::MachineId;
use crate::ports::platform::PlatformError;
use std::net::IpAddr;
use std::time::Duration;

/// Files and commands in a machine that a change is built in. What comes back was written by the
/// guest, so it is a claim.
pub trait Workspace: Send + Sync {
    /// Every file of the app, with its content.
    fn read_all<'a>(&'a self, machine: &'a MachineId)
    -> Answer<'a, Vec<SourceFile>, PlatformError>;

    /// Writes the files and gives each a new time, or PHP keeps using the old ones.
    fn write<'a>(
        &'a self,
        machine: &'a MachineId,
        files: &'a [SourceFile],
    ) -> Answer<'a, (), PlatformError>;

    fn remove<'a>(
        &'a self,
        machine: &'a MachineId,
        file: &'a FilePath,
    ) -> Answer<'a, (), PlatformError>;

    /// Runs a program with these arguments. There is no shell in between.
    fn run<'a>(
        &'a self,
        machine: &'a MachineId,
        command: &'a [String],
        limits: Limits,
    ) -> Answer<'a, CommandResult, PlatformError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub exit_code: i32,
    pub output: Vec<u8>,
    /// The output was longer than the limit.
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub time: Duration,
    pub bytes: usize,
}

/// The name that every app has for itself: a `Dialer` sends it as `host`, on the usual port of http. An
/// app that builds whole addresses builds them with it.
pub const APP_HOST: &str = "localhost";

/// One HTTP request to the app in a machine. Every call opens a new connection and closes it,
/// because the platform gives addresses out again.
pub trait Dialer: Send + Sync {
    /// Returns when the whole answer is here.
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

/// The router lets only allowed headers in. A `GET` has no body.
#[derive(Clone, PartialEq, Eq)]
pub struct PageRequest {
    pub method: Method,
    /// With the query. It starts with `/`.
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Page {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Headers can hold a pass, and bodies hold people's words, so neither is printed.
impl std::fmt::Debug for PageRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} ({} bytes)", self.method, self.body.len())
    }
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({} bytes)", self.status, self.body.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DialError {
    /// Nothing was sent.
    #[error("the machine could not be reached: {why}")]
    NotReached { why: String },
    /// The request was sent, so a save may have happened. Never send it again.
    #[error("no whole answer: {why}")]
    NoAnswer { why: String },
    #[error("the answer is over the limit")]
    TooLarge,
}

/// Which machine has this address right now? The answer is never kept, because addresses are used
/// again.
pub trait Identity: Send + Sync {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError>;
}

/// Both mean: refuse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    #[error("no machine has this address")]
    Nobody,
    #[error("no answer: {why}")]
    NoAnswer { why: String },
}
