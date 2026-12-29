//! A stand-in for virtax's API, for what the real one cannot be told to do: a sleep that never
//! ends, a point that is ready but unusable, a server that is dead. It speaks virtax's own messages
//! over gRPC, and knows only the calls that the tests need. What virtax really does, only the live
//! tests can show.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use http_body_util::{BodyExt, StreamBody, combinators::BoxBody};
use hyper::body::{Bytes, Frame, Incoming};
use hyper::{HeaderMap, Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use prost::Message;
use std::convert::Infallible;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use virtax_cluster_proto::{Member, Placed, Wanted};
use virtax_control_api::{cluster, disk, fs, inside, machine, network};
use virtax_machine::proto::{self as model, Phase};
use yours_adapter_virtax::{App, Settings, Virtax};
use yours_core::secret::Secret;

/// The SDK takes no port.
const PORT: u16 = 7400;
pub const MARK: &str = "fake";

type Body = BoxBody<Bytes, Infallible>;

/// What the stand-in has, and how it misbehaves.
#[derive(Default)]
pub struct World {
    pub machine: Option<Placed>,
    pub disks: Vec<model::Disk>,
    pub point: model::Point,
    pub members: Vec<Member>,
    /// A disk stays unready until `settle_disks`.
    pub slow_disks: bool,
    /// For each of these calls, one answer gets lost: virtax did what was asked, and we never hear of it.
    pub lost_answers: Vec<&'static str>,
    /// What every new disk says about itself once it is ready.
    pub doubtful_disks: Option<String>,
    /// A disk from an image was asked for while another one was still being made.
    pub images_at_once: bool,
    /// The machine reads as stopped, but it can never be removed.
    pub never_settles: bool,
    /// What is in every folder of the machine.
    pub entry: Option<fs::Entry>,
    /// What every command in the machine prints. It then ends with the code 1.
    pub output: Vec<u8>,
    /// Every call by its path, in order.
    pub calls: Vec<String>,
    /// The name that each new thing was given, in order. Empty: none.
    pub names: Vec<String>,
}

impl World {
    fn named(&mut self, described: Option<model::Described>) {
        let name = described.and_then(|described| described.name);
        self.names.push(name.unwrap_or_default());
    }

    fn loses_the_answer(&mut self, call: &str) -> bool {
        let lost = self.lost_answers.iter().position(|one| *one == call);
        lost.map(|at| self.lost_answers.remove(at)).is_some()
    }
}

pub struct Fake {
    address: String,
    shared: Arc<Shared>,
    server: tokio::task::JoinHandle<()>,
}

struct Shared {
    world: Mutex<World>,
    /// Counts the changes.
    changed: watch::Sender<u64>,
}

impl Shared {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    fn change<T>(&self, change: impl FnOnce(&mut World) -> T) -> T {
        let done = change(&mut self.world());
        self.changed.send_modify(|count| *count += 1);
        done
    }

    async fn until<T>(&self, mut found: impl FnMut(&World) -> Option<T>) -> T {
        let mut changes = self.changed.subscribe();
        loop {
            if let Some(found) = found(&self.world()) {
                return found;
            }
            changes.changed().await.unwrap();
        }
    }
}

/// Every test has an address of its own on this computer, because the port is always the same.
async fn listen() -> TcpListener {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    loop {
        let [_, a, b, c] = (std::process::id() << 6)
            .wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed))
            .to_be_bytes();
        // 127.0.x.x belongs to other tests and to our VM.
        if let Ok(listener) = TcpListener::bind((format!("127.{}.{b}.{c}", a | 1), PORT)).await {
            return listener;
        }
    }
}

