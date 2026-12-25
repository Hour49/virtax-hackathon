//! The fake platform: the suites for its ports, and the failures it can play.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, NetworkId};
use yours_core::ports::guest::{
    DialError, Dialer, Identity, IdentityError, Limits, Method, PageRequest, Workspace,
};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Size, Tag, Which,
};
use yours_testkit::build::{file, operation};
use yours_testkit::guest::{BROKEN, Inside, PlainApp};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Server, Strange};
use yours_testkit::{run, suite};

const SIZE: Size = Size {
    processors: 1,
    memory_bytes: 512 << 20,
};
const LIMITS: Limits = Limits {
    time: Duration::from_secs(1),
    bytes: 1000,
};

fn image() -> ImageRef {
    ImageRef::new(format!("class-app@sha256:{}", "a".repeat(64))).unwrap()
}

fn tag(step: usize) -> Tag {
    let operation = operation("op");
    Tag { operation, step }
}

fn fake() -> Arc<FakePlatform> {
    let fake = FakePlatform::default();
    let home = file("pages/home.php", "home");
    let inside = Inside {
        files: [(home.path, home.content)].into(),
        ..Inside::default()
    };
    fake.add_image(&image(), Arc::new(PlainApp), inside);
    Arc::new(fake)
}

async fn network(fake: &FakePlatform) -> NetworkId {
    Networks::create(fake, &tag(0)).await.unwrap()
}

async fn machine(fake: &FakePlatform) -> MachineId {
    let network = network(fake).await;
    let made = Machines::create(fake, &image(), SIZE, &network, &tag(1)).await;
    let machine = made.unwrap();
    fake.arrived(&machine).await.unwrap();
    machine
}

async fn ours(fake: &FakePlatform, step: usize) -> Vec<MachineId> {
    let which = Which::MadeBy(tag(step));
    let seen = Machines::list(fake, &which).await.unwrap();
    seen.into_iter().map(|one| one.id).collect()
}

fn request(method: Method, path: &str, body: &str) -> PageRequest {
    PageRequest {
        method,
        path: path.to_owned(),
        headers: vec![],
        body: body.as_bytes().to_vec(),
    }
}

async fn home(fake: &FakePlatform, machine: &MachineId) -> Result<String, DialError> {
    let get = request(Method::Get, "/", "");
    let page = fake.send(machine, &get, LIMITS).await;
    page.map(|page| String::from_utf8_lossy(&page.body).into_owned())
}

#[test]
fn the_fake_passes_the_platform_suite() {
    run(suite::platform::run(async || {
        let fake = fake();
        // Somebody else uses the same server.
        let foreign = fake.add_foreign_machine(&image(), SIZE).unwrap();
        suite::platform::Setup {
            foreign: suite::platform::Foreign {
                point: fake.add_foreign_point(&foreign).unwrap(),
                network: fake.network(&foreign).unwrap(),
                disk: fake.disk(&foreign).unwrap(),
                machine: foreign,
            },
            machines: fake.clone(),
            points: fake.clone(),
            networks: fake.clone(),
            disks: fake.clone(),
            mishaps: Some(suite::platform::Mishaps {
                spoil_point: {
                    let fake = fake.clone();
                    Box::new(move |point| fake.spoil_point(point))
                },
                never_sleeps: {
                    let fake = fake.clone();
                    Box::new(move |machine| fake.never_sleeps(machine))
                },
            }),
            capacity: fake,
            operation: operation("the-suite"),
            image: image(),
            size: SIZE,
        }
    }));
}

#[test]
fn the_fake_passes_the_guest_suite() {
    run(suite::guest::run(async || {
        let fake = fake();
        let (awake, asleep) = (machine(&fake).await, machine(&fake).await);
        fake.sleep(&asleep).await.unwrap();
        suite::guest::Setup {
            workspace: fake.clone(),
            dialer: fake,
            machine: awake,
            asleep,
            file: file("pages/new.php", "").path,
            address: "/new".to_owned(),
            check: vec!["php".to_owned(), "-l".to_owned()],
            broken: BROKEN.to_owned(),
        }
    }));
}

