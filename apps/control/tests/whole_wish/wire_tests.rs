//! `wire.rs`, the stand-in for the doorman: pages run at the same time, and each data request has the machine that it
//! comes from. Two addresses of this computer are the containers here. It needs no Docker.

use crate::wire::Line;
use control::shell::data::MACHINE_HEADER;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::Barrier;
use tokio::time::timeout;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Method, PageRequest};
use yours_testkit::guest::{Inside, Visit};

const ONE: IpAddr = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
const OTHER: IpAddr = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2));
/// Only for a line that lets nobody through while somebody else waits: it would hang for ever.
const HANGS: Duration = Duration::from_secs(10);

async fn head_of(stream: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        assert_ne!(stream.read_buf(&mut bytes).await.unwrap(), 0);
    }
    String::from_utf8(bytes).unwrap().to_lowercase()
}

/// In the place of `control`: it says which machine the line has named. All that `together` counts have to be here first.
async fn names_the_machine(door: TcpListener, together: Option<Arc<Barrier>>) {
    while let Ok((mut line, _)) = door.accept().await {
        let together = together.clone();
        tokio::spawn(async move {
            let head = head_of(&mut line).await;
            if let Some(together) = together {
                together.wait().await;
            }
            let its = format!("{MACHINE_HEADER}: ").to_lowercase();
            let name = head.lines().find_map(|line| line.strip_prefix(&its));
            let answer = format!("HTTP/1.1 200 OK\r\n\r\n{}", name.unwrap());
            line.write_all(answer.as_bytes()).await.unwrap();
        });
    }
}

/// The app in a container: each page asks for data with this method, and shows what it hears.
async fn shows_it(
    door: TcpListener,
    data: SocketAddr,
    method: &'static str,
    together: Option<Arc<Barrier>>,
) {
    let own = door.local_addr().unwrap().ip();
    while let Ok((mut browser, _)) = door.accept().await {
        let together = together.clone();
        tokio::spawn(async move {
            head_of(&mut browser).await;
            if let Some(together) = together {
                together.wait().await;
            }
            let socket = TcpSocket::new_v4().unwrap();
            socket.bind(SocketAddr::new(own, 0)).unwrap();
            let mut data = socket.connect(data).await.unwrap();
            let asks = format!("{method} /v1/me.get HTTP/1.1\r\nhost: data\r\n\r\n");
            data.write_all(asks.as_bytes()).await.unwrap();
            let mut said = String::new();
            data.read_to_string(&mut said).await.unwrap();
            let name = said.split_once("\r\n\r\n").unwrap().1;
            let page = format!("HTTP/1.0 200 OK\r\n\r\n{name}");
            browser.write_all(page.as_bytes()).await.unwrap();
        });
    }
}

struct Stage {
    line: Arc<Line>,
    data: SocketAddr,
}

impl Stage {
    async fn new(control: Option<Arc<Barrier>>) -> Self {
        let door = TcpListener::bind((ONE, 0)).await.unwrap();
        let line = Arc::<Line>::default();
        line.asks_at(door.local_addr().unwrap());
        tokio::spawn(names_the_machine(door, control));
        let door = TcpListener::bind((ONE, 0)).await.unwrap();
        let data = door.local_addr().unwrap();
        tokio::spawn(line.clone().serve(door));
        Self { line, data }
    }

    async fn container(
        &self,
        at: IpAddr,
        method: &'static str,
        together: Option<Arc<Barrier>>,
    ) -> SocketAddr {
        let door = TcpListener::bind((at, 0)).await.unwrap();
        let address = door.local_addr().unwrap();
        tokio::spawn(shows_it(door, self.data, method, together));
        address
    }

    /// What the page shows: the machine that its question for data had.
    async fn visits(&self, app: SocketAddr, machine: &str) -> String {
        let (machine, inside) = (MachineId::new(machine).unwrap(), Mutex::<Inside>::default());
        let request = PageRequest {
            method: Method::Get,
            path: "/".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        let visit = Visit {
            machine: &machine,
            address: app.ip(),
            request: &request,
            inside: &inside,
        };
        String::from_utf8(self.line.asks(app, &visit).await.body).unwrap()
    }
}

#[tokio::test]
async fn two_pages_of_one_machine_run_at_the_same_time() {
    let stage = Stage::new(None).await;
    // Each page waits for the other one.
    let both = Some(Arc::new(Barrier::new(2)));
    let app = stage.container(ONE, "GET", both).await;
    let pages = async { tokio::join!(stage.visits(app, "ada"), stage.visits(app, "ada")) };
    let pages = timeout(HANGS, pages).await;
    let pages = pages.expect("one page waits until the other one is over");
    assert_eq!(pages, ("ada".to_owned(), "ada".to_owned()));
}

#[tokio::test]
async fn pages_of_two_containers_run_at_the_same_time_and_each_asks_as_its_own_machine() {
    let stage = Stage::new(None).await;
    let both = Some(Arc::new(Barrier::new(2)));
    let one = stage.container(ONE, "GET", both.clone()).await;
    let other = stage.container(OTHER, "GET", both).await;
    let pages = async { tokio::join!(stage.visits(one, "ada"), stage.visits(other, "ben")) };
    let pages = timeout(HANGS, pages).await;
    let pages = pages.expect("one page waits until the other one is over");
    assert_eq!(pages, ("ada".to_owned(), "ben".to_owned()));
}

/// Machines with the same files share a container, so its address says only one name at a time.
#[tokio::test]
async fn two_machines_in_one_container_take_turns() {
    let stage = Stage::new(None).await;
    let app = stage.container(ONE, "GET", None).await;
    let pages = tokio::join!(
        stage.visits(app, "ada"),
        stage.visits(app, "ben"),
        stage.visits(app, "ada"),
        stage.visits(app, "ben")
    );
    assert_eq!(pages.0, "ada");
    assert_eq!(pages.1, "ben");
    assert_eq!(pages.2, "ada");
    assert_eq!(pages.3, "ben");
}

#[tokio::test]
async fn saves_that_are_open_at_the_same_time_are_counted() {
    // The answers wait until both saves are here.
    let stage = Stage::new(Some(Arc::new(Barrier::new(2)))).await;
    let app = stage.container(ONE, "POST", None).await;
    let pages = async { tokio::join!(stage.visits(app, "ada"), stage.visits(app, "ada")) };
    timeout(HANGS, pages).await.unwrap();
    assert_eq!(stage.line.most_saves_at_once(), 2);
    assert_eq!(stage.line.most_saves_at_once(), 0);

    // A read is no save.
    let stage = Stage::new(None).await;
    let app = stage.container(ONE, "GET", None).await;
    stage.visits(app, "ada").await;
    assert_eq!(stage.line.most_saves_at_once(), 0);
}
