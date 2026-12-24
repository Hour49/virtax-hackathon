//! What the demo needs from Docker. `Cli` is the real side, and the tests have a stand-in.

use crate::run::Run;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use yours_core::Answer;
use yours_core::formats::change::SourceFile;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DockerError {
    /// There is no `docker` command, or nobody answers it.
    #[error("{why}")]
    NoAnswer { why: String },
    /// It answers, but from Docker Desktop: its networks are not on this computer.
    #[error("Docker Desktop")]
    Desktop,
    /// It gives this computer an address in a network that has to be isolated, so a version could reach us.
    #[error("no isolated networks")]
    NoWall,
    #[error("{why}")]
    Failed { why: String },
}

/// The ID of an image, as `docker build -q` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Container,
    Network,
}

/// Something with our label.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Thing {
    pub kind: Kind,
    pub id: String,
    pub run: Run,
}

/// One set of files in a container of its own, shut in with a relay of ours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewContainer {
    pub run: Run,
    pub name: String,
    /// The name of the line. Only the relay is in it. `start` makes the network of the app itself.
    pub network: String,
    pub image: Image,
    /// They replace those of the image.
    pub files: Vec<SourceFile>,
    /// Where the relay takes the questions of the app.
    pub data: SocketAddr,
}

/// If a caller goes away during a call, Docker still finishes what it began.
pub trait Docker: Send + Sync {
    /// The version of the Docker that answers.
    fn version(&self) -> Answer<'_, String, DockerError>;

    /// Builds the image of the app in this folder. The caller may break it off.
    fn build<'a>(&'a self, folder: &'a Path) -> Answer<'a, Image, DockerError>;

    /// The line: a network without a way out. The answer is its address on this computer.
    fn add_network<'a>(&'a self, run: &'a Run, name: &'a str) -> Answer<'a, IpAddr, DockerError>;

    /// The answer is where its pages are: at its relay, whose address is also the sender of its questions.
    /// The app may still be starting.
    fn start<'a>(&'a self, new: &'a NewContainer) -> Answer<'a, SocketAddr, DockerError>;

    /// All containers and networks with our label, of every run. What has the label with a value that
    /// is not ours, is not in it.
    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError>;

    /// A container goes even when it runs. A network goes only when nothing is in it.
    fn remove<'a>(&'a self, thing: &'a Thing) -> Answer<'a, (), DockerError>;
}

/// The `docker` command of this computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cli;

fn not_built<'a, T: Send + 'a>() -> Answer<'a, T, DockerError> {
    let why = "not built yet".to_owned();
    Box::pin(async { Err(DockerError::Failed { why }) })
}

impl Docker for Cli {
    fn version(&self) -> Answer<'_, String, DockerError> {
        not_built()
    }

    fn build<'a>(&'a self, _: &'a Path) -> Answer<'a, Image, DockerError> {
        not_built()
    }

    fn add_network<'a>(&'a self, _: &'a Run, _: &'a str) -> Answer<'a, IpAddr, DockerError> {
        not_built()
    }

    fn start<'a>(&'a self, _: &'a NewContainer) -> Answer<'a, SocketAddr, DockerError> {
        not_built()
    }

    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError> {
        not_built()
    }

    fn remove<'a>(&'a self, _: &'a Thing) -> Answer<'a, (), DockerError> {
        not_built()
    }
}
