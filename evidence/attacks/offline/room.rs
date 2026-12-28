//! Two or three people, each with a machine of their own and open pages, and everything between a machine
//! and the database: the doorman, the data endpoint and the access check.

use crate::Defence;
use crate::http1::{Got, ask, trusting_doorman};
use crate::store::{PLACES, Store};
use control::shell::data::{DataEndpoint, KEY_HEADER};
use control::shell::serve::{CutOff, Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, Site};
use http::{Request, Response};
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::net::TcpListener;
use yours_access::{Access, ActivePage, MOST_RUNNING};
use yours_core::Answer;
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::{FormId, MachineId, RequestId};
use yours_core::ports::guest::{Identity, IdentityError};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, DataError, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{
    Visitor, action, built, epoch, family, machine, person, release, school_time, wish,
};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

pub const ANA: &str = "pupil-1";
pub const BEN: &str = "pupil-2";
pub const CEM: &str = "pupil-3";
pub const TEACHER: &str = "teacher-1";
/// Everybody here has a machine of their own.
pub const PUPILS: [&str; 6] = [ANA, BEN, CEM, "pupil-4", "pupil-5", "pupil-6"];
/// From contracts/seed.json. Only the pupil and the teacher may read it.
pub const WORK_OF_ANA: &str = "The shadow was twelve centimetres.";
pub const WORK_OF_BEN: &str = "My ruler showed nine centimetres.";
/// Synthetic, for tests only.
pub const DOORMAN: &str = "synthetic-doorman-key-for-tests-0001";
const FORM: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const VERSION: &str = "hostile";
/// Far longer than a run takes. No attack is decided by a time that runs out.
const LONG: Duration = Duration::from_secs(60);

/// The address of each person's machine. All of 127.0.0.0/8 is this computer.
pub fn address(name: &str) -> Ipv4Addr {
    let last = name.bytes().last().unwrap() - b'0';
    Ipv4Addr::new(127, 0, 7, last)
}

pub fn machine_of(name: &str) -> MachineId {
    machine(&format!("machine-of-{name}"))
}

/// In place of virtax's worker, which knows whose address it is.
struct Addresses;

impl Identity for Addresses {
    fn who_is(&self, from: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async move {
            let mut people = PUPILS.into_iter();
            let found = people.find(|name| IpAddr::V4(address(name)) == from);
            found.map(machine_of).ok_or(IdentityError::Nobody)
        })
    }
}

/// Adds the key for whoever has none.
struct KeyForAll(DataEndpoint);

impl Site for KeyForAll {
    fn answer<'a>(&'a self, mut request: Request<Vec<u8>>) -> Answered<'a> {
        let key = DOORMAN.parse().unwrap();
        request.headers_mut().insert(KEY_HEADER, key);
        self.0.answer(request)
    }
}

/// Nobody asks for a page here.
struct Nothing;

impl Site for Nothing {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { Response::new(Vec::new()) })
    }
}

pub struct Room {
    pub live: Arc<dyn LiveStore>,
    pub store: Arc<Store>,
    pub clock: Arc<FakeClock>,
    access: Arc<Access>,
    doorman: SocketAddr,
    data: SocketAddr,
    shell: Shell,
}

async fn door() -> (TcpListener, SocketAddr) {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = door.local_addr().unwrap();
    (door, address)
}

/// Everybody here uses this version, from its second epoch on.
pub fn on_the_hostile_version(name: &str) -> Visitor {
    Visitor::new(name).on(VERSION, "family-hostile", epoch(2))
}

pub fn limits() -> Limits {
    Limits {
        request_time: LONG,
        stop_time: LONG,
        restarts: Restarts {
            most: 5,
            within: LONG,
        },
    }
}

/// As in `apps/doorman/src/settings.rs`, which is private to the program. Only the times are longer.
pub fn doorman_limits() -> doorman::Limits {
    doorman::Limits {
        header_bytes: 16 * 1024,
        body_bytes: 1 << 20,
        response_bytes: 5 << 20,
        per_address_connections: 8,
        total_connections: 256,
        identity_timeout: LONG,
        request_timeout: LONG,
        control_timeout: LONG,
    }
}

