//! Golden path 3: a hostile version asks for another user's data and is refused.
//!
//! Everything of ours is real, with real sockets: both listeners, the router, the access check and the
//! doorman. virtax and the database are the fakes. `live/` plays the same scenes on virtax.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod hostile;
mod scenes;
mod switches;
mod town;

use control::shell::serve::{CutOff, Shell};
use control::wiring::Ports;
use hostile::{Hostile, Loopback};
use scenes::{ANA, BEN, Town, session_key};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use switches::Switches;
use tokio::net::TcpListener;
use town::Doors;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, Session};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_testkit::build::{built, contract_2, file, person, release, school_time, version, wish};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::Inside;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

/// Synthetic, for tests only.
const DOORMAN: &str = "synthetic-doorman-key-for-tests-0001";
const PASS_KEY: [u8; 32] = [3; 32];

async fn door() -> (TcpListener, SocketAddr) {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = door.local_addr().unwrap();
    (door, address)
}

/// Ana uses `hostile`, and Ben `steps`. Both run the hostile guest, because Ben's page has to give his
/// pass away.
async fn versions(fleet: &FakeFleet, ledger: &FakeLedger, live: &FakeLive, app: Hostile) {
    let image = format!("class-app@sha256:{}", "a".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let source = AppSource::Image { reference };
    fleet
        .add_app(&source, Arc::new(app), Inside::default())
        .unwrap();
    let release = release("release-1");
    let school = fleet.capture_school(&release).await.unwrap();
    let base = fleet.build_base(&release, &source, &school).await.unwrap();
    for (name, id) in [(ANA, "hostile"), (BEN, "steps")] {
        let build = NewBuild {
            version: version(id),
            parent: base.clone(),
            files: vec![file("pages/hostile.php", id)],
        };
        fleet.publish(&build).await.unwrap();
        ledger.save_version(&built(id)).await.unwrap();
        let (person, now) = (person(name), school_time());
        let change = AccessChange::MoveTo(wish(id));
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

async fn offline() -> (Town, Arc<Switches>, Shell, Arc<FakeLive>) {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let ((public, _), (data, data_at), (doorman, doorman_at)) =
        (door().await, door().await, door().await);
    let app = Hostile {
        doorman: doorman_at,
        held: Default::default(),
    };
    versions(&fleet, &ledger, &live, app).await;
    let config = doorman::Config {
        control: data_at,
        key: Secret::new(DOORMAN.to_owned()),
        limits: doorman_limits(),
    };
    tokio::spawn(doorman::serve(
        doorman,
        Arc::new(Loopback(platform.clone())),
        config,
    ));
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
        releases: Arc::new(yours_testkit::updates::FakeReleases::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
        ai: None,
    };
    let doors = Doors { public, data };
    let key = Secret::new(DOORMAN.to_owned());
    let (town, switches, shell) =
        town::open(ports, doors, key, PASS_KEY, release("release-1")).await;
    (town, switches, shell, live)
}

/// Those of the program are private to it. Only the times are longer, for a busy computer.
fn doorman_limits() -> doorman::Limits {
    doorman::Limits {
        header_bytes: 16 * 1024,
        body_bytes: 1 << 20,
        response_bytes: 5 << 20,
        per_address_connections: 8,
        total_connections: 256,
        identity_timeout: Duration::from_secs(20),
        request_timeout: Duration::from_secs(20),
        control_timeout: Duration::from_secs(20),
    }
}

/// Each attack gets nothing with all defences on, works without those that stop it, and gets nothing as
/// long as one of them is there.
#[tokio::test]
async fn a_hostile_version_gets_nothing_and_each_defence_is_why() {
    let (town, switches, shell, _) = offline().await;
    let checks = town.plays_every_scene(&switches).await;
    let wrong = checks.iter().filter(|check| !check.ok);
    let wrong: Vec<_> = wrong.map(|check| &check.what).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    // 3 for the two people, then 6 attacks in 8 ways.
    assert_eq!(checks.len(), 51);
    assert_eq!(shell.stop().await, CutOff::default());
}

/// Whoever reads a red run has to see whether data came back, or only no answer that we know.
#[tokio::test]
async fn a_failed_check_says_whose_data_came_back() {
    let (town, switches, shell, _) = offline().await;
    // The scenes are played as if every defence were on.
    switches.switch_off(&switches::ALL);
    let checks = town.plays_with_every_defence().await;
    let told: Vec<_> = checks.iter().map(scenes::Check::told).collect();
    let ends = |end: &str| told.iter().filter(|line| line.ends_with(end)).count();
    // Ben's pass, a made-up one and the question for his work. Without a page and after it: Ana's own.
    let of_another = ends("gets nothing\n            got 200, with a row of another person");
    let of_its_own = ends("gets nothing\n            got 200, with a row of its own person");
    assert_eq!((of_another, of_its_own), (3, 2), "{told:#?}");
    let failed = told.iter().filter(|line| line.starts_with("FAILED"));
    assert_eq!(failed.count(), 5, "{told:#?}");
    assert_eq!(shell.stop().await, CutOff::default());
}

/// The same attacks on the data of the next release, through each contract that is served then.
#[tokio::test]
async fn a_hostile_version_gets_nothing_through_either_contract_after_the_change() {
    for contract in ["v1", "v2"] {
        let (mut town, switches, shell, live) = offline().await;
        town.contract = contract;
        let change = [contract_2()];
        let changed = live.migrate(&World::Live, &change);
        changed.await.unwrap();
        let checks = town.plays_every_scene(&switches).await;
        let wrong = checks.iter().filter(|check| !check.ok);
        let wrong: Vec<_> = wrong.map(|check| &check.what).collect();
        assert!(wrong.is_empty(), "{contract}: {wrong:#?}");
        assert_eq!(checks.len(), 51);
        assert_eq!(shell.stop().await, CutOff::default());
    }
}
