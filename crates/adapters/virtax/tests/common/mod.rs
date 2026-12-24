//! What the live tests share. They need a running virtax, so `live.sh` starts them: it gives every
//! run a mark of its own and removes everything with that mark afterwards, also after a failure.
#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use std::env;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use yours_adapter_virtax::{App, Settings, Virtax};
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, NetworkId, OperationId, PointId};
use yours_core::ports::platform::{Machines, Networks, Points, Size, Tag};
use yours_core::secret::Secret;

pub const SIZE: Size = Size {
    processors: 1,
    memory_bytes: 256 << 20,
};

fn setting(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("{name} is not set: start this with live.sh"))
}

/// The mark of this run. What we make past the adapter has it under `FOREIGN` instead.
pub fn mark() -> String {
    setting("YOURS_LIVE_MARK")
}

pub const FOREIGN: &str = "yours-live-foreign";

pub fn image() -> ImageRef {
    ImageRef::new(setting("YOURS_LIVE_IMAGE")).unwrap()
}

pub fn settings() -> Settings {
    Settings {
        api: setting("VIRTAX_API"),
        key: Secret::new(setting("VIRTAX_API_KEY")),
        mark: mark(),
        short: Duration::from_secs(10),
        long: Duration::from_secs(60),
        app: App {
            folder: "/var/www/html".to_owned(),
            port: 80,
        },
    }
}

pub async fn adapter() -> Virtax {
    Virtax::connect(settings()).await.unwrap()
}

/// virtax without the adapter in between, to look at what is really there.
pub async fn direct() -> virtax::Client {
    let api = setting("VIRTAX_API").parse().unwrap();
    let key: virtax::ApiKey = setting("VIRTAX_API_KEY").parse().unwrap();
    virtax::Client::connect(&api, key).await.unwrap()
}

/// An operation that nothing carries yet, also when tests run side by side.
pub fn operation() -> OperationId {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    OperationId::new(format!("live-{}-{number}", std::process::id())).unwrap()
}

pub fn tag(operation: &OperationId, step: usize) -> Tag {
    let operation = operation.clone();
    Tag { operation, step }
}

/// A machine that runs, with the tag 1, on a network with the tag 0.
pub async fn machine(virtax: &Virtax, operation: &OperationId) -> (MachineId, NetworkId) {
    let network = Networks::create(virtax, &tag(operation, 0)).await.unwrap();
    let (image, tag) = (image(), tag(operation, 1));
    let machine = Machines::create(virtax, &image, SIZE, &network, &tag).await;
    let machine = machine.unwrap();
    virtax.arrived(&machine).await.unwrap();
    (machine, network)
}

/// A ready point, with the tag 2.
pub async fn point(virtax: &Virtax, operation: &OperationId, of: &MachineId) -> PointId {
    let point = virtax.capture(of, &tag(operation, 2)).await.unwrap();
    virtax.ready(&point).await.unwrap();
    point
}
