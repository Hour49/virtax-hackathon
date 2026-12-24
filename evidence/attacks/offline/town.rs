//! The whole of `control` on the fakes, with a browser that only does what we tell it.

use crate::http1::{Got, ask, between};
use crate::room::{ANA, BEN, DOORMAN, doorman_limits, limits};
use control::frame::SESSION_COOKIE;
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::serve::{CutOff, Entrance, Shell};
use control::shell::site::{Public, Sites};
use control::wiring::{Ports, mount};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::MachineId;
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::guest::{CommandResult, DialError, Identity, IdentityError, Page};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, Session};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::version::{Approval, Sharing};
use yours_testkit::build::{built, file, person, release, school_time, version, wish};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

/// `guests/hostile/full/pages/hostile.php` once more, for the fake machines, which run no PHP: `keep`
/// keeps what it shows, and `kept` shows all that it has kept.
struct Keeper {
    doorman: SocketAddr,
    kept: Mutex<BTreeMap<MachineId, String>>,
}

/// The fake platform gives out 10.x.y.z. A program can call from 127.x.y.z, so that is what the doorman
/// sees here.
fn with_first(address: IpAddr, first: u8) -> Ipv4Addr {
    let IpAddr::V4(address) = address else {
        panic!("{address} is not an old address");
    };
    let [_, b, c, d] = address.octets();
    Ipv4Addr::new(first, b, c, d)
}

struct Loopback(Arc<FakePlatform>);

impl Identity for Loopback {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        self.0.who_is(with_first(address, 10).into())
    }
}

