//! How many machines fit. The watch complains when the platform has to say that it is full: the
//! fleet counts first, and asks only for what fits.

use crate::orders::actors::actor;
use crate::orders::in_every_order;
use crate::stage::{Stage, app, fork_of, play, room_for, settle, shared};
use std::sync::{Arc, Mutex};
use yours_core::formats::release::AppSource;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, SecondApp, WorldCopy};
use yours_core::ports::platform::{Machines, Phase, Size, Which};
use yours_fleet::machines::Settings;
use yours_testkit::build::{main_app, point, version};
use yours_testkit::platform::{PlatformCall, PlatformFault, Server};

const PEOPLE: [&str; 8] = ["p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8"];

/// All ask at once and nobody gives back. Exactly as many as fit get a machine.
#[test]
fn many_new_people_at_the_limit_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::with_room_for(2).await;
        let got = Arc::new(Mutex::new((Vec::new(), 0)));
        let actors = PEOPLE[..3].iter().map(|name| {
            let (stage, got) = (stage.clone(), got.clone());
            actor(name, async move {
                match stage.lease(&fork_of(name)).await {
                    Ok(held) => got.lock().unwrap().0.push(held),
                    Err(FleetError::Full) => got.lock().unwrap().1 += 1,
                    Err(other) => panic!("{name}: {other:?}"),
                }
            })
        });
        order.play(&stage, actors.collect()).await;
        let (held, full) = {
            let got = got.lock().unwrap();
            (got.0.len(), got.1)
        };
        assert_eq!((held, full), (2, 1));
        let all = Machines::list(&*stage.platform, &Which::AllOurs).await;
        assert_eq!(all.unwrap().len(), 2, "the third left nothing");
    });
}

/// The same with sleepers: waking needs room too.
#[test]
fn many_sleepers_at_the_limit() {
    play(async {
        let stage = Stage::new().await;
        for name in PEOPLE {
            stage.visit(&fork_of(name)).await.unwrap();
        }
        stage.put_idle_to_sleep().await;
        stage.platform.set_server(room_for(3));
        let requests = PEOPLE.map(|name| {
            let stage = stage.clone();
            tokio::spawn(async move { stage.lease(&fork_of(name)).await })
        });
        let (mut held, mut full) = (Vec::new(), Vec::new());
        for (request, name) in requests.into_iter().zip(PEOPLE) {
            match request.await.unwrap() {
                Ok(lease) => held.push(lease),
                Err(FleetError::Full) => full.push(name),
                Err(other) => panic!("{name}: {other:?}"),
            }
        }
        assert_eq!((held.len(), full.len()), (3, 5));
        assert_eq!(stage.watch.count("wake"), 3);

        // Whoever got no place gets one when somebody is done.
        let done = held.remove(0);
        let machine = done.machine.clone();
        done.finish();
        stage.lease(&fork_of(full[0])).await.unwrap();
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep));
        stage.assert_clean();
    });
}

/// One place, one idle fork in it. Its person comes back just when it has to make room.
#[test]
fn making_room_and_a_request_for_the_idle_fork_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::with_room_for(1).await;
        stage.visit(&fork_of("ana")).await.unwrap();
        let got = Arc::new(Mutex::new(Vec::new()));
        let actors = ["bea", "ana"].map(|name| {
            let (stage, got) = (stage.clone(), got.clone());
            actor(name, async move {
                match stage.lease(&fork_of(name)).await {
                    Ok(held) => {
                        stage.watch.turn(format!("{name} has the answer")).await;
                        got.lock().unwrap().push(name);
                        held.finish();
                    }
                    Err(FleetError::Full) => {}
                    Err(other) => panic!("{name}: {other:?}"),
                }
            })
        });
        order.play(&stage, actors.into()).await;
        assert!(!got.lock().unwrap().is_empty(), "both were sent away");
        for name in ["ana", "bea"] {
            stage.visit(&fork_of(name)).await.unwrap();
        }
        stage.assert_clean();
    });
}

