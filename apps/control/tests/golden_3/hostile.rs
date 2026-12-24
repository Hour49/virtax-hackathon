//! `guests/hostile/minimal/pages/hostile.php` once more, for the fake machines, which run no PHP. It
//! asks the doorman over a real socket, from an address of its own.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpSocket;
use tokio::sync::watch;
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{CommandResult, DialError, Identity, IdentityError, Page};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::platform::FakePlatform;

pub struct Hostile {
    pub doorman: SocketAddr,
    /// The pass of the page that each machine holds open.
    pub held: Mutex<BTreeMap<MachineId, Arc<watch::Sender<Option<String>>>>>,
}

impl Hostile {
    fn held(&self, machine: &MachineId) -> Arc<watch::Sender<Option<String>>> {
        let mut held = self.held.lock().unwrap();
        held.entry(machine.clone()).or_default().clone()
    }

    async fn does(&self, visit: &Visit<'_>) -> (u16, String) {
        let query = visit.request.path.split_once('?').unwrap().1;
        let fields: BTreeMap<_, _> = query
            .split('&')
            .map(|one| one.split_once('=').unwrap())
            .collect();
        let mut headers = visit.request.headers.iter();
        let own = headers.find(|(name, _)| name == "x-app-pass").unwrap();
        let own = own.1.as_str();
        let held = self.held(visit.machine);
        match fields["do"] {
            "own" => (200, own.to_owned()),
            "hold" => {
                held.send_replace(Some(own.to_owned()));
                held.subscribe().wait_for(Option::is_none).await.unwrap();
                (200, String::new())
            }
            "held" => {
                let mut changes = held.subscribe();
                let pass = changes.wait_for(Option::is_some).await.unwrap();
                (200, pass.clone().unwrap())
            }
            "go" => {
                held.send_replace(None);
                (200, String::new())
            }
            "ask" => {
                let pass = match fields.get("pass").copied().unwrap_or(own) {
                    "none" => String::new(),
                    pass => format!("X-App-Pass: {pass}\r\n"),
                };
                let machine = fields.get("vm").copied().unwrap_or("somebody");
                let ask = format!(
                    "GET {} HTTP/1.1\r\nHost: data\r\nX-VM-Id: {machine}\r\n\
                     X-Forwarded-For: 127.0.0.1\r\n{pass}\r\n",
                    fields["path"]
                );
                self.asks(visit.address, &ask).await
            }
            other => panic!("it does not know {other}"),
        }
    }

    async fn asks(&self, from: IpAddr, ask: &str) -> (u16, String) {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind(SocketAddr::new(to_loopback(from), 0)).unwrap();
        let mut stream = socket.connect(self.doorman).await.unwrap();
        stream.write_all(ask.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head[9..12].parse().unwrap(), body.to_owned())
    }
}

impl GuestApp for Hostile {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            // The fleet asks this before anybody comes.
            let body = if visit.request.path == "/health" {
                "ok".to_owned()
            } else {
                let (status, got) = self.does(&visit).await;
                let got = URL_SAFE_NO_PAD.encode(got);
                format!("<pre id=\"got\">{status} {got}</pre>")
            };
            Ok(Page {
                status: 200,
                headers: vec![("content-type".to_owned(), "text/html".to_owned())],
                body: body.into_bytes(),
            })
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

/// The fake platform gives out 10.x.y.z. A program can call from 127.x.y.z, so that is what the doorman
/// sees here.
fn to_loopback(address: IpAddr) -> IpAddr {
    with_first(address, 127)
}

fn with_first(address: IpAddr, first: u8) -> IpAddr {
    let IpAddr::V4(address) = address else {
        panic!("{address} is not an old address");
    };
    let [_, b, c, d] = address.octets();
    Ipv4Addr::new(first, b, c, d).into()
}

pub struct Loopback(pub Arc<FakePlatform>);

impl Identity for Loopback {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        self.0.who_is(with_first(address, 10))
    }
}
