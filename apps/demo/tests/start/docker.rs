//! Docker without Docker: networks are addresses that begin with 127, and a container is a small server.
//! As the real one, it finishes what it began, also when nobody waits for it any more.

use crate::app::{Asked, serve};
use demo::docker::{Docker, DockerError, Image, Kind, NewContainer, Thing};
use demo::run::Run;
use std::collections::BTreeMap;
use std::future::pending;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::Notify;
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

struct Container {
    run: Run,
    network: String,
    server: JoinHandle<()>,
}

#[derive(Default)]
struct State {
    calls: usize,
    networks: BTreeMap<String, (Run, IpAddr)>,
    containers: BTreeMap<String, Container>,
}

#[derive(Default)]
pub struct Shared {
    state: Mutex<State>,
    pub asked: Mutex<Vec<Asked>>,
    /// Those that its containers were given.
    pub lines: Mutex<Vec<SocketAddr>>,
    /// Ana's app waits for it before it shows this page.
    pub slow: Notify,
}

pub struct StandIn {
    pub shared: Arc<Shared>,
    pub stop: Arc<Notify>,
    pub killed: Arc<Notify>,
    pub at: Option<At>,
    pub trick: Option<Trick>,
    /// `Some`: this is what `version` answers.
    pub no_version: Option<DockerError>,
    /// This computer has an address in its isolated networks.
    pub no_wall: bool,
    /// `remove` says yes and removes nothing.
    pub keeps_everything: bool,
}

/// Tests run side by side, so no two networks of this program have the same address.
static NETWORKS: AtomicU16 = AtomicU16::new(1);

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
            no_wall: false,
            keeps_everything: false,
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
    pub async fn add_things_of(&self, run: Run, name: &str) -> Vec<Thing> {
        let shared = &self.shared;
        shared.network(run, name.to_owned());
        let new = NewContainer {
            run,
            name: name.to_owned(),
            network: name.to_owned(),
            image: Image("app".to_owned()),
            files: vec![],
            data: SocketAddr::from(([127, 0, 0, 1], 9)),
        };
        shared.container(&new, None).await.unwrap();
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
    fn left(&self) -> Vec<Thing> {
        let state = self.state.lock().unwrap();
        let containers = state.containers.iter().map(|(id, one)| Thing {
            kind: Kind::Container,
            id: id.clone(),
            run: one.run,
        });
        let networks = state.networks.iter().map(|(id, (run, _))| Thing {
            kind: Kind::Network,
            id: id.clone(),
            run: *run,
        });
        containers.chain(networks).collect()
    }

    fn network(&self, run: Run, name: String) -> IpAddr {
        let number = NETWORKS.fetch_add(1, Ordering::Relaxed);
        let [many, few] = number.to_be_bytes();
        // Below 128, and never the network of a stranger: that is 127.77.0.0.
        assert!(many < 50, "too many networks");
        let address = IpAddr::from([127, 77 + many, few, 1]);
        let mut state = self.state.lock().unwrap();
        state.networks.insert(name, (run, address));
        address
    }

    async fn container(
        self: &Arc<Self>,
        new: &NewContainer,
        trick: Option<Trick>,
    ) -> Result<SocketAddr, DockerError> {
        let found = self
            .state
            .lock()
            .unwrap()
            .networks
            .get(&new.network)
            .cloned();
        let Some((_, IpAddr::V4(gateway))) = found else {
            let why = "no such network".to_owned();
            return Err(DockerError::Failed { why });
        };
        let [a, b, c, _] = gateway.octets();
        let door = TcpListener::bind(SocketAddr::from(([a, b, c, 2], 0))).await;
        let door = door.unwrap();
        let address = door.local_addr().unwrap();
        let server = serve(door, new.clone(), trick, self.clone());
        let container = Container {
            run: new.run,
            network: new.network.clone(),
            server: tokio::spawn(server),
        };
        let mut state = self.state.lock().unwrap();
        state.containers.insert(new.name.clone(), container);
        Ok(address)
    }

    fn remove(&self, thing: &Thing) -> Result<(), DockerError> {
        let mut state = self.state.lock().unwrap();
        let why = match thing.kind {
            Kind::Container => match state.containers.remove(&thing.id) {
                Some(container) => {
                    container.server.abort();
                    return Ok(());
                }
                None => "no such container",
            },
            Kind::Network if state.containers.values().any(|one| one.network == thing.id) => {
                "the network has active endpoints"
            }
            Kind::Network => match state.networks.remove(&thing.id) {
                Some(_) => return Ok(()),
                None => "no such network",
            },
        };
        let why = why.to_owned();
        Err(DockerError::Failed { why })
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

    fn add_network<'a>(&'a self, run: &'a Run, name: &'a str) -> Answer<'a, IpAddr, DockerError> {
        let (shared, run, name) = (self.shared.clone(), *run, name.to_owned());
        Box::pin(self.does(async move { Ok(shared.network(run, name)) }))
    }

    fn start<'a>(&'a self, new: &'a NewContainer) -> Answer<'a, SocketAddr, DockerError> {
        let (shared, new, trick) = (self.shared.clone(), new.clone(), self.trick);
        let no_wall = self.no_wall;
        Box::pin(self.does(async move {
            if no_wall {
                return Err(DockerError::NoWall);
            }
            shared.container(&new, trick).await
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
