//! What the demo needs from Docker. `Cli` is the real side, and the tests have a stand-in.

mod archive;
mod cli;
mod pipe;

use crate::run::Run;
pub use cli::Cli;
use control::shell::serve::{Connection, Door};
pub use pipe::NoWay;
use std::path::Path;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::change::SourceFile;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DockerError {
    /// There is no `docker` command, or nobody answers it.
    #[error("{why}")]
    NoAnswer { why: String },
    #[error("{why}")]
    Failed { why: String },
}

/// What Docker knows an image by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(pub String);

/// A container with our label.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Thing {
    pub id: String,
    pub run: Run,
}

/// One set of files in a container of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewContainer {
    pub run: Run,
    pub name: String,
    pub image: Image,
    /// They replace those of the image.
    pub files: Vec<SourceFile>,
}

/// The only ways into a version and out of it. Whoever holds them knows which version it is.
pub struct Ways {
    pub pages: Arc<dyn Pages>,
    /// The connections on which its app asks for data. A version that is gone has no next one.
    pub questions: Box<dyn Door>,
    /// What is up in its network, by name. Docker was told to give it none, and this is what our own relay has
    /// seen there, before the first page.
    pub interfaces: Vec<String>,
}

pub trait Pages: Send + Sync {
    /// A new connection to the app.
    fn connect(&self) -> Answer<'_, Box<dyn Connection>, NoWay>;
}

/// If a caller goes away during a call, Docker still finishes what it began.
pub trait Docker: Send + Sync {
    /// The version of the Docker that answers.
    fn version(&self) -> Answer<'_, String, DockerError>;

    /// Builds the image of the app in this folder. The caller may break it off.
    fn build<'a>(&'a self, folder: &'a Path) -> Answer<'a, Image, DockerError>;

    /// Without a network. The app may still be starting.
    fn start<'a>(&'a self, new: &'a NewContainer) -> Answer<'a, Ways, DockerError>;

    /// All containers with our label, of every run. What has the label with a value that is not ours, is not
    /// in it.
    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError>;

    /// Also when it runs.
    fn remove<'a>(&'a self, thing: &'a Thing) -> Answer<'a, (), DockerError>;
}