#[test]
fn the_fake_passes_the_identity_suite() {
    run(suite::identity::run(async || {
        let fake = fake();
        let platform = fake.clone();
        suite::identity::Setup {
            identity: fake.clone(),
            machines: fake,
            start: Box::new(move || {
                let fake = platform.clone();
                Box::pin(async move {
                    let machine = machine(&fake).await;
                    let address = fake.address(&machine)?;
                    Ok((machine, address))
                })
            }),
        }
    }));
}

/// The two ways to lose the answer of a creation look the same, and so does one that is late.
#[test]
fn after_a_lost_answer_only_looking_helps() {
    run(async {
        for (fault, there) in [(PlatformFault::Lost, 0), (PlatformFault::LostButDone, 1)] {
            let fake = fake();
            let network = network(&fake).await;
            fake.faults.next(PlatformCall::CreateMachine, fault);
            let made = Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
            assert!(matches!(made, Err(PlatformError::Unknown { .. })));
            assert_eq!(ours(&fake, 1).await.len(), there, "{fault:?}");
        }

        let fake = fake();
        let network = network(&fake).await;
        let before = fake.room().await.unwrap();
        fake.strange
            .next(PlatformCall::CreateMachine, Strange::Late);
        let made = Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
        assert!(matches!(made, Err(PlatformError::Unknown { .. })));
        assert_eq!(ours(&fake, 1).await, [], "not seen yet");
        assert_ne!(fake.room().await.unwrap(), before, "but it takes room");
        Networks::remove(&*fake, &network).await.unwrap_err();
        fake.late_things_appear();
        assert_eq!(ours(&fake, 1).await.len(), 1);
    });
}

#[test]
fn a_plain_refusal_changes_nothing() {
    run(async {
        let fake = fake();
        let network = network(&fake).await;
        let before = fake.everything();
        for fault in [
            PlatformFault::Refused,
            PlatformFault::NotNow,
            PlatformFault::Full,
        ] {
            fake.faults.next(PlatformCall::CreateMachine, fault);
            let made = Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
            let fits = match made.unwrap_err() {
                PlatformError::Refused { .. } => fault == PlatformFault::Refused,
                PlatformError::NotNow { .. } => fault == PlatformFault::NotNow,
                PlatformError::Full { .. } => fault == PlatformFault::Full,
                PlatformError::Gone | PlatformError::Unknown { .. } => false,
            };
            assert!(fits, "{fault:?}");
        }
        assert_eq!(fake.everything(), before);
    });
}

/// virtax puts a file system on a new disk, and that does not fit on a very small one.
#[test]
fn a_disk_that_is_too_small_is_refused() {
    run(async {
        let fake = fake();
        let smallest = 6_311_936;
        let refused = Disks::create(&*fake, smallest - 1, &tag(1)).await;
        assert!(matches!(refused, Err(PlatformError::Refused { .. })));
        assert_eq!(fake.everything(), Vec::<String>::new());
        Disks::create(&*fake, smallest, &tag(1)).await.unwrap();
    });
}

#[test]
fn a_creation_can_happen_twice_or_with_wrong_labels() {
    run(async {
        let fake = fake();
        let source = machine(&fake).await;
        let point = fake.capture(&source, &tag(2)).await.unwrap();
        let early = fake.copy_boot_disk(&point, &tag(3)).await;
        assert!(matches!(early, Err(PlatformError::NotNow { .. })));
        fake.ready(&point).await.unwrap();
        let network = network(&fake).await;

        let disk = fake.copy_boot_disk(&point, &tag(3)).await.unwrap();
        fake.strange.next(PlatformCall::Fork, Strange::Twice);
        let first = fake.start_from(&point, &disk, &network, &tag(4)).await;
        let both = ours(&fake, 4).await;
        assert_eq!((both.len(), both.first()), (2, first.ok().as_ref()));
        let disks: Vec<_> = both.iter().map(|one| fake.disk(one).unwrap()).collect();
        assert_eq!(disks[0], disk);
        assert_ne!(disks[1], disk, "a disk boots one machine");

        // With the shortcut, a fork has the labels of its point.
        let disk = fake.copy_boot_disk(&point, &tag(5)).await.unwrap();
        fake.strange.next(PlatformCall::Fork, Strange::WrongLabels);
        let fork = fake.start_from(&point, &disk, &network, &tag(6)).await;
        assert_eq!(ours(&fake, 6).await, []);
        assert_eq!(ours(&fake, 2).await, [fork.unwrap()]);

        // A network is made from nothing: it has our mark, and no tag.
        fake.strange
            .next(PlatformCall::CreateNetwork, Strange::WrongLabels);
        let id = Networks::create(&*fake, &tag(7)).await.unwrap();
        let all = Networks::list(&*fake, &Which::AllOurs).await.unwrap();
        assert!(all.iter().any(|one| one.id == id && one.tag.is_none()));
    });
}