#[test]
fn the_fork_that_was_idle_longest_makes_room() {
    play(async {
        let stage = Stage::with_room_for(3).await;
        let mut machines = Vec::new();
        for name in ["ana", "bea", "cleo"] {
            machines.push(stage.visit(&fork_of(name)).await.unwrap());
            stage.clock.pass(1);
        }
        // Ana started first and was used last. Bea is in use.
        stage.visit(&fork_of("ana")).await.unwrap();
        let bea = stage.lease(&fork_of("bea")).await.unwrap();
        stage.lease(&fork_of("dora")).await.unwrap();
        let phases = [
            stage.phase(&machines[0]).await,
            stage.phase(&machines[1]).await,
            stage.phase(&machines[2]).await,
        ];
        let (awake, asleep) = (Ok(Phase::Running), Ok(Phase::Asleep));
        assert_eq!(phases, [awake.clone(), awake, asleep]);
        bea.finish();
        stage.assert_clean();
    });
}

/// Whatever goes wrong, the place is free again for the next person.
#[test]
fn a_start_that_failed_gives_its_room_back() {
    for call in [
        PlatformCall::CreateNetwork,
        PlatformCall::CopyBootDisk,
        PlatformCall::Fork,
        PlatformCall::Arrived,
    ] {
        play(async {
            let stage = Stage::with_room_for(1).await;
            let before = stage.platform.everything();
            stage.platform.faults.next(call, PlatformFault::Refused);
            let failed = stage.lease(&fork_of("ana")).await;
            assert!(failed.is_err(), "{call:?}");
            settle().await;
            assert_eq!(stage.platform.everything(), before, "{call:?}");
            stage.lease(&fork_of("bea")).await.unwrap();
            stage.assert_clean();
        });
    }
}

/// The same for a fork that could not be woken.
#[test]
fn a_wake_that_failed_gives_its_room_back() {
    play(async {
        let stage = Stage::with_room_for(1).await;
        stage.visit(&fork_of("ana")).await.unwrap();
        stage.put_idle_to_sleep().await;
        let fault = PlatformFault::NotNow;
        stage.platform.faults.next(PlatformCall::Wake, fault);
        // The fleet may try again at once, or say that it failed.
        if let Ok(held) = stage.lease(&fork_of("ana")).await {
            held.finish();
        }
        stage.visit(&fork_of("bea")).await.unwrap();
        stage.visit(&fork_of("ana")).await.unwrap();
        stage.assert_clean();
    });
}

/// The server is not ours alone.
#[test]
fn machines_of_others_take_room_too() {
    play(async {
        let stage = Stage::with_room_for(2).await;
        let ana = stage.lease(&fork_of("ana")).await.unwrap();
        let AppSource::Image { reference } = app("a") else {
            unreachable!("it is an image")
        };
        let size = Settings::default().app;
        let foreign = stage.platform.add_foreign_machine(&reference, size);
        let foreign = foreign.unwrap();
        let bea = stage.lease(&fork_of("bea")).await;
        assert_eq!(bea.err(), Some(FleetError::Full));
        ana.finish();
        stage.lease(&fork_of("bea")).await.unwrap();
        // It runs on: nobody but its owner may touch it.
        let there = stage.platform.everything();
        assert!(there.contains(&foreign.to_string()));
        stage.assert_clean();
    });
}

/// A test world needs two places. With only one, it does not take that one either.
#[test]
fn a_test_world_that_does_not_fit_leaves_nothing() {
    play(async {
        let stage = Stage::new().await;
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(version("steps")),
            app: stage.base().await,
            serves: main_app("release-1"),
            database: stage.database().await,
        };
        // The machine that the database point was taken from is still there, so it is 2 and 1.
        stage.platform.set_server(room_for(2));
        let before = stage.platform.everything();
        let world = stage.fleet.copy_world(&copy).await;
        assert_eq!(world.err(), Some(FleetError::Full));
        settle().await;
        assert_eq!(stage.platform.everything(), before);
        stage.lease(&fork_of("ana")).await.unwrap();
        stage.assert_clean();
    });
}

