//! `live.sh` runs this first, while no disk of the image exists. Its disks then keep the image in
//! virtax for the tests after it.
#![allow(clippy::unwrap_used)]

mod common;

use common::{machine, operation, settings};
use std::time::Duration;
use yours_adapter_virtax::Virtax;

/// virtax 0.1.19 can write the layer of a new image twice when two disks need it at the same moment.
/// Then the disks fail, or a machine never starts. The adapter makes them one after the other,
/// also when nobody waits for the first one any more.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn machines_from_a_new_image_can_be_made_at_the_same_moment() {
    let mut settings = settings();
    // Most of it is the fetch of the image: 59 seconds on a busy computer.
    settings.long = Duration::from_secs(300);
    let virtax = Virtax::connect(settings).await.unwrap();
    let dropped = operation();
    let dropped = machine(&virtax, &dropped);
    let dropped = tokio::time::timeout(Duration::from_secs(1), dropped).await;
    assert!(dropped.is_err(), "the image was not new");
    let machines: Vec<_> = (0..4)
        .map(|_| {
            let (virtax, operation) = (virtax.clone(), operation());
            tokio::spawn(async move { machine(&virtax, &operation).await })
        })
        .collect();
    for machine in machines {
        machine.await.unwrap();
    }
}