impl Room {
    pub async fn new(without: &[Defence]) -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        Self::with(live, PLACES, doorman_limits(), without).await
    }

    /// `places`: how many may be in the database at once.
    pub async fn with(
        live: Arc<dyn LiveStore>,
        places: usize,
        limits_of_doorman: doorman::Limits,
        without: &[Defence],
    ) -> Self {
        let has = |defence| !without.contains(&defence);
        let ledger = Arc::new(FakeLedger::default());
        let mut version = built(VERSION);
        version.family = family("family-hostile");
        ledger.save_version(&version).await.unwrap();
        for name in PUPILS {
            let mut machine = on_the_hostile_version(name).machine();
            machine.id = machine_of(name);
            ledger.save_machine(&machine).await.unwrap();
            let change = AccessChange::MoveTo(wish(VERSION));
            let person = person(name);
            let moved = live.change_access(&World::Live, &person, &change, school_time());
            moved.await.unwrap();
        }
        let clock = Arc::new(FakeClock::new(school_time()));
        let checks_with = match has(Defence::TimeInThePass) {
            true => clock.clone(),
            // It stands still while the other one goes on.
            false => Arc::new(FakeClock::new(school_time())),
        };
        let store = Arc::new(Store::new(live.clone(), places, has(Defence::Epoch)));
        let limits_senders = has(Defence::LimitForEachSender);
        store
            .limits_senders
            .store(limits_senders, Ordering::Relaxed);
        let most = if has(Defence::LimitForEachPage) {
            MOST_RUNNING
        } else {
            usize::MAX
        };
        let key = Secret::new([3; 32]);
        let access = Access::new(key, checks_with, ledger, store.clone(), vec![]);
        let access = Arc::new(access.with_most_running(most));

        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone(), None);
        let endpoint: Arc<dyn Site> = if has(Defence::DoormanKey) {
            Arc::new(endpoint)
        } else {
            Arc::new(KeyForAll(endpoint))
        };
        let ((public, _), (data, data_at)) = (door().await, door().await);
        let public = Entrance {
            door: Box::new(public),
            site: Arc::new(Nothing),
        };
        let data = Entrance {
            door: Box::new(data),
            site: endpoint,
        };
        Self {
            live,
            store,
            clock,
            access,
            doorman: open_doorman(data_at, limits_of_doorman, without).await,
            data: data_at,
            shell: Shell::start(public, data, vec![], limits()),
        }
    }

    /// This person's page is open from now on. The answer is its pass.
    pub fn opens(&self, name: &str, page: &str) -> String {
        let mut pass = on_the_hostile_version(name).at(self.clock.now()).pass();
        pass.machine = machine_of(name);
        pass.request = RequestId::new(page).unwrap();
        // Another action for each page, or its saves would count as repeats of the first one's.
        pass.action = action(page);
        let page = ActivePage {
            pass,
            world: World::Live,
            may_write: true,
            form: Some(FormId::new(FORM).unwrap()),
            fixed_time: None,
        };
        self.access.open(page).unwrap().expose().clone()
    }

    /// From this person's machine, with these headers, to the doorman as every machine reaches it.
    pub async fn asks(&self, name: &str, path: &str, headers: &str) -> Option<Got> {
        ask(address(name), self.doorman, &get(path, headers)).await
    }

    /// The same, but past the doorman.
    pub async fn asks_directly(&self, name: &str, path: &str, headers: &str) -> Option<Got> {
        ask(address(name), self.data, &get(path, headers)).await
    }

    /// Save number `step` of the page.
    pub async fn sends_a_message(&self, name: &str, pass: &str, step: usize, text: &str) -> u16 {
        let body = format!(r#"{{"to":"teacher-1","about_pupil":"{name}","text":"{text}"}}"#);
        let request = format!(
            "POST /v1/messages HTTP/1.1\r\nHost: data\r\nConnection: close\r\nX-App-Pass: {pass}\r\n\
             X-App-Form-Id: {FORM}\r\nX-App-Step: {step}\r\nContent-Type: application/json; charset=utf-8\r\n\
             Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let got = ask(address(name), self.doorman, &request).await;
        got.unwrap().status
    }

    /// In the database, read past everything that is attacked.
    pub async fn messages(&self, name: &str) -> Result<Vec<Value>, DataError> {
        let person = person(name);
        let row = self.live.access(&World::Live, &person).await.unwrap();
        let reader = Visitor {
            person,
            version: AppVersion::Main,
            epoch: row.unwrap().epoch(),
            ..Visitor::new(name)
        };
        let (reader, read) = (reader.arrive(), Read::Messages { about_pupil: None });
        let shown = self.live.read(&reader, &read, school_time()).await;
        shown.map(|shown| shown["items"].as_array().unwrap().clone())
    }

    pub async fn closes(self) {
        assert_eq!(self.shell.stop().await, CutOff::default());
    }
}

fn get(path: &str, headers: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: data\r\nConnection: close\r\n{headers}\r\n")
}

async fn open_doorman(
    control: SocketAddr,
    mut limits: doorman::Limits,
    without: &[Defence],
) -> SocketAddr {
    let (door, address) = door().await;
    if without.contains(&Defence::DoormanAsksVirtax) {
        tokio::spawn(trusting_doorman(door, control, DOORMAN.to_owned()));
        return address;
    }
    if without.contains(&Defence::LimitForEachMachine) {
        limits.per_address_connections = limits.total_connections;
    }
    let config = doorman::Config {
        control,
        key: Secret::new(DOORMAN.to_owned()),
        limits,
    };
    tokio::spawn(doorman::serve(door, Arc::new(Addresses), config));
    address
}
