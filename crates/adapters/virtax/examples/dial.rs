//! Measures two ways to send a page request to a machine: virtax's tunnel, and TCP to the machine's
//! address. It must run on the server itself, because only the server reaches the addresses:
//! `examples/dial.sh` does that. Every line that it prints is one raw value.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm
)]

use std::env;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_stream::StreamExt;
use virtax::{Bytes, Client, Device, Egress, MachineId, Net, Size, TunnelTo};

const ASK: &[u8] = b"GET /app.css HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
const LABEL: &str = "yours-dial";
/// The first tries to a new fork, as spec 01 says.
const SHORT: Duration = Duration::from_millis(20);

fn is_whole(answer: &[u8]) -> bool {
    answer.starts_with(b"HTTP/1.1 200") && answer.ends_with(b"\n")
}

async fn by_tunnel(client: &Client, machine: &MachineId) -> bool {
    let to = TunnelTo::Port {
        port: 80,
        address: None,
    };
    let sent = tokio_stream::once(ASK.to_vec()).chain(tokio_stream::pending());
    let Ok(mut answer) = client.machine(machine).tunnel(to, sent).await else {
        return false;
    };
    let mut all = Vec::new();
    while let Some(Ok(part)) = answer.next().await {
        all.extend(part);
    }
    is_whole(&all)
}

async fn by_tcp(address: &str, connect: Duration) -> bool {
    let Ok(Ok(mut stream)) = timeout(connect, TcpStream::connect((address, 80))).await else {
        return false;
    };
    let mut all = Vec::new();
    stream.write_all(ASK).await.is_ok()
        && stream.read_to_end(&mut all).await.is_ok()
        && is_whole(&all)
}

async fn address(client: &Client, machine: &MachineId) -> String {
    let machine = client.machine(machine).get().await.unwrap();
    let mut devices = machine.shape.devices.into_iter();
    let address = devices.find_map(|device| match device {
        Device::Net(net) => net.address,
        Device::Block(_) => None,
    });
    address.unwrap()
}

fn print(what: &str, from: Instant) {
    println!("{what} {:.3}", from.elapsed().as_secs_f64() * 1000.0);
}

async fn net(client: &Client, run: &str) -> Net {
    let network = client.networks().create().label(LABEL, run).await.unwrap();
    Net::new("eth0", network.id).egress(Egress::Nothing)
}

/// How long after "running" the first whole answer is there.
async fn first_answers(client: &Client, run: &str, source: &MachineId) {
    let point = client.machine(source).capture().label(LABEL, run).wait();
    let point = point.await.unwrap();
    for number in 0..12 {
        let boot = point.disk("boot").unwrap();
        let boot = client.disk(boot).copy().label(LABEL, run).wait();
        let boot = boot.await.unwrap().id;
        let fork = client.machines().create_from_point(&point.id, boot);
        let fork = fork.net(net(client, run).await).label(LABEL, run).wait();
        let fork = fork.await.unwrap().machine().id.clone();
        let from = Instant::now();
        let mut tries = 1;
        if number % 2 == 0 {
            while !by_tunnel(client, &fork).await {
                tries += 1;
                tokio::time::sleep(SHORT).await;
            }
            print(&format!("fork-tunnel tries={tries}"), from);
        } else {
            let address = address(client, &fork).await;
            while !by_tcp(&address, SHORT).await {
                tries += 1;
            }
            print(&format!("fork-tcp tries={tries}"), from);
        }
        client.machine(&fork).stop().force().wait().await.unwrap();
    }
}

#[tokio::main]
async fn main() {
    let run = env::var("DIAL_RUN").unwrap();
    let client = Client::from_env().await.unwrap();
    let disk = client.disks().from_image(env::var("DIAL_IMAGE").unwrap());
    let disk = disk.label(LABEL, &run).wait().await.unwrap().id;
    let size = Size::new(1, Bytes::mib(256));
    let machine = client.machines().create_oci(disk, size);
    let machine = machine.net(net(&client, &run).await).label(LABEL, &run);
    let machine = machine.wait().await.unwrap().machine().id.clone();
    while !by_tunnel(&client, &machine).await {
        tokio::time::sleep(SHORT).await;
    }

    let known = address(&client, &machine).await;
    let second = Duration::from_secs(1);
    // In turns, so that whatever else the computer does meets all of them.
    for _ in 0..200 {
        let from = Instant::now();
        assert!(by_tunnel(&client, &machine).await);
        print("tunnel", from);
        let from = Instant::now();
        assert!(by_tcp(&known, second).await);
        print("tcp", from);
        let from = Instant::now();
        assert!(by_tcp(&address(&client, &machine).await, second).await);
        print("tcp-after-lookup", from);
    }
    first_answers(&client, &run, &machine).await;
}