impl Fake {
    pub async fn new(world: World) -> Self {
        let listener = listen().await;
        let address = listener.local_addr().unwrap().ip().to_string();
        let shared = Arc::new(Shared {
            world: Mutex::new(world),
            changed: watch::Sender::new(0),
        });
        let served = shared.clone();
        let server = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let shared = served.clone();
                let service = hyper::service::service_fn(move |request| {
                    let shared = shared.clone();
                    async move { Ok::<_, Infallible>(answer(&shared, request).await) }
                });
                connections.spawn(async move {
                    let builder = hyper::server::conn::http2::Builder::new(TokioExecutor::new());
                    let _ = builder
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        Self {
            address,
            shared,
            server,
        }
    }

    pub fn settings(&self) -> Settings {
        Settings {
            api: self.address.clone(),
            key: Secret::new("key".to_owned()),
            mark: MARK.to_owned(),
            short: Duration::from_secs(20),
            long: Duration::from_secs(20),
            app: App {
                folder: "/app".to_owned(),
                port: 80,
            },
        }
    }

    pub async fn adapter(&self) -> Virtax {
        Virtax::connect(self.settings()).await.unwrap()
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.shared.world()
    }

    /// Waits until the stand-in is as asked.
    pub async fn until(&self, mut so: impl FnMut(&World) -> bool) {
        self.shared.until(|world| so(world).then_some(())).await;
    }

    /// The machine gets to where it is wanted.
    pub fn settle_machine(&self) {
        self.shared.change(|world| {
            let machine = world.machine.as_mut().unwrap();
            machine.phase = machine.wanted;
        });
    }

    pub fn settle_disks(&self) {
        self.shared.change(|world| {
            world.slow_disks = false;
            for disk in &mut world.disks {
                disk.ready = true;
            }
        });
    }

    pub fn count(&self, call: &str) -> usize {
        let world = self.world();
        world.calls.iter().filter(|one| *one == call).count()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// The three labels of a thing that is ours.
pub fn labels() -> std::collections::HashMap<String, String> {
    [
        ("yours", MARK),
        ("yours-operation", "op"),
        ("yours-step", "1"),
    ]
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .into()
}

pub fn placed(phase: Phase, wanted: Phase) -> Placed {
    Placed {
        id: "machine".to_owned(),
        labels: labels(),
        phase: phase.into(),
        wanted: wanted.into(),
        ..Placed::default()
    }
}

enum Said {
    /// Messages, and then the end.
    All(Vec<Vec<u8>>),
    /// One message for every change, for ever.
    EveryChange(Vec<u8>),
    /// No answer, for ever.
    Nothing,
    No(tonic::Status),
}

fn one(message: &impl Message) -> Said {
    Said::All(vec![message.encode_to_vec()])
}

/// How virtax names a refusal: `google.rpc.Status`, with one detail.
#[derive(Clone, PartialEq, Message)]
struct Refusal {
    #[prost(message, repeated, tag = "3")]
    details: Vec<Detail>,
}

#[derive(Clone, PartialEq, Message)]
struct Detail {
    #[prost(string, tag = "1")]
    type_url: String,
    #[prost(bytes = "vec", tag = "2")]
    value: Vec<u8>,
}

fn no(code: tonic::Code, name: &str, detail: &impl Message) -> Said {
    let detail = Detail {
        type_url: format!("type.googleapis.com/{name}"),
        value: detail.encode_to_vec(),
    };
    let details = vec![detail];
    let details = Refusal { details }.encode_to_vec();
    Said::No(tonic::Status::with_details(code, name, details.into()))
}

fn no_machine() -> Said {
    let machine = "machine".to_owned();
    let gone = model::NoSuchMachine { machine };
    no(tonic::Code::NotFound, "virtax.machine.NoSuchMachine", &gone)
}

fn no_disk(disk: String) -> Said {
    let name = "virtax.machine.NoSuchDisk";
    no(tonic::Code::NotFound, name, &model::NoSuchDisk { disk })
}

fn frame(message: &[u8]) -> Frame<Bytes> {
    let length = u32::try_from(message.len()).unwrap().to_be_bytes();
    Frame::data([&[0], &length[..], message].concat().into())
}

/// The first message of the request. A stream may stay open behind it.
async fn asked(mut request: Request<Incoming>) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        if let Some(length) = bytes.get(1..5) {
            let end = 5 + u32::from_be_bytes(<[u8; 4]>::try_from(length).unwrap()) as usize;
            if let Some(message) = bytes.get(5..end) {
                return message.to_vec();
            }
        }
        let frame = request.frame().await.unwrap().unwrap();
        bytes.extend(frame.into_data().unwrap());
    }
}

async fn answer(shared: &Arc<Shared>, request: Request<Incoming>) -> Response<Body> {
    let path = request.uri().path().to_owned();
    let call = path.trim_start_matches("/virtax.control.").to_owned();
    let asked = asked(request).await;
    shared.change(|world| world.calls.push(call.clone()));
    let said = match call.split_once('.').unwrap().0 {
        "disk" => about_disks(shared, &call, &asked).await,
        "machine" => about_machine(shared, &call, &asked),
        "fs" | "inside" => inside_machine(shared, &call),
        _ => about_the_rest(shared, &call, &asked),
    };
    let is_lost = shared.world().loses_the_answer(&call);
    let said = if is_lost { Said::Nothing } else { said };
    let response = Response::builder().header("content-type", "application/grpc");
    let messages = match said {
        Said::All(messages) => messages,
        Said::No(status) => {
            return status
                .into_http::<http_body_util::Empty<Bytes>>()
                .map(|body| body.boxed());
        }
        Said::Nothing => std::future::pending().await,
        Said::EveryChange(message) => {
            let (send, frames) = tokio::sync::mpsc::channel(1);
            let mut changes = shared.changed.subscribe();
            tokio::spawn(async move {
                while changes.changed().await.is_ok() {
                    if send.send(Ok(frame(&message))).await.is_err() {
                        return;
                    }
                }
            });
            let frames = tokio_stream::wrappers::ReceiverStream::new(frames);
            return response.body(StreamBody::new(frames).boxed()).unwrap();
        }
    };
    let mut end = HeaderMap::new();
    end.insert("grpc-status", "0".parse().unwrap());
    let frames = messages.iter().map(|message| frame(message));
    let frames: Vec<_> = frames.chain([Frame::trailers(end)]).map(Ok).collect();
    let body = StreamBody::new(tokio_stream::iter(frames));
    response.body(body.boxed()).unwrap()
}

fn about_the_rest(shared: &Shared, call: &str, asked: &[u8]) -> Said {
    let mut world = shared.world();
    match call {
        // The SDK then goes on with the server that it has.
        "cluster.Cluster/Leadership" => Said::Nothing,
        "cluster.Cluster/Events" => {
            let changed = cluster::Changed {
                id: "machine".to_owned(),
                ..cluster::Changed::default()
            };
            let event = cluster::Event {
                what: Some(cluster::event::What::Changed(changed)),
                ..cluster::Event::default()
            };
            Said::EveryChange(event.encode_to_vec())
        }
        "cluster.Cluster/Nodes" => one(&cluster::NodesAnswer {
            members: world.members.clone(),
            ..cluster::NodesAnswer::default()
        }),
        "network.Network/Create" | "network.Network/Get" => {
            if call == "network.Network/Create" {
                world.named(network::CreateRequest::decode(asked).unwrap().described);
            }
            one(&model::Network {
                id: "network".to_owned(),
                labels: labels(),
                ..model::Network::default()
            })
        }
        "point.Point/Get" | "point.Point/Ready" => one(&world.point),
        _ => panic!("the stand-in does not know {call}"),
    }
}

async fn about_disks(shared: &Shared, call: &str, asked: &[u8]) -> Said {
    match call {
        "disk.Disk/Create" | "disk.Disk/FromImage" | "disk.Disk/Copy" => {
            let described = match call {
                "disk.Disk/Create" => disk::CreateRequest::decode(asked).unwrap().described,
                "disk.Disk/Copy" => disk::CopyRequest::decode(asked).unwrap().described,
                _ => disk::FromImageRequest::decode(asked).unwrap().described,
            };
            one(&shared.change(|world| {
                world.named(described);
                let disk = model::Disk {
                    id: format!("disk-{}", world.disks.len()),
                    labels: labels(),
                    ready: !world.slow_disks,
                    doubtful: world.doubtful_disks.clone(),
                    ..model::Disk::default()
                };
                let from_image = call == "disk.Disk/FromImage";
                world.images_at_once |= from_image && world.disks.iter().any(|disk| !disk.ready);
                world.disks.push(disk.clone());
                disk
            }))
        }
        "disk.Disk/List" => one(&disk::ListAnswer {
            disks: shared.world().disks.clone(),
        }),
        "disk.Disk/Remove" => {
            let disk = disk::RemoveRequest::decode(asked).unwrap().disk;
            shared.change(|world| world.disks.retain(|one| one.id != disk));
            one(&disk::RemoveAnswer { removed: disk })
        }
        "disk.Disk/Get" | "disk.Disk/Ready" => {
            let asked = disk::GetRequest::decode(asked).unwrap().disk;
            let waits = call == "disk.Disk/Ready";
            let found = shared.until(|world| {
                let disk = world.disks.iter().find(|one| one.id == asked);
                match disk {
                    Some(disk) if waits && !disk.ready => None,
                    found => Some(found.cloned()),
                }
            });
            found
                .await
                .map_or_else(|| no_disk(asked.clone()), |disk| one(&disk))
        }
        _ => panic!("the stand-in does not know {call}"),
    }
}

fn about_machine(shared: &Shared, call: &str, asked: &[u8]) -> Said {
    if call == "machine.Machine/Create" {
        let asked = machine::CreateRequest::decode(asked).unwrap();
        assert!(asked.described.is_some());
        let machine = placed(Phase::Running, Phase::Running);
        shared.change(|world| {
            world.named(asked.described);
            world.machine = Some(machine.clone());
        });
        return one(&machine);
    }
    let Some(now) = shared.world().machine.clone() else {
        return no_machine();
    };
    match call {
        "machine.Machine/Get" => one(&now),
        "machine.Machine/Capture" => {
            let asked = machine::CaptureRequest::decode(asked).unwrap();
            let mut world = shared.world();
            world.named(asked.described);
            one(&world.point)
        }
        "machine.Machine/Stop" => {
            shared.change(|world| world.machine = Some(placed(Phase::Stopped, Phase::Stopped)));
            one(&Wanted {
                machine: now.id,
                ..Wanted::default()
            })
        }
        "machine.Machine/Pause" => goes(shared, &now, Phase::Running, Phase::Paused),
        "machine.Machine/Resume" => goes(shared, &now, Phase::Paused, Phase::Running),
        "machine.Machine/Start" => goes(shared, &now, Phase::Stopped, Phase::Running),
        "machine.Machine/Remove" if shared.world().never_settles => {
            let phase = Phase::Stopped.into();
            let detail = model::WrongPhase {
                phase,
                toward: None,
            };
            let name = "virtax.machine.WrongPhase";
            no(tonic::Code::FailedPrecondition, name, &detail)
        }
        "machine.Machine/Remove" => {
            shared.change(|world| world.machine = None);
            one(&machine::RemoveAnswer {
                removed: now.id,
                left: Vec::new(),
            })
        }
        _ => panic!("the stand-in does not know {call}"),
    }
}

/// As virtax does it: only from this phase, and not while the machine is on its way.
fn goes(shared: &Shared, now: &Placed, from: Phase, to: Phase) -> Said {
    if (now.phase(), now.wanted()) != (from, from) {
        let detail = model::WrongPhase {
            phase: now.phase,
            toward: (now.phase != now.wanted).then_some(now.wanted),
        };
        let name = "virtax.machine.WrongPhase";
        return no(tonic::Code::FailedPrecondition, name, &detail);
    }
    shared.change(|world| world.machine = Some(placed(to, to)));
    one(&Wanted {
        machine: now.id.clone(),
        wanted: to.into(),
        ..Wanted::default()
    })
}

fn inside_machine(shared: &Shared, call: &str) -> Said {
    let world = shared.world();
    let folder = fs::Entry {
        r#type: fs::EntryType::Directory.into(),
        ..fs::Entry::default()
    };
    match call {
        "fs.Fs/Stat" => one(&folder),
        "fs.Fs/List" => Said::All(world.entry.iter().map(Message::encode_to_vec).collect()),
        "fs.Fs/Read" => {
            let path = world.entry.clone().unwrap().name;
            let name = "virtax.control.fs.IoError";
            no(tonic::Code::Unavailable, name, &fs::IoError { path })
        }
        "fs.Fs/Write" => one(&fs::Entry::default()),
        "inside.Inside/Exec" => {
            use inside::written::Written::{Exited, Output};
            let code = inside::exited::Exited::Code(1);
            let exited = inside::Exited { exited: Some(code) };
            let parts = [Output(world.output.clone()), Exited(exited)];
            let parts = parts.map(|part| inside::Written {
                written: Some(part),
            });
            Said::All(parts.iter().map(Message::encode_to_vec).collect())
        }
        _ => panic!("the stand-in does not know {call}"),
    }
}
