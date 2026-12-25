//! What the real virtax cannot be told to do, played by the stand-in in `fake`.
#![allow(clippy::unwrap_used, clippy::panic)]

mod fake;

use fake::{Fake, World, labels, placed};
use std::time::Duration;
use virtax_cluster_proto::{self as cluster, Doing, Health, LastCalledOff, Learner, Member};
use virtax_control_api::fs;
use virtax_machine::proto::{self as model, Phase as Theirs};
use yours_adapter_virtax::Virtax;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, NetworkId, OperationId, PointId};
use yours_core::ports::guest::{DialError, Workspace};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Phase, PlatformError, Points, Size, Tag,
};

fn machine() -> MachineId {
    MachineId::new("machine").unwrap()
}

fn tag() -> Tag {
    let operation = OperationId::new("op").unwrap();
    Tag { operation, step: 1 }
}

async fn with_machine(phase: Theirs, wanted: Theirs) -> Fake {
    Fake::new(World {
        machine: Some(placed(phase, wanted)),
        ..World::default()
    })
    .await
}

async fn create(virtax: &Virtax) -> Result<MachineId, PlatformError> {
    let image = format!("registry.test/app@sha256:{}", "a".repeat(64));
    let image = ImageRef::new(image).unwrap();
    let size = Size {
        processors: 1,
        memory_bytes: 1 << 28,
    };
    let network = NetworkId::new("network").unwrap();
    Machines::create(virtax, &image, size, &network, &tag()).await
}

/// virtax goes on with a disk after we stop waiting for it. Two at once can break the image.
#[tokio::test]
async fn a_call_that_was_dropped_does_not_free_the_image() {
    let fake = Fake::new(World {
        slow_disks: true,
        ..World::default()
    })
    .await;
    let virtax = fake.adapter().await;
    let waits = |world: &World| world.calls.iter().any(|call| call == "disk.Disk/Ready");
    tokio::select! {
        made = create(&virtax) => panic!("made without its disk: {made:?}"),
        () = fake.until(waits) => {}
    }
    let second = async {
        let made = create(&virtax).await;
        made.unwrap();
    };
    let settle = async {
        let asked = |world: &World| {
            let calls = world.calls.iter();
            calls.filter(|call| *call == "network.Network/Get").count() == 2
        };
        fake.until(asked).await;
        // Time enough for the second call to ask for its disk, if nothing holds it back.
        for _ in 0..20 {
            virtax.room().await.unwrap_err();
        }
        fake.settle_disks();
    };
    tokio::join!(second, settle);
    assert_eq!(fake.count("disk.Disk/FromImage"), 2);
    assert!(!fake.world().images_at_once);
}

/// With a second for whatever takes long.
async fn impatient(fake: &Fake) -> Virtax {
    let mut settings = fake.settings();
    settings.long = Duration::from_secs(1);
    Virtax::connect(settings).await.unwrap()
}

async fn is_unknown(virtax: &Virtax) {
    let made = create(virtax).await;
    assert!(
        matches!(made, Err(PlatformError::Unknown { .. })),
        "{made:?}"
    );
}

/// Only so that a test which fails also ends.
async fn soon(what: impl Future<Output = ()>, otherwise: &str) {
    let done = tokio::time::timeout(Duration::from_secs(30), what).await;
    assert!(done.is_ok(), "{otherwise}");
}

/// On a busy computer one second can be too short for a good try too.
async fn can_create(virtax: &Virtax) {
    let made = async { while create(virtax).await.is_err() {} };
    soon(made, "the image is still held").await;
}

/// Otherwise no machine could be made from an image until our program starts again.
async fn the_image_is_free_after_a_lost(answer: &'static str) {
    let fake = Fake::new(World {
        lost_answers: vec![answer],
        ..World::default()
    })
    .await;
    let virtax = impatient(&fake).await;
    is_unknown(&virtax).await;
    can_create(&virtax).await;
}

#[tokio::test]
async fn a_lost_answer_about_a_disk_does_not_keep_the_image_for_ever() {
    the_image_is_free_after_a_lost("disk.Disk/Ready").await;
}

#[tokio::test]
async fn a_lost_answer_to_the_wish_for_a_disk_does_not_keep_the_image_for_ever() {
    the_image_is_free_after_a_lost("disk.Disk/FromImage").await;
}

/// Our limit says nothing about virtax: it may still be writing the image.
async fn the_image_is_held_until_the_disk_is_ready(lost_answers: Vec<&'static str>) {
    let fake = Fake::new(World {
        slow_disks: true,
        lost_answers,
        ..World::default()
    })
    .await;
    let virtax = impatient(&fake).await;
    is_unknown(&virtax).await;
    let asked_again = fake.until(|world| {
        let calls = world.calls.iter();
        calls.filter(|call| *call == "disk.Disk/Ready").count() >= 2
    });
    soon(asked_again, "nobody asks about the disk any more").await;
    is_unknown(&virtax).await;
    assert_eq!(fake.count("disk.Disk/FromImage"), 1);
    fake.settle_disks();
    can_create(&virtax).await;
    assert!(!fake.world().images_at_once);
}

