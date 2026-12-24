//! From nothing to three open windows, and back to nothing.

use crate::docker::{Docker, DockerError, Thing};
use crate::recorded::Recorded;
use crate::run::Run;
use crate::versions::VersionsError;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

/// Less than this, and the start ends before it makes anything.
pub const LEAST_MEMORY: u64 = 2 << 30;

pub struct Settings {
    pub run: Run,
    /// Of the visitors, on 127.0.0.1. With 0 the system chooses, for tests. What is printed is the real one.
    pub port: u16,
    /// `--check`: ends by itself after the last check.
    pub check: bool,
    /// The folder of the first release: `guests/class-app`.
    pub app: PathBuf,
    /// `std::env::consts::OS`.
    pub system: &'static str,
    /// In bytes. `None`: the computer doesn't say.
    pub free_memory: Option<u64>,
    /// The wishes that can be made, in the order in which the form names them.
    pub recorded: Vec<Recorded>,
}

/// The lines of the start, in order. Each is printed after its check has passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Computer,
    Image,
    Versions,
    ThreePages,
    Hostile,
}

/// What was printed when everything is ready.
pub const READY: &str = "Ctrl-C ends it and removes everything but the image of the app.";

/// What is wrong, and then what to do. Both are shown to people.
#[derive(Debug, thiserror::Error)]
pub enum Failed {
    #[error(
        "The demo without virtax runs on Linux only for now, and this is {0}.\nUse a computer with Linux."
    )]
    NotLinux(&'static str),
    #[error(
        "Docker does not answer: {0}\nInstall or start Docker, and check that `docker version` works without sudo."
    )]
    NoDocker(String),
    #[error(
        "Docker's networks are not on this computer, so the demo can't see who asks for data.\nUse Docker Engine on this computer, not Docker Desktop and not a remote one."
    )]
    DockerElsewhere,
    #[error(
        "This Docker can't shut a version in: this computer has an address in its isolated networks.\nInstall a newer Docker Engine. The demo was tried with 29.10.2."
    )]
    NoWall,
    #[error(
        "Port {0} of 127.0.0.1 is taken.\nEnd the program that uses it, or choose another port: demo/start --port 8090"
    )]
    PortTaken(u16),
    #[error("Only {} MB of memory are free, and the demo wants {} MB.\nClose something and start again.", .0 >> 20, LEAST_MEMORY >> 20)]
    LittleMemory(u64),
    #[error("The demo can't find out {0}.\nIt needs /proc, as every usual Linux has it.")]
    NotKnown(&'static str),
    #[error(
        "Docker could not do its part at {step:?}: {why}\nRead what Docker says. Nothing is left behind."
    )]
    Docker { step: Step, why: DockerError },
    #[error("{0}\nThis is a fault of ours, or somebody changed the files. Try a fresh clone.")]
    Versions(#[from] VersionsError),
    #[error(
        "{person} did not get the page that belongs to them: {why}\nIf a firewall is on, let Docker's networks reach this computer. Else it is a fault of ours."
    )]
    WrongPage { person: &'static str, why: String },
    #[error(
        "The hostile version got something of Ana's.\nThis is a serious fault of ours. Please tell us."
    )]
    HostileGotSomething,
    #[error(
        "The hostile version could not ask, so its check proves nothing: {0}\nThis is a fault of ours. Please tell us."
    )]
    HostileDidNotAsk(String),
    #[error("The demo stopped working: {0}\nThis is a fault of ours. Please tell us.")]
    Broken(String),
    #[error("These could not be removed: {}\nRemove them with `docker rm -f` and `docker network rm`.", names(.left))]
    Left {
        left: Vec<Thing>,
        /// Why it was ending, if it was not asked to.
        after: Option<Box<Failed>>,
    },
}

fn names(left: &[Thing]) -> String {
    let names: Vec<_> = left.iter().map(|thing| thing.id.as_str()).collect();
    names.join(" ")
}

/// The whole demo. It ends when `stop` does, or after the last check with `check`, or with the first
/// failure, and it removes what it made before it answers. `Ok`: nothing is left. Dropping it is like
/// `kill -9`: nothing of it goes on, no task and no open port. Not built yet.
pub async fn run(
    _settings: Settings,
    _docker: Arc<dyn Docker>,
    _says: &mut (dyn Write + Send),
    _stop: impl Future<Output = ()> + Send,
) -> Result<(), Failed> {
    Ok(())
}
