//! From nothing to three open windows, and back to nothing.

use crate::checks;
use crate::containers::{Container, Line, NotMade, begin};
use crate::docker::{Docker, DockerError, Image, NewContainer, Thing};
use crate::homes::{Homes, Wants};
use crate::product::{Product, host};
use crate::recorded::Recorded;
use crate::remove::remove;
use crate::run::Run;
use crate::versions::{Finished, VersionsError, finished, hostile, normal_app};
use later::Later;
use std::future::ready;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;
use std::pin::{Pin, pin};
use std::sync::Arc;
use tokio::net::TcpListener;
use yours_core::access::Role;
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::Check;

mod later;
#[cfg(test)]
mod tests;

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
    /// The owner's, for each wish that is made.
    pub owner_checks: Vec<Check>,
    /// `MOST_NEW`. Tests can have less.
    pub most_new: usize,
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
        "Docker gives a version a network here although it was told not to ({0}), so a version could reach more than its data.\nUse another Docker. The demo was tried with Docker Engine 29.10.2."
    )]
    NoWall(String),
    #[error(
        "Port {0} of 127.0.0.1 is taken.\nEnd the program that uses it, or choose another port: demo/start --port 8090"
    )]
    PortTaken(u16),
    #[error(
        "Port {port} of 127.0.0.1 can't be used: {why}.\nChoose another port: demo/start --port 8090"
    )]
    PortRefused { port: u16, why: String },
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
        "{person} did not get the page that belongs to them: {why}\nThis is a fault of ours. Please tell us."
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
    /// Only with `--check`. Else somebody who ends it has seen what they wanted.
    #[error(
        "It was ended before its last check, so it proves nothing.\nStart it again: demo/start --check"
    )]
    EndedEarly,
    #[error("These could not be removed: {}\nRemove them with `docker rm -f`.", names(.left))]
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
/// `kill -9`: nothing of it goes on, no task and no open port.
pub async fn run(
    settings: Settings,
    docker: Arc<dyn Docker>,
    says: &mut (dyn Write + Send),
    stop: impl Future<Output = ()> + Send,
) -> Result<(), Failed> {
    let mut demo = Demo {
        settings,
        docker,
        says,
        stop: Stop(pin!(stop)),
        began: Vec::new(),
    };
    let ended = match demo.looks_at_the_computer().await {
        Ok(door) => {
            let ended = demo.goes(door).await;
            let left = demo.removes_all().await;
            let why = demo.why(ended);
            if !left.is_empty() {
                let after = why.map(Box::new);
                return Err(Failed::Left { left, after });
            }
            why
        }
        // It has made nothing.
        Err(ended) => demo.why(Err(ended)),
    };
    ended.map_or(Ok(()), Err)
}

/// Why it goes no further.
enum Ended {
    /// Somebody wants that.
    Asked,
    Failed(Failed),
}

impl<T: Into<Failed>> From<T> for Ended {
    fn from(why: T) -> Self {
        Self::Failed(why.into())
    }
}

/// Ctrl-C, or whatever else ends the demo. It comes once.
struct Stop<'a>(Pin<&'a mut (dyn Future<Output = ()> + Send)>);

impl Stop<'_> {
    /// Breaks this off when the stop comes. Only for what leaves nothing behind.
    async fn or<T>(&mut self, work: impl Future<Output = T>) -> Result<T, Ended> {
        tokio::select! {
            biased;
            () = &mut self.0 => Err(Ended::Asked),
            done = work => Ok(done),
        }
    }

    /// Waits for this in any case, because Docker finishes what it began. Then it looks for the stop.
    async fn after<T>(&mut self, call: impl Future<Output = T>) -> Result<T, Ended> {
        let done = call.await;
        self.or(ready(done)).await
    }
}

struct Demo<'a> {
    settings: Settings,
    docker: Arc<dyn Docker>,
    says: &'a mut (dyn Write + Send),
    stop: Stop<'a>,
    /// Everything that Docker was asked to make, by its name.
    began: Vec<Thing>,
}

/// `what` could not be done.
fn broken(what: &str) -> impl Fn(io::Error) -> Failed {
    move |why| Failed::Broken(format!("{what}: {why}"))
}