/// An answer that says "nothing happened" would leave the first machine behind.
#[test]
fn a_creation_that_has_room_for_one_does_not_happen_twice() {
    run(async {
        let fake = fake();
        let network = network(&fake).await;
        fake.set_server(Server {
            total_bytes: SIZE.memory_bytes,
            system_bytes: 0,
            ..Server::default()
        });
        let create = async || Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
        fake.strange
            .next(PlatformCall::CreateMachine, Strange::Twice);
        let made = create().await.unwrap();
        assert_eq!(ours(&fake, 1).await, [made]);

        // Without room for the first one, it is true that nothing happened.
        let before = fake.everything();
        for strange in [Strange::Twice, Strange::Late, Strange::WrongLabels] {
            fake.strange.next(PlatformCall::CreateMachine, strange);
            assert!(matches!(create().await, Err(PlatformError::Full { .. })));
        }
        fake.faults
            .next(PlatformCall::CreateMachine, PlatformFault::LostButDone);
        assert!(matches!(create().await, Err(PlatformError::Full { .. })));
        assert_eq!(fake.everything(), before);
    });
}

#[test]
fn an_address_is_given_out_again() {
    run(async {
        let fake = fake();
        let first = machine(&fake).await;
        let address = fake.address(&first).unwrap();
        fake.sleep(&first).await.unwrap();
        let other = machine(&fake).await;
        assert_ne!(fake.address(&other), Ok(address), "a sleeper keeps it");
        let asleep = fake.who_is(address).await;
        assert_eq!(asleep, Err(IdentityError::Nobody));

        Machines::remove(&*fake, &first).await.unwrap();
        assert_eq!(fake.who_is(address).await, Err(IdentityError::Nobody));
        let next = machine(&fake).await;
        assert_eq!(fake.address(&next), Ok(address));
        assert_eq!(fake.who_is(address).await, Ok(next));

        fake.faults.next(PlatformCall::WhoIs, PlatformFault::Lost);
        let lost = fake.who_is(address).await;
        assert!(matches!(lost, Err(IdentityError::NoAnswer { .. })));
    });
}

#[test]
fn a_full_server_has_room_again_when_a_machine_sleeps() {
    run(async {
        let fake = fake();
        let mut all = Vec::new();
        for _ in 0..15 {
            all.push(machine(&fake).await);
        }
        let network = network(&fake).await;
        let one_more = async || Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
        assert!(matches!(one_more().await, Err(PlatformError::Full { .. })));
        let first = all.first().unwrap();
        fake.sleep(first).await.unwrap();
        one_more().await.unwrap();
        let wake = fake.wake(first).await;
        assert!(matches!(wake, Err(PlatformError::Full { .. })));

        // Forks that share memory: with a ratio of 2.0 the declared sizes may be twice as much.
        fake.set_server(Server {
            ratio_percent: 200,
            used_percent: 50,
            ..Server::default()
        });
        fake.wake(first).await.unwrap();
        one_more().await.unwrap();
    });
}

#[test]
fn a_new_machine_does_not_run_at_once_and_can_fail() {
    run(async {
        let fake = fake();
        let network = network(&fake).await;
        let made = Machines::create(&*fake, &image(), SIZE, &network, &tag(1)).await;
        let machine = made.unwrap();
        let early = home(&fake, &machine).await;
        assert!(matches!(early, Err(DialError::NotReached { .. })));
        assert_eq!(fake.phase(&machine).await, Ok(Phase::Moving));
        assert_eq!(fake.phase(&machine).await, Ok(Phase::Running));
        assert_eq!(home(&fake, &machine).await, Ok("home".to_owned()));
        fake.break_machine(&machine).unwrap();
        assert_eq!(fake.phase(&machine).await, Ok(Phase::Failed));
        fake.arrived(&machine).await.unwrap_err();
    });
}

