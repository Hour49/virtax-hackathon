//! The port suite for the platform on the real virtax. It counts the server's room, so nothing else
//! may start machines meanwhile.
#![allow(clippy::unwrap_used)]

mod common;

use common::{FOREIGN, SIZE, adapter, direct, image, mark, operation};
use std::sync::Arc;
use virtax::{Bytes, Client, Egress, Net};
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId};
use yours_testkit::suite::platform::{Foreign, Setup, run};

/// What somebody else has: made without the adapter, and without the label that says "ours".
async fn foreign(client: &Client) -> [String; 4] {
    let network = client.networks().create().label(FOREIGN, mark());
    let network = network.await.unwrap().id;
    let disk = client.disks().from_image(image().as_str());
    let disk = disk.label(FOREIGN, mark()).wait().await.unwrap().id;
    let size = virtax::Size::new(SIZE.processors, Bytes::new(SIZE.memory_bytes));
    let net = Net::new("eth0", &network).egress(Egress::Nothing);
    let machine = client.machines().create_oci(&disk, size).net(net);
    let machine = machine.label(FOREIGN, mark()).wait().await.unwrap();
    let machine = &machine.machine().id;
    let point = client.machine(machine).capture().label(FOREIGN, mark());
    let point = point.wait().await.unwrap().id;
    [
        machine.to_string(),
        point.to_string(),
        network.to_string(),
        disk.to_string(),
    ]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn the_adapter_passes_the_platform_suite() {
    let virtax = Arc::new(adapter().await);
    let [machine, point, network, disk] = &foreign(&direct().await).await;
    run(async || Setup {
        machines: virtax.clone(),
        points: virtax.clone(),
        networks: virtax.clone(),
        disks: virtax.clone(),
        capacity: virtax.clone(),
        operation: operation(),
        image: image(),
        size: SIZE,
        foreign: Foreign {
            machine: MachineId::new(machine).unwrap(),
            point: PointId::new(point).unwrap(),
            network: NetworkId::new(network).unwrap(),
            disk: DiskId::new(disk).unwrap(),
        },
        mishaps: None,
    })
    .await;
}
