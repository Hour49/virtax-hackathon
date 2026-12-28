//! `control` with the switches in front of its data endpoint. Everything outside of it comes from the
//! caller: the fakes, or virtax and Postgres.

use crate::scenes::Town;
use crate::switches::Switches;
use control::router;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::Public;
use control::wiring::{Mounted, Ports, mount};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use yours_core::ids::ReleaseId;
use yours_core::secret::Secret;

pub struct Doors {
    pub public: TcpListener,
    pub data: TcpListener,
}

pub async fn open(
    ports: Ports,
    doors: Doors,
    doorman_key: Secret<String>,
    pass_key: [u8; 32],
    release: ReleaseId,
) -> (Town, Arc<Switches>, Shell) {
    let public = doors.public.local_addr().unwrap();
    let host = format!("localhost:{}", public.port());
    let (live, clock) = (ports.live.clone(), ports.clock.clone());
    let settings = router::Settings::new("http", &host);
    let Mounted {
        access,
        sites,
        work,
        ..
    } = mount(ports, settings, vec![], pass_key).await.unwrap();
    let switches = Arc::new(Switches {
        inner: DataEndpoint::new(doorman_key, access.clone(), None),
        access,
        key: Secret::new(pass_key),
        live,
        release,
        clock,
        off: Default::default(),
        last: Default::default(),
    });
    let shell = Shell::start(
        Entrance {
            door: Box::new(doors.public),
            site: Arc::new(Public::new("localhost", sites)),
        },
        Entrance {
            door: Box::new(doors.data),
            site: switches.clone(),
        },
        work,
        limits(),
    );
    let town = Town {
        public,
        host,
        contract: "v1",
    };
    (town, switches, shell)
}

/// As in the profiles.
fn limits() -> Limits {
    Limits {
        request_time: Duration::from_secs(10),
        stop_time: Duration::from_secs(20),
        restarts: Restarts {
            most: 5,
            within: Duration::from_secs(60),
        },
    }
}