#[tokio::test]
async fn the_image_is_not_free_when_our_limit_is_over() {
    the_image_is_held_until_the_disk_is_ready(vec![]).await;
}

#[tokio::test]
async fn a_disk_that_we_never_heard_of_holds_the_image_too() {
    the_image_is_held_until_the_disk_is_ready(vec!["disk.Disk/FromImage"]).await;
}

#[tokio::test]
async fn a_machine_that_never_falls_asleep_can_be_removed() {
    let fake = with_machine(Theirs::Running, Theirs::Hibernated).await;
    let mut settings = fake.settings();
    settings.long = Duration::from_secs(6);
    let virtax = Virtax::connect(settings).await.unwrap();
    assert_eq!(Machines::remove(&virtax, &machine()).await, Ok(()));
    assert!(fake.world().machine.is_none());
}

#[tokio::test]
async fn a_point_that_is_ready_but_unusable_is_refused() {
    let fake = Fake::new(World {
        point: model::Point {
            id: "point".to_owned(),
            labels: labels(),
            ready: true,
            doubtful: Some("its disk lost a part".to_owned()),
            ..model::Point::default()
        },
        ..World::default()
    })
    .await;
    let virtax = fake.adapter().await;
    let point = PointId::new("point").unwrap();
    let ready = virtax.ready(&point).await;
    assert!(
        matches!(ready, Err(PlatformError::Refused { .. })),
        "{ready:?}"
    );
}

#[tokio::test]
async fn a_disk_that_is_ready_but_unusable_is_refused_and_removed() {
    let fake = Fake::new(World {
        doubtful_disks: Some("a part of it is lost".to_owned()),
        ..World::default()
    })
    .await;
    let virtax = fake.adapter().await;
    let made = Disks::create(&virtax, 16 << 20, &tag()).await;
    assert!(
        matches!(made, Err(PlatformError::Refused { .. })),
        "{made:?}"
    );
    assert!(fake.world().disks.is_empty());
}

fn server(health: Health) -> Member {
    let worker = cluster::Worker {
        name: "worker".to_owned(),
        at: "10.0.2.15".to_owned(),
    };
    Member {
        node: Some(Learner {
            kind: Some(cluster::learner::Kind::Worker(worker)),
        }),
        health: health.into(),
        memory_total: Some(8 << 30),
        memory_in_use: Some(1 << 30),
        memory_given: Some(0),
        ..Member::default()
    }
}

/// Its numbers are those that it said last.
#[tokio::test]
async fn a_dead_server_has_no_room() {
    let fake = Fake::new(World::default()).await;
    let virtax = fake.adapter().await;
    fake.world().members = vec![server(Health::Alive)];
    assert_eq!(virtax.room().await.unwrap().free_bytes, 7 << 30);
    fake.world().members = vec![server(Health::Dead)];
    let room = virtax.room().await;
    assert!(
        matches!(room, Err(PlatformError::Unknown { .. })),
        "{room:?}"
    );
}

/// An error goes into a log, and a hostile version could write there what it likes.
#[tokio::test]
async fn no_error_carries_what_the_guest_chose() {
    let fake = with_machine(Theirs::Running, Theirs::Running).await;
    let virtax = fake.adapter().await;
    let mut said = Vec::new();

    fake.world().output = b"CHOSEN".to_vec();
    let file = SourceFile {
        path: FilePath::new("pages/index.php").unwrap(),
        content: Vec::new(),
    };
    said.push(virtax.write(&machine(), &[file]).await.unwrap_err());

    for (name, r#type) in [
        ("CHOSEN name", fs::EntryType::File),
        ("CHOSEN", fs::EntryType::Symlink),
        // virtax's own error has its path.
        ("CHOSEN.php", fs::EntryType::File),
    ] {
        fake.world().entry = Some(fs::Entry {
            name: name.into(),
            r#type: r#type.into(),
            ..fs::Entry::default()
        });
        said.push(virtax.read_all(&machine()).await.unwrap_err());
    }
    let shown: Vec<_> = said.iter().map(ToString::to_string).collect();
    assert!(!shown.concat().contains("CHOSEN"), "{shown:#?}");
}

/// The SDK keeps the stream of every wait open until the machine changes the next time.
#[tokio::test]
async fn a_machine_that_runs_needs_no_wait() {
    let fake = with_machine(Theirs::Running, Theirs::Running).await;
    let virtax = fake.adapter().await;
    assert_eq!(virtax.arrived(&machine()).await, Ok(()));
    assert_eq!(fake.count("cluster.Cluster/Events"), 0);
}

