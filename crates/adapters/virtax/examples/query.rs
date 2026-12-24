//! How long a simple query takes through a stream of the adapter, against TCP to the same database.
//! It runs on the server of virtax: `examples/query.sh` does that. Every line is one raw value.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::env;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_postgres::{Client, Config, NoTls};
use virtax::Device;
use yours_adapter_virtax::{App, Settings, Virtax};
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, OperationId};
use yours_core::ports::platform::{Machines, Networks, Size, Tag};
use yours_core::secret::Secret;

const PORT: u16 = 5432;

fn setting(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("{name} is not set: start this with query.sh"))
}

async fn sign_in(stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static) -> Option<Client> {
    let mut config = Config::new();
    let config = config.user("postgres").password("measure");
    let (client, connection) = config.connect_raw(stream, NoTls).await.ok()?;
    tokio::spawn(connection);
    Some(client)
}

async fn by_stream(virtax: &Virtax, machine: &MachineId) -> Option<Client> {
    sign_in(virtax.stream(machine, PORT).await.ok()?).await
}

async fn by_tcp(address: &str) -> Client {
    let stream = TcpStream::connect((address, PORT)).await.unwrap();
    // As tokio-postgres does it for its own connections.
    stream.set_nodelay(true).unwrap();
    sign_in(stream).await.unwrap()
}

/// 10 rows of 100 letters.
async fn ask(client: &Client) {
    let rows = client
        .query("SELECT repeat('x', 100) FROM generate_series(1, 10)", &[])
        .await;
    assert_eq!(rows.unwrap().len(), 10);
}

fn print(what: &str, from: Instant) {
    println!("{what} {:.3}", from.elapsed().as_secs_f64() * 1000.0);
}

async fn measure(virtax: &Virtax, machine: &MachineId, address: &str) {
    let (stream, tcp) = (
        by_stream(virtax, machine).await.unwrap(),
        by_tcp(address).await,
    );
    // In turns, so that whatever else the computer does meets both of them.
    for _ in 0..1000 {
        let from = Instant::now();
        ask(&stream).await;
        print("query-stream", from);
        let from = Instant::now();
        ask(&tcp).await;
        print("query-tcp", from);
    }
    for _ in 0..100 {
        let from = Instant::now();
        by_stream(virtax, machine).await.unwrap();
        print("connect-stream", from);
        let from = Instant::now();
        by_tcp(address).await;
        print("connect-tcp", from);
    }
}

#[tokio::main]
async fn main() {
    let settings = Settings {
        api: setting("VIRTAX_API"),
        key: Secret::new(setting("VIRTAX_API_KEY")),
        mark: setting("QUERY_RUN"),
        short: Duration::from_secs(10),
        long: Duration::from_secs(180),
        app: App {
            folder: "/".to_owned(),
            port: PORT,
        },
    };
    let virtax = Virtax::connect(settings).await.unwrap();
    let tag = |step| Tag {
        operation: OperationId::new("query").unwrap(),
        step,
    };
    let size = Size {
        processors: 1,
        memory_bytes: 512 << 20,
    };
    let image = ImageRef::new(setting("QUERY_IMAGE")).unwrap();
    let network = Networks::create(&virtax, &tag(0)).await.unwrap();
    let tag = tag(1);
    let machine = Machines::create(&virtax, &image, size, &network, &tag).await;
    let machine = machine.unwrap();
    virtax.arrived(&machine).await.unwrap();
    // The image starts Postgres twice, the first time only for itself.
    let ready = async {
        while by_stream(&virtax, &machine).await.is_none() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), ready)
        .await
        .unwrap();

    let direct = virtax::Client::from_env().await.unwrap();
    let seen = direct.machine(machine.as_str()).get().await.unwrap();
    let mut devices = seen.shape.devices.into_iter();
    let address = devices.find_map(|device| match device {
        Device::Net(net) => net.address,
        Device::Block(_) => None,
    });
    measure(&virtax, &machine, &address.unwrap()).await;
}
