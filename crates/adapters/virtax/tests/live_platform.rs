//! What the port suite cannot show, and only virtax can. These tests may run side by side.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::{adapter, direct, image, machine, operation, point, tag};
use std::env;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use virtax::{Device, Egress};
use yours_adapter_virtax::Virtax;
use yours_core::ids::{DiskId, MachineId, NetworkId, OperationId, PointId};
use yours_core::ports::platform::{
    Disks, Machines, Networks, Phase, PlatformError, Points, Tag, Which,
};

async fn machines_of(virtax: &Virtax, tag: &Tag) -> Vec<MachineId> {
    let which = Which::MadeBy(tag.clone());
    let seen = Machines::list(virtax, &which).await.unwrap();
    seen.into_iter().map(|one| one.id).collect()
}

async fn disks_of(virtax: &Virtax, tag: &Tag) -> Vec<DiskId> {
    let which = Which::MadeBy(tag.clone());
    let seen = Disks::list(virtax, &which).await.unwrap();
    seen.into_iter().map(|one| one.id).collect()
}

/// A new machine and a fork have one network card, no way out, and our three labels.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn every_machine_is_closed_and_has_only_our_labels() {
    let (virtax, direct, op) = (adapter().await, direct().await, operation());
    let (first, _) = machine(&virtax, &op).await;
    let point = point(&virtax, &op, &first).await;
    let own = Networks::create(&virtax, &tag(&op, 3)).await.unwrap();
    let boot = virtax.copy_boot_disk(&point, &tag(&op, 4)).await.unwrap();
    let fork = virtax.start_from(&point, &boot, &own, &tag(&op, 5)).await;
    let fork = fork.unwrap();
    virtax.arrived(&fork).await.unwrap();

    for (id, step) in [(&first, "1"), (&fork, "5")] {
        let seen = direct.machine(id.as_str()).get().await.unwrap();
        let nets = seen.shape.devices.iter().filter_map(|device| match device {
            Device::Net(net) => Some(&net.egress),
            Device::Block(_) => None,
        });
        assert_eq!(nets.collect::<Vec<_>>(), [&Egress::Nothing]);
        assert_eq!(seen.labels.len(), 3, "{:?}", seen.labels);
        assert_eq!(seen.labels["yours-step"], step);
    }
    let disk = direct.disk(boot.as_str()).get().await.unwrap();
    assert_eq!(disk.labels.len(), 3, "{:?}", disk.labels);
    assert_eq!(disk.labels["yours-step"], "4");
}

/// When `remove` answers, the machine is gone for every question, and its network, its disk and
/// its address are free at once.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn removed_means_removed() {
    let (virtax, direct, op) = (adapter().await, direct().await, operation());
    for _ in 0..3 {
        let (id, network) = machine(&virtax, &op).await;
        let seen = direct.machine(id.as_str()).get().await.unwrap();
        let address = seen.shape.devices.iter().find_map(|device| match device {
            Device::Net(net) => net.address.clone(),
            Device::Block(_) => None,
        });
        let disk = disks_of(&virtax, &tag(&op, 1)).await.remove(0);

        Machines::remove(&virtax, &id).await.unwrap();
        assert_eq!(virtax.phase(&id).await, Err(PlatformError::Gone));
        assert_eq!(machines_of(&virtax, &tag(&op, 1)).await, []);
        Networks::remove(&virtax, &network).await.unwrap();
        Disks::remove(&virtax, &disk).await.unwrap();
        eprintln!("removed a machine with the address {address:?}");
    }
}