#[tokio::test]
async fn a_removal_that_has_to_wait_does_not_ask_without_a_pause() {
    let fake = with_machine(Theirs::Stopped, Theirs::Stopped).await;
    fake.world().never_settles = true;
    let mut settings = fake.settings();
    settings.long = Duration::from_secs(1);
    let virtax = Virtax::connect(settings).await.unwrap();
    let removed = Machines::remove(&virtax, &machine()).await;
    assert!(
        matches!(removed, Err(PlatformError::Unknown { .. })),
        "{removed:?}"
    );
    let asked = fake.count("machine.Machine/Remove");
    assert!(asked <= 51, "asked {asked} times in a second");
}

#[tokio::test]
async fn only_a_start_that_was_called_off_is_a_failure() {
    for (doing, expected) in [
        (Doing::Hibernation, Phase::Stopped),
        (Doing::Move, Phase::Stopped),
        (Doing::Start, Phase::Failed),
    ] {
        let fake = with_machine(Theirs::Stopped, Theirs::Stopped).await;
        let off = LastCalledOff {
            doing: doing.into(),
            why: "the pool is full".to_owned(),
            at: None,
        };
        if let Some(machine) = &mut fake.world().machine {
            machine.called_off = Some(off);
        }
        let virtax = fake.adapter().await;
        assert_eq!(virtax.phase(&machine()).await, Ok(expected), "{doing:?}");
    }
}

/// Whoever listens there would get our password.
#[tokio::test]
async fn no_stream_goes_to_a_machine_that_is_not_ours_or_does_not_run() {
    let mut foreign = placed(Theirs::Running, Theirs::Running);
    foreign.labels.clear();
    let asleep = placed(Theirs::Hibernated, Theirs::Hibernated);
    for theirs in [Some(foreign), Some(asleep), None] {
        let fake = Fake::new(World {
            machine: theirs,
            ..World::default()
        })
        .await;
        let refused = fake.adapter().await.stream(&machine(), 5432).await;
        assert!(matches!(refused, Err(DialError::NotReached { .. })));
        assert_eq!(fake.count("inside.Inside/Tunnel"), 0);
    }
}

#[tokio::test]
async fn a_machine_is_asked_once_to_stand_still_and_once_to_go_on() {
    let fake = with_machine(Theirs::Running, Theirs::Running).await;
    let virtax = fake.adapter().await;
    for stands in [true, true, false, false] {
        let done = if stands {
            virtax.pause(&machine()).await
        } else {
            virtax.resume(&machine()).await
        };
        assert_eq!(done, Ok(()));
    }
    assert_eq!(fake.count("machine.Machine/Pause"), 1);
    assert_eq!(fake.count("machine.Machine/Resume"), 1);
}

/// The answer to the pause was lost, or its caller is gone. virtax refuses everything until it is over.
#[tokio::test]
async fn whoever_lets_a_machine_go_on_waits_for_a_pause_that_is_on_its_way() {
    let fake = with_machine(Theirs::Running, Theirs::Paused).await;
    let virtax = fake.adapter().await;
    let waits = |world: &World| {
        let mut calls = world.calls.iter();
        calls.any(|call| call == "cluster.Cluster/Events")
    };
    let machine = machine();
    let mut goes_on = virtax.resume(&machine);
    tokio::select! {
        done = &mut goes_on => panic!("it did not wait: {done:?}"),
        () = fake.until(waits) => {}
    }
    fake.settle_machine();
    let done = goes_on.await;
    assert_eq!(done, Ok(()));
    assert_eq!(virtax.phase(&machine).await, Ok(Phase::Running));
}

/// The server went down in the pause. virtax 0.1.19 leaves such a machine stopped, and then it is the live
/// database that is stopped.
#[tokio::test]
async fn a_machine_that_was_stopped_in_the_pause_starts_again() {
    let fake = with_machine(Theirs::Stopped, Theirs::Stopped).await;
    let virtax = fake.adapter().await;
    assert_eq!(virtax.resume(&machine()).await, Ok(()));
    assert_eq!(fake.count("machine.Machine/Start"), 1);
    assert_eq!(virtax.phase(&machine()).await, Ok(Phase::Running));
}

/// virtax called the pause off, or the server went down in the middle of it.
#[tokio::test]
async fn a_pause_that_does_not_get_there_is_no_reason_to_stay_there() {
    for (rests, starts) in [(Theirs::Running, 0), (Theirs::Stopped, 1)] {
        let fake = with_machine(Theirs::Running, Theirs::Paused).await;
        let virtax = fake.adapter().await;
        let waits = |world: &World| {
            let mut calls = world.calls.iter();
            calls.any(|call| call == "cluster.Cluster/Events")
        };
        let machine = machine();
        let mut goes_on = virtax.resume(&machine);
        tokio::select! {
            done = &mut goes_on => panic!("it did not wait: {done:?}"),
            () = fake.until(waits) => {}
        }
        fake.world().machine.as_mut().unwrap().wanted = rests.into();
        fake.settle_machine();
        assert_eq!(goes_on.await, Ok(()), "{rests:?}");
        assert_eq!(fake.count("machine.Machine/Start"), starts);
        assert_eq!(fake.count("machine.Machine/Resume"), 0);
        assert_eq!(virtax.phase(&machine).await, Ok(Phase::Running));
    }
}