/// When nobody reads what the demo says, nobody can use it either.
const PRINT: &str = "it can't print";
/// What the system says about a socket that is open.
const ADDRESS: &str = "a socket does not say its address";

/// An error of Docker at this step.
fn at(step: Step) -> impl Fn(DockerError) -> Failed {
    move |why| Failed::Docker { step, why }
}

impl Demo<'_> {
    fn why(&self, ended: Result<(), Ended>) -> Option<Failed> {
        match ended {
            Ok(()) => None,
            Err(Ended::Asked) => self.settings.check.then_some(Failed::EndedEarly),
            Err(Ended::Failed(why)) => Some(why),
        }
    }

    /// Only after the check of what it says.
    fn ok(&mut self, line: &str) -> Result<(), Failed> {
        let said = writeln!(self.says, "  ok  {line}").and_then(|()| self.says.flush());
        said.map_err(broken(PRINT))
    }

    /// Before anything is made. The answer is the visitors' address. It is kept from here on, so that nobody
    /// else can take it before we use it.
    async fn looks_at_the_computer(&mut self) -> Result<TcpListener, Ended> {
        writeln!(
            self.says,
            "Wishtree: demo without virtax\n\
             Containers stand in for virtax's machines, so this shows the product and not the isolation.\n"
        )
        .map_err(broken(PRINT))?;
        if self.settings.system != "linux" {
            return Err(Failed::NotLinux(self.settings.system).into());
        }
        let version = self.stop.or(self.docker.version()).await?;
        let version = version.map_err(|why| match why {
            DockerError::NoAnswer { why } => Failed::NoDocker(why),
            why @ DockerError::Failed { .. } => at(Step::Computer)(why),
        })?;
        let port = self.settings.port;
        let door = TcpListener::bind(Product::address(port)).await;
        let door = door.map_err(|error| {
            if error.kind() == ErrorKind::AddrInUse {
                Failed::PortTaken(port)
            } else {
                let why = error.to_string();
                Failed::PortRefused { port, why }
            }
        })?;
        let port = door.local_addr().map_err(broken(ADDRESS))?.port();
        let free = self.settings.free_memory;
        let free = free.ok_or(Failed::NotKnown("how much memory is free"))?;
        if free < LEAST_MEMORY {
            return Err(Failed::LittleMemory(free).into());
        }
        let free = free >> 30;
        self.ok(&format!(
            "Docker {version} answers, {free} GB of memory are free, port {port} is free"
        ))?;
        Ok(door)
    }

    async fn goes(&mut self, door: TcpListener) -> Result<(), Ended> {
        let port = door.local_addr().map_err(broken(ADDRESS))?.port();
        // Our own files come first: if they don't fit, nobody has to wait for Docker to hear it.
        let app = normal_app(&self.settings.app).map_err(Failed::from)?;
        let mut versions = finished(&self.settings.app).map_err(Failed::from)?;
        versions.push(hostile(&self.settings.app).map_err(Failed::from)?);
        self.removes_what_is_over().await?;

        let image = self.stop.or(self.docker.build(&self.settings.app)).await?;
        let image = image.map_err(at(Step::Image))?;
        self.ok("the school app is built")?;

        let (product, wants) = self.opens(door, &image, app, versions).await?;
        self.ok("Ana and Mira have their versions, Toma has the normal app")?;
        self.stop.or(checks::three_pages(port)).await??;
        self.ok("the same address gives three different pages")?;
        self.stop.or(checks::hostile(port)).await??;
        self.ok("the hostile version, Dorian O'Vale's, got nothing of Ana's")?;
        if self.settings.check {
            product.close().await;
            return Ok(());
        }
        self.says_what_to_open(port)?;
        Err(Later::new(self, image, product, wants).lasts().await)
    }

    /// After `kill -9` nobody has cleaned up.
    async fn removes_what_is_over(&mut self) -> Result<(), Ended> {
        let left = remove(&*self.docker, Run::is_over);
        let left = self.stop.after(left).await?.map_err(at(Step::Computer))?;
        if left.is_empty() {
            return Ok(());
        }
        Err(Failed::Left { left, after: None }.into())
    }

    /// Each version gets a container of its own, and then our server knows of them.
    async fn opens(
        &mut self,
        door: TcpListener,
        image: &Image,
        app: Vec<SourceFile>,
        versions: Vec<Finished>,
    ) -> Result<(Product, Wants), Ended> {
        let mut first = vec![self.home("normal-app", image, vec![]).await?];
        for version in &versions {
            let (name, files) = (version.record.id.as_str(), version.files.clone());
            first.push(self.home(name, image, files).await?);
        }
        let containers: Vec<_> = first.iter().map(|(one, _)| one.clone()).collect();
        let app = app.into_iter().map(|file| (file.path, file.content));
        let (homes, wants) = Homes::new(containers.clone(), app.collect(), self.settings.most_new);
        let recorded = self.settings.recorded.clone();
        let owner_checks = self.settings.owner_checks.clone();
        let ready = async {
            for container in containers {
                container.is_up().await?;
            }
            Product::open(door, first, homes, versions, recorded, owner_checks).await
        };
        let product = self.stop.or(ready).await?.map_err(Failed::Broken)?;
        Ok((product, wants))
    }

    async fn home(
        &mut self,
        name: &str,
        image: &Image,
        files: Vec<SourceFile>,
    ) -> Result<(Arc<Container>, Line), Ended> {
        let new = self.begins(name, image, files);
        let made = self.stop.after(begin(&*self.docker, new)).await?;
        let (container, line) = made.map_err(|why| match why {
            NotMade::Docker(why) => at(Step::Versions)(why),
            NotMade::NoWall(found) => Failed::NoWall(found),
        })?;
        Ok((Arc::new(container), line))
    }

    /// The container of this run with this name.
    fn thing(&self, name: &str) -> Thing {
        let run = self.settings.run;
        let id = format!("yours-demo-{run}-{name}");
        Thing { id, run }
    }

    /// Whatever Docker answers, from now on it counts as ours.
    fn begins(&mut self, name: &str, image: &Image, files: Vec<SourceFile>) -> NewContainer {
        let its = self.thing(name);
        self.began.push(its.clone());
        NewContainer {
            run: its.run,
            name: its.id,
            image: image.clone(),
            files,
        }
    }

    /// Trouble with a new version, after the start. If nobody reads it, the demo goes on all the same: whoever uses it has
    /// the address already.
    fn tells(&mut self, why: &str) {
        let said = writeln!(
            self.says,
            "\nTrouble with a new version: {why}.\nA wish that needs it waits and is tried again. Everybody else goes on."
        );
        let _ = said.and_then(|()| self.says.flush());
    }

    fn says_what_to_open(&mut self, port: u16) -> Result<(), Failed> {
        let address = format!("http://app.{}", host(port));
        let mut wishes = self.settings.recorded.iter();
        // The three places are taken, so Iona takes the one of Toma, who uses the normal app like her.
        let wish = wishes.find(|wish| wish.role == Role::Parent);
        let wish = wish.map_or(String::new(), |wish| {
            format!(
                "\nThen make a wish. No AI is asked: the answers were recorded on 24 and 28 December 2026.\n\
                 \x20 4  sign Toma out       choose Iona Mără    \"Make a wish\", and type: {}\n",
                wish.words
            )
        });
        writeln!(
            self.says,
            "\nOpen {address} in three places. All private windows of one browser share their sign-in, so the third needs another browser:\n\
             \x20 1  a normal window     choose Ana Mără     under \"Assignments\", the task \"Keep a field notebook\" has steps to tick\n\
             \x20 2  a private window    choose Mira Lumen   the menu has \"Missed deadlines\"\n\
             \x20 3  another browser     choose Toma Brin    the normal app (or sign out in 1 or 2 and choose Toma there)\n\
             {wish}\n{READY}"
        )
        .and_then(|()| self.says.flush())
        .map_err(broken(PRINT))
    }

    /// Everything of this run. The answer is what is still there.
    async fn removes_all(&mut self) -> Vec<Thing> {
        let run = self.settings.run;
        let left = remove(&*self.docker, |its| *its == run).await;
        // When Docker doesn't say any more what is there, all that we asked it to make counts.
        left.unwrap_or_else(|_| self.began.clone())
    }
}