/// A machine can be removed at every moment, also when it is on its way somewhere.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_machine_on_its_way_can_be_removed() {
    let (virtax, direct, op) = (adapter().await, direct().await, operation());
    let network = Networks::create(&virtax, &tag(&op, 9)).await.unwrap();
    let image = image();
    let make = async |step| {
        let tag = tag(&op, step);
        let made = Machines::create(&virtax, &image, common::SIZE, &network, &tag);
        made.await.unwrap()
    };
    let starting = async {
        let id = make(1).await;
        let phase = virtax.phase(&id).await;
        (id, phase)
    };
    let falling_asleep = async {
        let id = make(2).await;
        virtax.arrived(&id).await.unwrap();
        direct.machine(id.as_str()).hibernate().await.unwrap();
        let phase = virtax.phase(&id).await;
        (id, phase)
    };
    let waking = async {
        let id = make(3).await;
        virtax.arrived(&id).await.unwrap();
        virtax.sleep(&id).await.unwrap();
        direct.machine(id.as_str()).wake().await.unwrap();
        let phase = virtax.phase(&id).await;
        (id, phase)
    };
    let remove = async |(id, phase): (MachineId, Result<Phase, PlatformError>), what: &str| {
        let from = Instant::now();
        let removed = Machines::remove(&virtax, &id).await;
        eprintln!(
            "remove, {what} ({phase:?}): {removed:?} after {:?}",
            from.elapsed()
        );
        assert_eq!(removed, Ok(()), "{what}");
        assert_eq!(virtax.phase(&id).await, Err(PlatformError::Gone));
    };
    tokio::join!(
        async { remove(starting.await, "starting").await },
        async { remove(falling_asleep.await, "falling asleep").await },
        async { remove(waking.await, "waking").await },
    );
}

/// A fork that is stopped while it starts counts as stopped at once. The server can still say "it
/// runs" a moment later, and then virtax refuses to remove it until it has stopped again.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_fork_can_be_removed_at_every_moment_of_its_start() {
    let (virtax, op) = (adapter().await, operation());
    let (first, network) = machine(&virtax, &op).await;
    let point = point(&virtax, &op, &first).await;
    for round in 0..5_usize {
        let forks: Vec<_> = (0..8_usize)
            .map(|number| {
                let (virtax, point, network) = (virtax.clone(), point.clone(), network.clone());
                let tag = tag(&op, 10 + round * 10 + number);
                tokio::spawn(async move {
                    let boot = virtax.copy_boot_disk(&point, &tag).await.unwrap();
                    let fork = virtax.start_from(&point, &boot, &network, &tag).await;
                    let fork = fork.unwrap();
                    tokio::time::sleep(Duration::from_millis(5 * number as u64)).await;
                    Machines::remove(&virtax, &fork).await
                })
            })
            .collect();
        for fork in forks {
            assert_eq!(fork.await.unwrap(), Ok(()));
        }
    }
}

/// The second one comes while the stop of the first one still runs.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_machine_can_be_removed_twice_at_once() {
    let (virtax, op) = (adapter().await, operation());
    let (first, network) = machine(&virtax, &op).await;
    let point = point(&virtax, &op, &first).await;
    let removals = [0, 5, 20, 50, 100, 200].into_iter().enumerate();
    let removals: Vec<_> = removals
        .map(|(number, wait)| {
            let (virtax, point, network) = (virtax.clone(), point.clone(), network.clone());
            let tag = tag(&op, 10 + number);
            tokio::spawn(async move {
                let boot = virtax.copy_boot_disk(&point, &tag).await.unwrap();
                let fork = virtax.start_from(&point, &boot, &network, &tag).await;
                let fork = fork.unwrap();
                virtax.arrived(&fork).await.unwrap();
                let timed = async |wait| {
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    let from = Instant::now();
                    (Machines::remove(&virtax, &fork).await, from.elapsed())
                };
                (wait, tokio::join!(timed(0), timed(wait)))
            })
        })
        .collect();
    for removal in removals {
        let (wait, (one, two)) = removal.await.unwrap();
        eprintln!("removed twice, {wait} ms apart: {one:?} and {two:?}");
        assert_eq!((one.0, two.0), (Ok(()), Ok(())));
    }
}

/// Six forks of one point at the same moment: each is made once, with its own labels.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn many_forks_at_the_same_moment() {
    let (virtax, op) = (adapter().await, operation());
    let (first, _) = machine(&virtax, &op).await;
    let point = point(&virtax, &op, &first).await;
    let forks: Vec<_> = (1..=6_usize)
        .map(|number| {
            let (virtax, op, point) = (virtax.clone(), op.clone(), point.clone());
            tokio::spawn(async move {
                let tag = |step| tag(&op, number * 10 + step);
                let from = Instant::now();
                let network = Networks::create(&virtax, &tag(0)).await.unwrap();
                let boot = virtax.copy_boot_disk(&point, &tag(1)).await.unwrap();
                let fork = virtax.start_from(&point, &boot, &network, &tag(2)).await;
                let fork = fork.unwrap();
                virtax.arrived(&fork).await.unwrap();
                eprintln!("fork {number} runs after {:?}", from.elapsed());
                assert_eq!(machines_of(&virtax, &tag(2)).await, [fork]);
                assert_eq!(disks_of(&virtax, &tag(1)).await, [boot]);
            })
        })
        .collect();
    for fork in forks {
        fork.await.unwrap();
    }
}

