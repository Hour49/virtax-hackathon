//! Docker without Docker: a container is a small server, and the ways into it and out of it are channels.
//! As the real one, it finishes what it began, also when nobody waits for it any more.

use crate::app::{Asked, serve};
use control::shell::serve::{Connection, Door, NextConnection};
use demo::docker::{Docker, DockerError, Image, NewContainer, NoWay, Pages, Thing, Ways};
use demo::run::Run;
use std::collections::{BTreeMap, BTreeSet};
use std::future::pending;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{DuplexStream, duplex};
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, yield_now};
use yours_core::Answer;

/// What goes wrong inside the containers. Docker itself says that all is well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trick {
    /// The files never arrive, so every version is the normal app.
    LosesTheFiles,
    /// The normal app has Mira's list too.
    ShowsAllMiras,
    /// Whoever asks for their own work gets Ana's with it.
    MixesTheLists,
    /// Our data service refuses every question, also the good one.
    IsRefusedAll,
    /// The hostile page asks nobody.
    AsksNobody,
    /// The hostile page gets an answer without a pass.
    NeedsNoPass,
}

/// What happens at the call with this number, from 1. The call itself still does its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Somebody presses Ctrl-C.
    Stop(usize),
    /// The program is killed: the caller never hears of the answer.
    Kill(usize),
    /// Docker says no and does nothing.
    Fail(usize),
}

/// Takes new connections. Whoever has it reaches what is at the other end.
pub type Way = mpsc::UnboundedSender<DuplexStream>;

/// To the app of one container.
struct Visits(Way);

impl Pages for Visits {
    fn connect(&self) -> Answer<'_, Box<dyn Connection>, NoWay> {
        let (ours, its) = duplex(1 << 16);
        let taken = self.0.send(its);
        Box::pin(async {
            taken.map_err(|_| NoWay::Gone("the container is not there".to_owned()))?;
            Ok(Box::new(ours) as Box<dyn Connection>)
        })
    }
}

/// From the app of one container.
struct Questions(mpsc::UnboundedReceiver<DuplexStream>);

impl Door for Questions {
    fn next(&mut self) -> NextConnection<'_> {
        Box::pin(async {
            match self.0.recv().await {
                Some(stream) => Ok(Box::new(stream) as Box<dyn Connection>),
                None => pending().await,
            }
        })
    }
}

/// What happened to the containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Started(NewContainer),
    /// Somebody asks for a page, also only to see whether it is up.
    Asked {
        name: String,
        path: String,
    },
    Removed(String),
}

struct Container {
    run: Run,
    server: JoinHandle<()>,
}

#[derive(Default)]
struct State {
    calls: usize,
    containers: BTreeMap<String, Container>,
}

#[derive(Default)]
pub struct Shared {
    state: Mutex<State>,
    pub asked: Mutex<Vec<Asked>>,
    /// On which each container of this computer asks for data.
    pub lines: Mutex<Vec<Way>>,
    /// An app waits for it before it shows the page `/slow`, and so keeps that page open.
    pub slow: Notify,
    /// The containers that somebody has asked for a page, also only to see whether they are up.
    pub visited: Mutex<BTreeSet<String>>,
    /// In the order in which it happened.
    pub history: Mutex<Vec<Event>>,
    /// From now on each new version has a network, though it was told to have none.
    pub wall_is_gone: AtomicBool,
    /// As long as somebody holds this, Docker starts nothing.
    pub busy: tokio::sync::Mutex<()>,
}

pub struct StandIn {
    pub shared: Arc<Shared>,
    pub stop: Arc<Notify>,
    pub killed: Arc<Notify>,
    pub at: Option<At>,
    pub trick: Option<Trick>,
    /// `Some`: this is what `version` answers.
    pub no_version: Option<DockerError>,
    /// `remove` says yes and removes nothing.
    pub keeps_everything: bool,
    /// A version has a network, though it was told to have none.
    pub no_wall: bool,
}

impl Default for StandIn {
    fn default() -> Self {
        Self::on(Arc::default())
    }
}

