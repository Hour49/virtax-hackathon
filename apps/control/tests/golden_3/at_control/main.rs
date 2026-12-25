//! Golden path 3 at the real `control`. `live-start.sh` calls it, with the profile and the secrets of
//! that `control`:
//!
//! - `puts-in`: the hostile guest becomes the version of two people. `control` must not run then: this
//!   writes into its ledger and its database, as the wish builder will do from inside.
//! - `attacks ADDRESS`: the scenes at the running `control`, which has all its defences.
//! - `switches`: every scene, with one defence after the other off. `control` has no switches, so this
//!   takes its place, on the same machines, ledger and database.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../scenes.rs"]
mod scenes;
#[path = "../switches.rs"]
mod switches;
#[path = "../town.rs"]
mod town;
#[path = "../versions.rs"]
mod versions;

use control::shell::settings::{Outside, Real, Settings};
use control::wiring::databases::Databases;
use control::wiring::live::{self, Live};
use control::wiring::system::SystemIds;
use scenes::Town;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use town::Doors;
use yours_adapter_postgres::v1::Postgres;
use yours_core::machine::Purpose;
use yours_core::ports::connections::Connections;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::system::Ids;
use yours_core::serves::World;
use yours_fleet::machines;

/// The same machines, ledger and database as `control` has with this profile.
async fn opens(real: &Real) -> Live {
    let marked = live::marked(real).await.unwrap();
    let virtax = Arc::new(live::virtax(&marked).await.unwrap());
    let store = Arc::new(Postgres::on_machines(Arc::new(Databases {
        streams: virtax.clone(),
        password: real.database_password.clone(),
    })));
    let settings = machines::Settings {
        // Both forks are started before anybody opens a page, so nobody waits for it.
        answer_within: Duration::from_secs(60),
        ..machines::Settings::default()
    };
    let live = Live::new(store, &real.ledger_file, virtax, settings).await;
    let live = live.unwrap();
    let rows = live.ledger.machines().await.unwrap();
    let mut databases = rows
        .iter()
        .filter(|row| row.world == World::Live && row.purpose == Purpose::Database);
    let machine = &databases.next().unwrap().id;
    let connected = Connections::connect(&*live.store, &World::Live, machine).await;
    connected.unwrap();
    live
}

async fn plays(settings: &Settings, real: &Real) -> bool {
    let live = opens(real).await;
    let doors = Doors {
        public: TcpListener::bind("127.0.0.1:0").await.unwrap(),
        // Where the doorman finds `control`.
        data: TcpListener::bind(settings.data_address).await.unwrap(),
    };
    let mut pass_key = [0; 32];
    pass_key[..16].copy_from_slice(&SystemIds.random());
    pass_key[16..].copy_from_slice(&SystemIds.random());
    let (key, release) = (real.doorman_key.clone(), real.release.clone());
    let (town, switches, shell) = town::open(
        live.ports(Arc::new(yours_testkit::updates::FakeReleases::default())),
        doors,
        key,
        pass_key,
        release,
    )
    .await;
    let is_good = scenes::prints(&town.plays_every_scene(&switches).await);
    shell.stop().await;
    is_good
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let [profile, what @ ..] = &arguments[..] else {
        panic!("start this with live-start.sh")
    };
    let text = std::fs::read_to_string(profile).unwrap();
    let settings = Settings::read(&text, &|name| std::env::var_os(name)).unwrap();
    let Outside::Real(real) = &settings.outside else {
        panic!("only the live profile")
    };
    let is_good = match what {
        ["puts-in"] => {
            let live = opens(real).await;
            let base = live.ledger.base(&real.release).await.unwrap().unwrap();
            versions::put_in(&live, &base.point).await;
            true
        }
        ["attacks", address] => {
            let public: std::net::SocketAddr = address.parse().unwrap();
            let host = format!("{}:{}", settings.host, public.port());
            let town = Town {
                public,
                host,
                contract: "v1",
            };
            scenes::prints(&town.plays_with_every_defence().await)
        }
        ["switches"] => plays(&settings, real).await,
        other => panic!("not {other:?}"),
    };
    if is_good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