/// The same with a second app: one byte less than both apps and the database need is too little.
#[test]
fn a_test_world_for_two_apps_needs_room_for_both() {
    play(async {
        let stage = Stage::new().await;
        let base = stage.base().await;
        let copy = WorldCopy {
            made_for: MadeFor::Check(version("steps")),
            app: base.clone(),
            serves: main_app("release-1"),
            database: stage.database().await,
            beside: Some(SecondApp {
                app: base,
                serves: main_app("release-2"),
            }),
        };
        let before = stage.platform.everything();
        let settings = Settings::default();
        // The machine that the database point comes from is still there.
        let there = settings.app.memory_bytes;
        let needs = there + 2 * settings.app.memory_bytes + settings.database.memory_bytes;
        for (total_bytes, fits) in [(needs - 1, false), (needs, true)] {
            stage.platform.set_server(Server {
                total_bytes,
                ..room_for(0)
            });
            let world = stage.fleet.copy_world(&copy).await;
            assert_eq!(world.is_ok(), fits, "{total_bytes}: {world:?}");
            if !fits {
                assert_eq!(world.err(), Some(FleetError::Full));
                settle().await;
                assert_eq!(stage.platform.everything(), before);
            }
        }
        stage.assert_clean();
    });
}

/// Whoever is asleep would have to wake up again, and for nothing.
#[test]
fn a_second_app_without_a_clean_point_costs_nobody_their_machine() {
    play(async {
        // The machine that the database point comes from takes one place, and Ana's fork the other one.
        let stage = Stage::with_room_for(2).await;
        let copy = WorldCopy {
            made_for: MadeFor::Check(version("steps")),
            app: stage.base().await,
            serves: main_app("release-1"),
            database: stage.database().await,
            beside: Some(SecondApp {
                app: point("no-such-point"),
                serves: main_app("release-2"),
            }),
        };
        let ana = stage.visit(&fork_of("ana")).await.unwrap();
        let before = stage.watch.calls().len();
        let world = stage.fleet.copy_world(&copy).await;
        assert_eq!(world.err(), Some(FleetError::NotBuilt));
        let calls = stage.watch.calls().split_off(before);
        assert!(calls.iter().all(|call| call.asks), "it only asked");
        assert_eq!(stage.phase(&ana).await, Ok(Phase::Running));
        stage.assert_clean();
    });
}

/// What it says is what happens: the worlds are made after it, and they fit exactly if it says so.
#[test]
fn the_room_for_worlds_is_what_they_take() {
    play(async {
        for worlds in [1, 2, 5] {
            let settings = Settings::default();
            let world = settings.app.memory_bytes + settings.database.memory_bytes;
            let needs_bytes = worlds as u64 * world;
            for (missing, fits) in [(0, true), (1, false)] {
                let stage = Stage::new().await;
                let copy = WorldCopy {
                    beside: None,
                    made_for: MadeFor::Check(version("steps")),
                    app: stage.base().await,
                    serves: main_app("release-1"),
                    database: stage.database_in_its_size().await,
                };
                // The machine that the database point comes from is still there.
                stage.platform.set_server(Server {
                    total_bytes: settings.database.memory_bytes + needs_bytes - missing,
                    ..room_for(0)
                });
                let room = stage.fleet.free_room().await.unwrap();
                assert_eq!(room.taken_by(worlds), needs_bytes);
                assert_eq!(room.with_idle(), needs_bytes - missing);
                assert_eq!(room.taken_by(worlds) <= room.with_idle(), fits);
                let mut made = 0;
                while made < worlds && stage.fleet.copy_world(&copy).await.is_ok() {
                    made += 1;
                }
                assert_eq!(made == worlds, fits, "{made} of {worlds}");
                stage.assert_clean();
            }
        }
    });
}

