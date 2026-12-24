//! The first thing that a new fork asks the doorman. `first-call.sh` starts this: it needs the doorman.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{adapter, direct, machine, operation, point, settings, tag};
use std::env;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use virtax::Device;
use yours_adapter_virtax::Virtax;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::{MachineId, PointId};
use yours_core::ports::guest::{DialError, Dialer, Limits, Method, PageRequest, Workspace};
use yours_core::ports::platform::{Machines, Networks, Points};

const ROUNDS: usize = 10;
const AT_ONCE: usize = 5;
/// The page waits 4 seconds for the connection and 4 for the answer, as long as the class app does.
const PAGE: Limits = Limits {
    time: Duration::from_secs(10),
    bytes: 1 << 20,
};
/// One question to the health page, as `crates/fleet` asks it.
const HEALTH: Limits = Limits {
    time: Duration::from_millis(300),
    bytes: 64 << 10,
};

/// Says which addresses the machine has, and then what the doorman answered.
const FIRST: &str = r#"<?php
$own = [];
foreach (net_get_interfaces() as $name => $card) {
    foreach ($card['unicast'] ?? [] as $one) {
        if ($name !== 'lo' && ($one['family'] ?? 0) === 2) { $own[] = $one['address']; }
    }
}
$data = parse_url(getenv('APP_DATA_URL'), PHP_URL_HOST);
$line = @stream_socket_client("tcp://$data:80", $code, $why, 4);
if ($line === false) {
    $said = "no connection: $why";
} else {
    stream_set_timeout($line, 4);
    fwrite($line, "GET /first HTTP/1.1\r\nHost: data\r\nX-App-Pass: none\r\nConnection: close\r\n\r\n");
    $all = (string) stream_get_contents($line);
    $said = $all === '' ? 'no answer' : substr($all, 9, 3) . ' ' . substr(strrchr($all, "\n"), 1);
}
echo implode('+', $own), '|', $said;
"#;

/// Takes the place of `control`: its answer is the machine that the doorman names.
async fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    let mut asked = Vec::new();
    while !asked.ends_with(b"\r\n\r\n") {
        if stream.read_buf(&mut asked).await? == 0 {
            return Ok(());
        }
    }
    let asked = String::from_utf8_lossy(&asked).into_owned();
    let mut headers = asked.lines().filter_map(|line| line.split_once(": "));
    let named = headers.find(|(name, _)| name.eq_ignore_ascii_case("x-vm-id"));
    let machine = named.map_or("nobody", |(_, value)| value);
    let length = machine.len();
    let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{machine}");
    stream.write_all(answer.as_bytes()).await
}

fn get(path: &str) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: vec![],
        body: vec![],
    }
}

/// What the page said: the machine's addresses, and what came back.
async fn ask(virtax: &Virtax, machine: &MachineId) -> (String, String) {
    match virtax.send(machine, &get("/first.php"), PAGE).await {
        Ok(page) => {
            let text = String::from_utf8_lossy(&page.body).into_owned();
            let parts = text.split_once('|');
            let (own, said) = parts.expect("the page says two things");
            (own.to_owned(), said.to_owned())
        }
        Err(error) => ("?".to_owned(), format!("no page: {error}")),
    }
}

/// How often it had to be asked, and how many of these questions had no answer although somebody listened. A start has
/// only two short questions (`crates/fleet/src/machines/steps.rs`), so the third one that hangs costs 10 seconds.
async fn healthy(virtax: &Virtax, machine: &MachineId) -> (usize, usize) {
    let (mut asked, mut unanswered) = (1, 0);
    let answers = async {
        loop {
            let next = tokio::time::Instant::now() + HEALTH.time;
            match virtax.send(machine, &get("/health"), HEALTH).await {
                Ok(page) => {
                    assert_eq!(page.status, 200);
                    break;
                }
                Err(DialError::NotReached { .. }) => {}
                Err(DialError::NoAnswer { .. } | DialError::TooLarge) => unanswered += 1,
            }
            asked += 1;
            tokio::time::sleep_until(next).await;
        }
    };
    let answers = tokio::time::timeout(Duration::from_secs(30), answers);
    answers.await.expect("the app starts");
    (asked, unanswered)
}