/// What a person did in a machine is in every fork of a point that was taken after it.
#[test]
fn a_point_holds_the_memory_and_files_of_its_moment() {
    run(async {
        let fake = fake();
        let source = machine(&fake).await;
        let say = async |text: &str| {
            let send = request(Method::Post, "/", text);
            fake.send(&source, &send, LIMITS).await.unwrap();
        };
        say(" of ana").await;
        let point = fake.capture(&source, &tag(2)).await.unwrap();
        fake.ready(&point).await.unwrap();
        say(" later").await;
        let changed = file("pages/home.php", "changed");
        fake.write(&source, &[changed]).await.unwrap();

        let network = network(&fake).await;
        let disk = fake.copy_boot_disk(&point, &tag(3)).await.unwrap();
        let fork = fake.start_from(&point, &disk, &network, &tag(4)).await;
        let fork = fork.unwrap();
        fake.arrived(&fork).await.unwrap();
        assert_eq!(home(&fake, &fork).await, Ok("home of ana".to_owned()));
        assert_eq!(home(&fake, &source).await, Ok("changed later".to_owned()));
    });
}

#[test]
fn a_request_without_an_answer_may_have_arrived() {
    for (fault, text) in [
        (PlatformFault::Lost, "home"),
        (PlatformFault::LostButDone, "home, saved"),
    ] {
        run(async {
            let fake = fake();
            let machine = machine(&fake).await;
            fake.faults.next(PlatformCall::Send, fault);
            let send = request(Method::Post, "/", ", saved");
            let lost = fake.send(&machine, &send, LIMITS).await;
            assert!(matches!(lost, Err(DialError::NoAnswer { .. })));
            assert_eq!(home(&fake, &machine).await, Ok(text.to_owned()));
        });
    }
}

#[test]
fn what_is_not_ours_is_not_shown() {
    run(async {
        let fake = fake();
        let foreign = fake.add_foreign_machine(&image(), SIZE).unwrap();
        let all = Which::AllOurs;
        assert_eq!(Machines::list(&*fake, &all).await, Ok(vec![]));
        assert_eq!(Disks::list(&*fake, &all).await, Ok(vec![]));
        assert_eq!(Networks::list(&*fake, &all).await, Ok(vec![]));
        assert_eq!(fake.everything().len(), 3);
        assert!(fake.everything().contains(&foreign.to_string()));

        // Nobody reaches into it either.
        home(&fake, &foreign).await.unwrap_err();
        let changed = [file("pages/home.php", "changed")];
        fake.write(&foreign, &changed).await.unwrap_err();
        fake.read_all(&foreign).await.unwrap_err();
    });
}

/// The disk in a point of virtax 0.1.19 can be older than its memory, unless the machine stood still.
#[test]
fn a_point_knows_whether_the_machine_stood_still() {
    run(async {
        let fake = fake();
        let machine = machine(&fake).await;
        for (before, meanwhile, expected) in [
            (false, false, false),
            (true, false, true),
            // It went on before the point was ready.
            (true, true, false),
        ] {
            if before {
                fake.pause(&machine).await.unwrap();
            }
            let point = fake.capture(&machine, &tag(2)).await.unwrap();
            if meanwhile {
                fake.resume(&machine).await.unwrap();
            }
            fake.ready(&point).await.unwrap();
            assert_eq!(fake.is_of_one_moment(&point), Ok(expected));
            fake.resume(&machine).await.unwrap();
        }
    });
}

#[test]
fn nothing_answers_in_a_machine_that_stands_still() {
    run(async {
        let fake = fake();
        let machine = machine(&fake).await;
        home(&fake, &machine).await.unwrap();
        fake.pause(&machine).await.unwrap();
        home(&fake, &machine).await.unwrap_err();
        fake.resume(&machine).await.unwrap();
        home(&fake, &machine).await.unwrap();
        // A pause whose answer is lost, and which comes later.
        fake.strange.next(PlatformCall::Pause, Strange::Late);
        let lost = fake.pause(&machine).await;
        assert!(matches!(lost, Err(PlatformError::Unknown { .. })));
        home(&fake, &machine).await.unwrap();
        fake.late_things_appear();
        home(&fake, &machine).await.unwrap_err();
    });
}
