//! Golden path 3 with the real parts: virtax, the fleet, SQLite and Postgres. `live.sh` starts it with
//! everything it needs, and removes everything after it.
//!
//! With `rehearse`, only virtax is a fake, and the doorman runs in here. It shows that the program works
//! before somebody books the server. It shows nothing about virtax.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../hostile.rs"]
mod hostile;
#[path = "../scenes.rs"]
mod scenes;
#[path = "../switches.rs"]
mod switches;
#[path = "../town.rs"]
mod town;
#[path = "../versions.rs"]
mod versions;

use control::shell::settings::Virtax;
use control::wiring::live::{self, Live, Platform};
use control::wiring::system::SystemIds;
use hostile::{Hostile, Loopback};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use town::Doors;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{OperationId, PointId};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::platform::{Machines, Networks, Tag};
use yours_core::ports::system::Ids;
use yours_core::secret::Secret;
use yours_fleet::machines;
use yours_testkit::build::release;
use yours_testkit::guest::Inside;
use yours_testkit::platform::FakePlatform;

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: start this with live.sh"))
}

struct Program<P> {
    platform: Arc<P>,
    image: ImageRef,
    live: Live,
}

impl<P: Platform> Program<P> {
    async fn new(platform: Arc<P>) -> Self {
        let url = Secret::new(setting("GOLDEN3_DATABASE_URL"));
        let store = live::database(&url).await.unwrap();
        let settings = machines::Settings {
            // Both forks are started before anybody opens a page, so nobody waits for it.
            answer_within: Duration::from_secs(120),
            ..machines::Settings::default()
        };
        let ledger = PathBuf::from(setting("GOLDEN3_LEDGER"));
        let live = Live::new(store, &ledger, platform.clone(), settings).await;
        Self {
            platform,
            image: ImageRef::new(setting("GOLDEN3_IMAGE")).unwrap(),
            live: live.unwrap(),
        }
    }

    /// The fleet wants a point of a test school with every release, and W2-5 will make it. No scene here
    /// uses one, so a point of the app stands in.
    async fn school(&self) -> PointId {
        let platform = self.platform.as_ref();
        let operation = OperationId::random(&SystemIds);
        let tag = |step| Tag {
            operation: operation.clone(),
            step,
        };
        let size = self.live.fleet.settings().app;
        let network = Networks::create(platform, &tag(0)).await.unwrap();
        let machine = Machines::create(platform, &self.image, size, &network, &tag(1)).await;
        let machine = machine.unwrap();
        platform.arrived(&machine).await.unwrap();
        let point = platform.capture(&machine, &tag(2)).await.unwrap();
        platform.ready(&point).await.unwrap();
        Machines::remove(platform, &machine).await.unwrap();
        point
    }
}

/// `true` if every line is as it should be.
async fn play<P: Platform>(platform: Arc<P>, data: TcpListener) -> bool {
    let program = Program::new(platform).await;
    let app = AppSource::Image {
        reference: program.image.clone(),
    };
    let (fleet, school) = (&program.live.fleet, program.school().await);
    let base = fleet.build_base(&release("release-1"), &app, &school).await;
    versions::put_in(&program.live, &base.unwrap()).await;
    let doors = Doors {
        public: TcpListener::bind("127.0.0.1:0").await.unwrap(),
        data,
    };
    let mut pass_key = [0; 32];
    pass_key[..16].copy_from_slice(&SystemIds.random());
    pass_key[16..].copy_from_slice(&SystemIds.random());
    let key = Secret::new(setting("GOLDEN3_DOORMAN_KEY"));
    let release = release("release-1");
    let (town, switches, shell) = town::open(
        program
            .live
            .ports(Arc::new(yours_testkit::updates::FakeReleases::default())),
        doors,
        key,
        pass_key,
        release,
    )
    .await;
    let is_good = scenes::prints(&town.plays_every_scene(&switches).await);
    let cut_off = shell.stop().await;
    println!("        stopped, {} requests cut off", cut_off.requests);
    is_good
}

async fn on_virtax(data: TcpListener) -> bool {
    let settings = Virtax {
        api: setting("VIRTAX_API"),
        key: Secret::new(setting("VIRTAX_API_KEY")),
        mark: setting("GOLDEN3_MARK"),
        // As in profiles/live.json: the first disk from a new image took up to 146 seconds.
        long: Duration::from_secs(300),
    };
    play(Arc::new(live::virtax(&settings).await.unwrap()), data).await
}

async fn rehearse(data: TcpListener) -> bool {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let app = Hostile {
        doorman: door.local_addr().unwrap(),
        held: Default::default(),
    };
    let platform = Arc::new(FakePlatform::default());
    let image = ImageRef::new(setting("GOLDEN3_IMAGE")).unwrap();
    platform.add_image(&image, Arc::new(app), Inside::default());
    let time = Duration::from_secs(20);
    let config = doorman::Config {
        control: data.local_addr().unwrap(),
        key: Secret::new(setting("GOLDEN3_DOORMAN_KEY")),
        limits: doorman::Limits {
            header_bytes: 16 * 1024,
            body_bytes: 1 << 20,
            response_bytes: 5 << 20,
            per_address_connections: 8,
            total_connections: 256,
            identity_timeout: time,
            request_timeout: time,
            control_timeout: time,
        },
    };
    let identity = Arc::new(Loopback(platform.clone()));
    tokio::spawn(doorman::serve(door, identity, config));
    play(platform, data).await
}

#[tokio::main]
async fn main() -> ExitCode {
    let data = TcpListener::bind(setting("GOLDEN3_DATA")).await.unwrap();
    let worked = match std::env::args().nth(1).as_deref() {
        None => on_virtax(data).await,
        Some("rehearse") => rehearse(data).await,
        Some(other) => panic!("not {other:?}: nothing or `rehearse`"),
    };
    if worked {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