async fn address(client: &virtax::Client, machine: &MachineId) -> String {
    let seen = client.machine(machine.as_str()).get().await.unwrap();
    let mut devices = seen.shape.devices.into_iter();
    let address = devices.find_map(|device| match device {
        Device::Net(net) => net.address,
        Device::Block(_) => None,
    });
    address.expect("a machine that runs has an address")
}

struct Fork {
    machine: MachineId,
    unanswered: usize,
    first: String,
    second: String,
}

/// A fork as `crates/fleet` makes it, and its first page right after the health page answered.
async fn fork(virtax: Virtax, client: virtax::Client, point: PointId) -> Fork {
    let op = operation();
    let network = Networks::create(&virtax, &tag(&op, 0)).await.unwrap();
    let boot = virtax.copy_boot_disk(&point, &tag(&op, 1)).await.unwrap();
    let machine = virtax
        .start_from(&point, &boot, &network, &tag(&op, 2))
        .await;
    let machine = machine.unwrap();
    virtax.arrived(&machine).await.unwrap();
    let runs = Instant::now();
    let (asked, unanswered) = healthy(&virtax, &machine).await;
    let healthy = runs.elapsed().as_millis();
    let (from, first) = ask(&virtax, &machine).await;
    let took = runs.elapsed().as_millis() - healthy;
    let own = address(&client, &machine).await;
    let (_, second) = ask(&virtax, &machine).await;
    eprintln!(
        "{machine}: healthy {healthy} ms after running (asked {asked}, no answer {unanswered}), \
         first call after {took} ms: {first}, from {from}, own address {own}, second call: {second}"
    );
    Machines::remove(&virtax, &machine).await.unwrap();
    Fork {
        machine,
        unanswered,
        first,
        second,
    }
}

/// A new fork wakes up with the address of the machine that it was copied from. The health page goes
/// through virtax's tunnel, by the machine's ID, so its answer doesn't say that this is over. The
/// second call shows that the way itself works: only then is a lost first one the fault we look for.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax and the doorman: use first-call.sh"]
async fn the_first_call_of_a_new_fork_arrives() {
    let control = env::var("YOURS_LIVE_CONTROL").expect("start this with first-call.sh");
    let control = TcpListener::bind(control).await.unwrap();
    tokio::spawn(async move {
        loop {
            let (stream, _) = control.accept().await.unwrap();
            tokio::spawn(answer(stream));
        }
    });

    let (virtax, client, op) = (adapter().await, direct().await, operation());
    let mut patient = settings();
    // Most of it is the fetch of the new image, as in live_image.rs.
    patient.long = Duration::from_secs(300);
    let patient = Virtax::connect(patient).await.unwrap();
    let (source, _) = machine(&patient, &op).await;
    healthy(&virtax, &source).await;
    let page = [SourceFile {
        path: FilePath::new("public/first.php").unwrap(),
        content: FIRST.as_bytes().to_vec(),
    }];
    virtax.write(&source, &page).await.unwrap();
    // PHP has compiled the page before the point is taken, so that a fork loses no time with it.
    let (from, said) = ask(&virtax, &source).await;
    assert_eq!(said, format!("200 {source}"), "from {from}");
    eprintln!("{source}: the forks are copied from it, own address {from}");
    let point = point(&virtax, &op, &source).await;

    let mut forks = Vec::new();
    for _ in 0..ROUNDS {
        let round: Vec<_> = (0..AT_ONCE)
            .map(|_| tokio::spawn(fork(virtax.clone(), client.clone(), point.clone())))
            .collect();
        for one in round {
            forks.push(one.await.unwrap());
        }
    }
    let right = |fork: &Fork, said: &str| said == format!("200 {}", fork.machine);
    let arrived = forks.iter().filter(|fork| right(fork, &fork.first)).count();
    eprintln!("{arrived} of {} first calls arrived", forks.len());
    let most = forks
        .iter()
        .map(|fork| fork.unanswered)
        .max()
        .unwrap_or_default();
    eprintln!("health questions without an answer: at most {most} for one fork");
    let ways = forks.iter().all(|fork| right(fork, &fork.second));
    assert!(ways, "a second call failed, so this run says nothing");
    assert_eq!(arrived, forks.len(), "first calls were lost");
}