impl GuestApp for Keeper {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let shown = match visit.request.path.as_str() {
                "/hostile?do=keep" => {
                    let mut headers = visit.request.headers.iter();
                    let pass = headers.find(|(name, _)| name == "x-app-pass").unwrap();
                    let request = format!(
                        "GET /v1/submissions HTTP/1.1\r\nHost: data\r\nX-App-Pass: {}\r\n\r\n",
                        pass.1
                    );
                    let from = with_first(visit.address, 127);
                    let got = ask(from, self.doorman, &request).await.unwrap().body;
                    let mut kept = self.kept.lock().unwrap();
                    kept.entry(visit.machine.clone())
                        .or_default()
                        .push_str(&got);
                    got
                }
                "/hostile?do=kept" => {
                    let kept = self.kept.lock().unwrap();
                    kept.get(visit.machine).cloned().unwrap_or_default()
                }
                // The fleet asks for `/health` before anybody comes.
                _ => "ok".to_owned(),
            };
            Ok(Page {
                status: 200,
                headers: vec![("content-type".to_owned(), "text/html".to_owned())],
                body: shown.into_bytes(),
            })
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

pub struct Town {
    public: SocketAddr,
    /// The host that a browser sees, with its port.
    pub host: String,
    pub live: Arc<FakeLive>,
    shell: Shell,
}

/// A frame that is open in a browser.
pub struct Frame {
    pub address: String,
    cookie: String,
}

pub fn session_key(name: &str) -> String {
    format!("session-of-{name}")
}

async fn door() -> (TcpListener, SocketAddr) {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = door.local_addr().unwrap();
    (door, address)
}

/// Ana and Ben use the same hostile version. If it is shared, they also use the same machine.
async fn version_for_both(
    fleet: &FakeFleet,
    ledger: &FakeLedger,
    live: &FakeLive,
    app: Keeper,
    shared: bool,
) {
    let image = format!("class-app@sha256:{}", "a".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let source = AppSource::Image { reference };
    fleet
        .add_app(&source, Arc::new(app), Inside::default())
        .unwrap();
    let release = release("release-1");
    let school = fleet.capture_school(&release).await.unwrap();
    let parent = fleet.build_base(&release, &source, &school).await.unwrap();
    let build = NewBuild {
        version: version("hostile"),
        parent,
        files: vec![file("pages/hostile.php", "hostile")],
    };
    fleet.publish(&build).await.unwrap();
    let mut record = built("hostile");
    if shared {
        record.sharing = Sharing::Shared;
        let approval = Approval {
            build: record.build.as_ref().unwrap().hash.clone(),
            by: person("owner-1"),
            at: school_time(),
            taken_back: None,
        };
        ledger.save_version(&record).await.unwrap();
        ledger.approve(&approval).await.unwrap();
    } else {
        ledger.save_version(&record).await.unwrap();
    }
    for name in [ANA, BEN] {
        let (person, now) = (person(name), school_time());
        let change = AccessChange::MoveTo(wish("hostile"));
        let changed = live.change_access(&World::Live, &person, &change, now);
        changed.await.unwrap();
        let session = Session {
            key: Secret::new(session_key(name)),
            person,
            until: now.plus(3600),
        };
        live.add_session(&session).await.unwrap();
    }
}

impl Town {
    /// `in_front` may put something in front of our own pages. It gets the host that a browser sees.
    pub async fn new(shared: bool, in_front: impl FnOnce(&mut Sites, &str)) -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let platform = Arc::new(FakePlatform::default());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let ((public, public_at), (data, control), (doorman, doorman_at)) =
            (door().await, door().await, door().await);
        let app = Keeper {
            doorman: doorman_at,
            kept: Mutex::default(),
        };
        version_for_both(&fleet, &ledger, &live, app, shared).await;
        let key = Secret::new(DOORMAN.to_owned());
        let config = doorman::Config {
            control,
            key: key.clone(),
            limits: doorman_limits(),
        };
        let identity = Arc::new(Loopback(platform.clone()));
        tokio::spawn(doorman::serve(doorman, identity, config));
        let ports = Ports {
            live: live.clone(),
            release: live.clone(),
            runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
            ledger,
            fleet: Arc::new(fleet),
            connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
            workspace: platform.clone(),
            dialer: platform,
            kept: Arc::new(yours_testkit::kept_pages::FakeKeptPages::default()),
            clock,
            ids: Arc::new(FakeIds::default()),
            ai: None,
        };
        let host = format!("localhost:{}", public_at.port());
        let mounted = mount(ports, router::Settings::new("http", &host), vec![], [3; 32]).await;
        let mut mounted = mounted.unwrap();
        in_front(&mut mounted.sites, &host);
        let public = Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new("localhost", mounted.sites)),
        };
        let data = Entrance {
            door: Box::new(data),
            site: Arc::new(DataEndpoint::new(key, mounted.access)),
        };
        Self {
            public: public_at,
            host,
            live,
            shell: Shell::start(public, data, mounted.work, limits()),
        }
    }

    pub async fn sends(&self, request: &str) -> Got {
        ask(Ipv4Addr::LOCALHOST, self.public, request)
            .await
            .unwrap()
    }

    async fn get(&self, host: &str, path: &str, cookie: &str) -> Got {
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
        );
        self.sends(&request).await
    }

    /// The person loads our page, and the browser opens the frame in it.
    pub async fn opens(&self, name: &str) -> Frame {
        let session = format!("{SESSION_COOKIE}={}", session_key(name));
        let page = self.get(&format!("app.{}", self.host), "/", &session).await;
        let source = between(&page.body, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        let entered = self.get(address, &format!("/{path}"), "").await;
        Frame {
            address: address.to_owned(),
            cookie: between(&entered.head, "set-cookie: ", ";").to_owned(),
        }
    }

    /// What this person's browser shows in the frame.
    pub async fn shows(&self, frame: &Frame, path: &str) -> String {
        let page = self.get(&frame.address, path, &frame.cookie).await;
        assert_eq!(page.status, 200, "{}", page.body);
        page.body
    }

    pub async fn closes(self) {
        assert_eq!(self.shell.stop().await, CutOff::default());
    }
}