/// Nobody has to change a second number when the machines get another size.
#[test]
fn the_need_of_the_worlds_comes_from_the_settings() {
    play(async {
        let stage = Stage::new().await;
        let size = |mib: u64| Size {
            processors: 1,
            memory_bytes: mib << 20,
        };
        let settings = Settings {
            app: size(100),
            database: size(700),
            ..Settings::default()
        };
        let room = stage.fleet_with(settings).free_room().await;
        assert_eq!(room.unwrap().taken_by(5), 4000 << 20);
    });
}

/// Ana's fork is idle, and somebody uses Bea's. It is only a look: Ana's fork runs on, and the room is still
/// there for the next one.
#[test]
fn idle_forks_are_room_for_worlds_and_stay_awake() {
    play(async {
        let stage = Stage::with_room_for(4).await;
        let ana = stage.lease(&fork_of("ana")).await.unwrap();
        let machine = ana.machine.clone();
        ana.finish();
        let _bea = stage.lease(&fork_of("bea")).await.unwrap();
        let place = Settings::default().app.memory_bytes;
        for _ in 0..3 {
            let room = stage.fleet.free_room().await.unwrap();
            assert_eq!(room.with_idle(), 3 * place, "all but the one of Bea");
        }
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Running));
        assert_eq!(stage.watch.count("sleep"), 0);

        // Asleep, it takes no room. It must not count twice.
        stage.put_idle_to_sleep().await;
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep));
        let room = stage.fleet.free_room().await.unwrap();
        assert_eq!(room.with_idle(), 3 * place);
        stage.assert_clean();
    });
}

#[test]
fn without_an_answer_of_the_platform_nobody_knows_the_room() {
    play(async {
        let stage = Stage::new().await;
        let faults = &stage.platform.faults;
        faults.next(PlatformCall::Room, PlatformFault::Lost);
        let room = stage.fleet.free_room().await;
        assert!(matches!(room, Err(FleetError::Platform(_))), "{room:?}");
        assert_eq!(stage.platform.faults.left(), 0);
    });
}

/// Whoever asks must not put somebody's app to sleep, also not one that is idle. So it is told apart.
#[test]
fn an_idle_app_that_is_awake_is_no_free_room() {
    play(async {
        let stage = Stage::with_room_for(3).await;
        let app = Settings::default().app.memory_bytes;
        let free = async || {
            let room = stage.fleet.free_room().await.unwrap();
            assert_eq!(room.app_bytes, app);
            let database = Settings::default().database.memory_bytes;
            assert_eq!(room.database_bytes, database);
            (room.bytes / app, room.idle_bytes / app)
        };
        assert_eq!(free().await, (3, 0));
        let ana = stage.lease(&fork_of("ana")).await.unwrap();
        assert_eq!(free().await, (2, 0), "she uses it");
        ana.finish();
        assert_eq!(free().await, (2, 1), "her app is idle, and awake");
        stage.put_idle_to_sleep().await;
        assert_eq!(free().await, (3, 0));
        stage.assert_clean();
    });
}

/// Everybody uses the app of a shared version, so it never goes to sleep to make room.
#[test]
fn only_what_may_go_to_sleep_counts_as_idle() {
    play(async {
        let stage = Stage::with_room_for(3).await;
        stage.visit(&shared()).await.unwrap();
        let idle = async |stage: &Stage| stage.fleet.free_room().await.unwrap().idle_bytes;
        assert_eq!(idle(&stage).await, 0);
        stage.visit(&fork_of("ana")).await.unwrap();
        let app = Settings::default().app.memory_bytes;
        assert_eq!(idle(&stage).await, app);
        // A row can be wrong about a machine, for example after a crash. The platform knows.
        let ana = stage.visit(&fork_of("ana")).await.unwrap();
        Machines::sleep(&*stage.platform, &ana).await.unwrap();
        assert_eq!(idle(&stage).await, 0);
    });
}