impl StandIn {
    /// The same computer, for a second program.
    pub fn on(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            stop: Arc::default(),
            killed: Arc::default(),
            at: None,
            trick: None,
            no_version: None,
            keeps_everything: false,
            no_wall: false,
        }
    }

    pub fn left(&self) -> Vec<Thing> {
        self.shared.left()
    }

    /// Calls that make or remove something.
    pub fn calls(&self) -> usize {
        self.shared.state.lock().unwrap().calls
    }

    /// Something of this run, as if another program had made it.
    pub fn add_things_of(&self, run: Run, name: &str) -> Vec<Thing> {
        let new = NewContainer {
            run,
            name: name.to_owned(),
            image: Image("app".to_owned()),
            files: vec![],
        };
        self.shared.container(&new, None);
        let mut things = self.left();
        things.retain(|thing| thing.run == run);
        things
    }

    /// Docker works in a program of its own, so a caller that goes away changes nothing there.
    async fn does<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, DockerError>> + Send + 'static,
    ) -> Result<T, DockerError> {
        let call = {
            let mut state = self.shared.state.lock().unwrap();
            state.calls += 1;
            state.calls
        };
        if self.at == Some(At::Fail(call)) {
            let why = "a planned failure".to_owned();
            return Err(DockerError::Failed { why });
        }
        let done = tokio::spawn(async move {
            // A caller that only drops the call looks for leftovers before this one is there.
            for _ in 0..200 {
                yield_now().await;
            }
            work.await
        });
        match self.at {
            Some(At::Stop(at)) if at == call => self.stop.notify_one(),
            Some(At::Kill(at)) if at == call => {
                self.killed.notify_one();
                return pending().await;
            }
            _ => {}
        }
        done.await.unwrap()
    }
}

impl Shared {
    pub fn happens(&self, event: Event) {
        self.history.lock().unwrap().push(event);
    }

    fn left(&self) -> Vec<Thing> {
        let state = self.state.lock().unwrap();
        let containers = state.containers.iter().map(|(id, one)| Thing {
            id: id.clone(),
            run: one.run,
        });
        containers.collect()
    }

    fn container(self: &Arc<Self>, new: &NewContainer, trick: Option<Trick>) -> Ways {
        let (visits, visitors) = mpsc::unbounded_channel();
        let (line, questions) = mpsc::unbounded_channel();
        self.lines.lock().unwrap().push(line.clone());
        let server = serve(visitors, line, new.clone(), trick, self.clone());
        let container = Container {
            run: new.run,
            server: tokio::spawn(server),
        };
        let mut state = self.state.lock().unwrap();
        state.containers.insert(new.name.clone(), container);
        self.happens(Event::Started(new.clone()));
        Ways {
            pages: Arc::new(Visits(visits)),
            questions: Box::new(Questions(questions)),
            interfaces: vec!["lo".to_owned()],
        }
    }

    fn remove(&self, thing: &Thing) -> Result<(), DockerError> {
        let mut state = self.state.lock().unwrap();
        let Some(container) = state.containers.remove(&thing.id) else {
            let why = "no such container".to_owned();
            return Err(DockerError::Failed { why });
        };
        container.server.abort();
        self.happens(Event::Removed(thing.id.clone()));
        Ok(())
    }
}

impl Docker for StandIn {
    fn version(&self) -> Answer<'_, String, DockerError> {
        let answer = self.no_version.clone();
        Box::pin(async { answer.map_or(Ok("29.10.2".to_owned()), Err) })
    }

    fn build<'a>(&'a self, folder: &'a Path) -> Answer<'a, Image, DockerError> {
        assert!(folder.join("Dockerfile").exists(), "{}", folder.display());
        Box::pin(self.does(async { Ok(Image("app".to_owned())) }))
    }

    fn start<'a>(&'a self, new: &'a NewContainer) -> Answer<'a, Ways, DockerError> {
        let (shared, new, trick) = (self.shared.clone(), new.clone(), self.trick);
        let no_wall = self.no_wall;
        Box::pin(self.does(async move {
            let _free = shared.busy.lock().await;
            if shared.left().iter().any(|there| there.id == new.name) {
                let why = format!("the name {} is in use", new.name);
                return Err(DockerError::Failed { why });
            }
            let mut ways = shared.container(&new, trick);
            if no_wall || shared.wall_is_gone.load(Ordering::Relaxed) {
                ways.interfaces.push("eth0".to_owned());
            }
            Ok(ways)
        }))
    }

    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError> {
        Box::pin(async { Ok(self.left()) })
    }

    fn remove<'a>(&'a self, thing: &'a Thing) -> Answer<'a, (), DockerError> {
        let (shared, thing) = (self.shared.clone(), thing.clone());
        let keeps = self.keeps_everything;
        Box::pin(self.does(async move { if keeps { Ok(()) } else { shared.remove(&thing) } }))
    }
}
