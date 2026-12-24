//! The names that virtax's own lists show (`vx machine list`). They are for people: we find our things
//! by their labels.
#![allow(clippy::unwrap_used, clippy::panic)]

#[allow(dead_code)]
mod fake;

use fake::{Fake, World, labels};
use virtax_machine::proto as model;
use yours_core::formats::release::ImageRef;
use yours_core::ids::OperationId;
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Size, Tag};

fn by(operation: &str, step: usize) -> Tag {
    let operation = OperationId::new(operation).unwrap();
    Tag { operation, step }
}

/// Makes one of each kind, and says what they were called.
async fn names(operation: &str) -> Vec<String> {
    let boot = model::PointDisk {
        name: "boot".to_owned(),
        disk: "frozen".to_owned(),
        ..model::PointDisk::default()
    };
    let point = model::Point {
        id: "point".to_owned(),
        labels: labels(),
        ready: true,
        disks: vec![boot],
        ..model::Point::default()
    };
    let fake = Fake::new(World {
        point,
        ..World::default()
    })
    .await;
    let virtax = fake.adapter().await;
    let image = format!("registry.test/app@sha256:{}", "a".repeat(64));
    let image = ImageRef::new(image).unwrap();
    let size = Size {
        processors: 1,
        memory_bytes: 1 << 28,
    };
    let tag = |step| by(operation, step);

    let network = Networks::create(&virtax, &tag(0)).await.unwrap();
    let machine = Machines::create(&virtax, &image, size, &network, &tag(1)).await;
    let point = virtax.capture(&machine.unwrap(), &tag(2)).await.unwrap();
    let boot = virtax.copy_boot_disk(&point, &tag(3)).await.unwrap();
    let fork = virtax.start_from(&point, &boot, &network, &tag(4)).await;
    fork.unwrap();
    Disks::create(&virtax, 16 << 20, &tag(5)).await.unwrap();
    let names = fake.world().names.clone();
    names
}

/// Also that they are new each time: without a name of its own, a list can't tell a fork from others.
#[tokio::test]
async fn everything_that_we_make_has_a_name_that_says_what_it_is() {
    let names = names("op").await;
    let parts: Vec<Vec<_>> = names.iter().map(|name| name.split('-').collect()).collect();
    let said: Vec<_> = parts
        .iter()
        .map(|parts| match parts[..] {
            ["yours", kind, work, step] => (kind, work, step),
            _ => panic!("{names:?}"),
        })
        .collect();
    let kinds: Vec<_> = said.iter().map(|(kind, _, step)| (*kind, *step)).collect();
    let expected = [
        ("network", "0"),
        // A new machine and its disk are one step.
        ("disk", "1"),
        ("machine", "1"),
        ("point", "2"),
        ("disk", "3"),
        ("fork", "4"),
        ("disk", "5"),
    ];
    assert_eq!(kinds, expected);
    // What one piece of work made can be seen to belong together.
    assert!(said.iter().all(|(_, work, _)| *work == said[0].1));
}

/// The operation of a new wish has the ID of its version, and a hostile guest reads its own name.
#[tokio::test]
async fn no_name_repeats_the_id_of_the_work() {
    let (one, other) = (names("ana").await, names("ana_wants-a-dark-page").await);
    for name in one.iter().chain(&other) {
        for word in ["ana", "wants", "dark", "page"] {
            assert!(!name.contains(word), "{name}");
        }
        // Otherwise virtax calls the machine by its ID inside.
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        assert!((1..=63).contains(&name.len()) && name.chars().all(allowed));
    }
    assert!(one.iter().all(|name| !other.contains(name)));
}