const CHILD: &str = "YOURS_LIVE_CHILD";

/// Not a test: `a_killed_client_leaves_only_labelled_things` starts it as a process of its own.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn the_client_that_is_killed() {
    let Ok(text) = env::var(CHILD) else { return };
    let words: Vec<_> = text.split(' ').collect();
    let (virtax, op) = (adapter().await, OperationId::new(words[0]).unwrap());
    let step = words[1].parse().unwrap();
    let network = NetworkId::new(words[2]).unwrap();
    println!("asking");
    if let [point, boot] = words[3..] {
        let point = PointId::new(point).unwrap();
        let boot = DiskId::new(boot).unwrap();
        let tag = tag(&op, step);
        let _ = virtax.start_from(&point, &boot, &network, &tag).await;
    } else {
        let (image, tag) = (image(), tag(&op, step));
        let _ = Machines::create(&virtax, &image, common::SIZE, &network, &tag).await;
    }
    // It lives until it is killed.
    std::future::pending::<()>().await;
}

/// Returns when the client is about to send its request.
fn client(words: &str) -> Child {
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "the_client_that_is_killed",
            "--ignored",
            "--nocapture",
        ])
        .env(CHILD, words)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let asks = lines
        .map_while(Result::ok)
        .any(|line| line.contains("asking"));
    assert!(asks, "the client ended early");
    child
}

fn kill(mut child: Child) {
    child.kill().unwrap();
    child.wait().unwrap();
}

/// How long after the kill the machine with this tag showed up, if it did within 5 seconds.
async fn shows_up(virtax: &Virtax, tag: &Tag) -> Option<Duration> {
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(5) {
        let found = machines_of(virtax, tag).await.len();
        assert!(found < 2, "one request made two machines");
        if found == 1 {
            return Some(from.elapsed());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

/// A client dies at different moments while it makes a fork. Whatever is there afterwards can be
/// found by its label.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_killed_client_leaves_only_labelled_things() {
    let (virtax, op) = (adapter().await, operation());
    let (first, _) = machine(&virtax, &op).await;
    let point = point(&virtax, &op, &first).await;
    let network = Networks::create(&virtax, &tag(&op, 3)).await.unwrap();
    let mut there = 0;
    for (number, wait) in [0, 1, 2, 4, 8, 16, 32, 64].into_iter().enumerate() {
        let (disk_tag, fork_tag) = (tag(&op, 10 + number), tag(&op, 20 + number));
        let boot = virtax.copy_boot_disk(&point, &disk_tag).await.unwrap();
        let words = format!("{op} {} {network} {point} {boot}", fork_tag.step);
        let child = client(&words);
        tokio::time::sleep(Duration::from_millis(wait)).await;
        kill(child);
        let seen = shows_up(&virtax, &fork_tag).await;
        eprintln!("killed {wait} ms after it began to ask: the fork is there: {seen:?}");
        there += usize::from(seen.is_some());
    }
    let mut on_it = direct().await.machines().list();
    on_it = on_it.network(network.as_str());
    let on_it = on_it.await.unwrap();
    assert_eq!(on_it.len(), there, "a machine that no label finds");
}

/// The other half of `create`: the client dies when the disk exists and the machine does not yet.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_client_killed_in_the_middle_of_create_leaves_a_labelled_disk() {
    let (virtax, op) = (adapter().await, operation());
    let network = Networks::create(&virtax, &tag(&op, 0)).await.unwrap();
    let child = client(&format!("{op} 1 {network}"));
    let disk = loop {
        if let Some(disk) = disks_of(&virtax, &tag(&op, 1)).await.pop() {
            break disk;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    kill(child);
    assert_eq!(shows_up(&virtax, &tag(&op, 1)).await, None);
    assert_eq!(disks_of(&virtax, &tag(&op, 1)).await, [disk]);
}
