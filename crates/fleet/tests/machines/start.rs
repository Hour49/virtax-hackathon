//! How a fork is made, and when it may answer.

use crate::stage::{Stage, fork_of, play, settle};
use std::time::Duration;
use tokio::time::Instant;
use yours_core::ids::PointId;
use yours_core::machine::Purpose;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, NewBuild, SecondApp, WorldCopy};
use yours_core::ports::guest::Workspace;
use yours_core::ports::platform::{Machines, PlatformError, Points, Which};
use yours_core::serves::World;
use yours_fleet::machines::Settings;
use yours_testkit::build::{file, main_app, version};
use yours_testkit::guest::BROKEN;
use yours_testkit::platform::{PlatformCall, PlatformFault};

#[test]
fn two_people_on_one_version_have_two_forks_on_two_networks() {
    play(async {
        let stage = Stage::new().await;
        let ana = stage.lease(&fork_of("ana")).await.unwrap();
        let bea = stage.lease(&fork_of("bea")).await.unwrap();
        assert_ne!(ana.machine, bea.machine);
        let platform = &stage.platform;
        let networks = [&ana, &bea].map(|held| platform.network(&held.machine).unwrap());
        assert_ne!(networks[0], networks[1]);
        let disks = [&ana, &bea].map(|held| platform.disk(&held.machine).unwrap());
        assert_ne!(disks[0], disks[1]);
        for (held, network, disk) in [
            (&ana, &networks[0], &disks[0]),
            (&bea, &networks[1], &disks[1]),
        ] {
            let row = stage.row(&held.machine).await;
            assert_eq!((&row.network, &row.disk), (network, disk));
        }
        stage.assert_clean();
    });
}

/// The first packets of a new fork can get lost. The watch says if one question may take long.
#[test]
fn a_fork_that_runs_and_does_not_answer_at_first_is_asked_again() {
    play(async {
        let stage = Stage::new().await;
        let asked = stage.watch.count("ask the app");
        stage.watch.silence(2);
        let begin = Instant::now();
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        assert!(begin.elapsed() < Duration::from_secs(5));
        assert_eq!(stage.watch.count("ask the app") - asked, 3);
        stage.assert_clean();

        // The same after it was woken.
        let machine = held.machine.clone();
        held.finish();
        stage.put_idle_to_sleep().await;
        stage.watch.silence(2);
        let asked = stage.watch.count("ask the app");
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        assert_eq!(held.machine, machine);
        assert_eq!(stage.watch.count("ask the app") - asked, 3);
        stage.assert_clean();
    });
}

/// "Nobody listens yet" is no slow app: it is asked again soon, and none of the questions gets a long time.
#[test]
fn a_fork_in_which_nobody_listens_yet_is_asked_with_short_questions_only() {
    play(async {
        let stage = Stage::new().await;
        for _ in 0..5 {
            let faults = &stage.platform.faults;
            faults.next(PlatformCall::Send, PlatformFault::Refused);
        }
        let asked = stage.watch.count("ask the app");
        let begin = Instant::now();
        stage.lease(&fork_of("ana")).await.unwrap();
        assert!(begin.elapsed() < Duration::from_secs(3));
        assert_eq!(stage.watch.count("ask the app") - asked, 6);
        stage.assert_clean();
    });
}

/// The visitor sees a page that says so, and the start goes on without them.
#[test]
fn a_slow_start_goes_on_and_the_next_request_finds_it() {
    play(async {
        let stage = Stage::new().await;
        let forks = stage.watch.count("fork");
        // 10.6 seconds, so longer than a visitor waits.
        stage.watch.silence(3);
        for _ in 0..2 {
            let begin = Instant::now();
            let lease = stage.lease(&fork_of("ana")).await;
            // The second one may already find it ready.
            if let Err(error) = &lease {
                assert_eq!(*error, FleetError::StillStarting);
            }
            let limit = Settings::default().answer_within;
            assert!(begin.elapsed() <= limit + Duration::from_secs(1));
            if begin.elapsed() < limit {
                assert!(lease.is_ok());
            }
        }
        tokio::time::sleep(Settings::default().start_within).await;
        stage.lease(&fork_of("ana")).await.unwrap();
        assert_eq!(stage.watch.count("fork") - forks, 1);
        stage.assert_clean();
    });
}

#[test]
fn a_fork_that_never_answers_is_removed() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        stage.watch.silence(u32::MAX);
        let begin = Instant::now();
        let first = stage.lease(&fork_of("ana")).await.err();
        assert_eq!(first, Some(FleetError::StillStarting));
        // Whoever waits when the limit is reached hears that it cannot start.
        let mut last = first;
        for _ in 0..20 {
            if matches!(last, Some(FleetError::CannotStart { .. })) {
                break;
            }
            last = stage.lease(&fork_of("ana")).await.err();
        }
        assert!(
            matches!(last, Some(FleetError::CannotStart { .. })),
            "{last:?}"
        );
        // However long the last question may take.
        let limit = Settings::default().start_within;
        assert!(begin.elapsed() <= limit + Duration::from_secs(1));
        settle().await;
        assert_eq!(stage.platform.everything(), before);
        assert_eq!(stage.rows().await, []);

        stage.watch.silence(0);
        stage.lease(&fork_of("ana")).await.unwrap();
        stage.assert_clean();
    });
}

/// An app that answers with an error is not asked again and again.
#[test]
fn an_app_that_says_it_is_broken_fails_at_once_and_leaves_nothing() {
    play(async {
        let stage = Stage::new().await;
        let base = stage.base().await;
        let before = stage.platform.everything();
        let build = NewBuild {
            version: version("broken"),
            parent: base,
            files: vec![file("pages/steps.php", BROKEN)],
        };
        let begin = Instant::now();
        let built = stage.fleet.publish(&build).await;
        assert!(matches!(built, Err(FleetError::CannotStart { .. })));
        assert!(begin.elapsed() < Duration::from_secs(5));
        settle().await;
        assert_eq!(stage.platform.everything(), before);
        assert_eq!(stage.rows().await, []);
        stage.assert_clean();
    });
}

/// Only the points stay. Nobody retires the machine that a point was taken from.
#[test]
fn building_leaves_only_the_points() {
    play(async {
        let stage = Stage::new().await;
        settle().await;
        assert_eq!(stage.platform.everything().len(), 3);
        assert_eq!(stage.rows().await, []);
        stage.assert_clean();
    });
}

#[test]
fn a_point_that_fails_is_removed_and_taken_again() {
    play(async {
        let stage = Stage::new().await;
        let base = stage.base().await;
        for failures in [1, 2, 3] {
            let before = stage.platform.everything().len();
            for _ in 0..failures {
                let why = PlatformFault::Refused;
                stage.platform.faults.next(PlatformCall::PointReady, why);
            }
            let built = stage.publish(&format!("child-{failures}"), &base).await;
            // It is taken again twice at most.
            assert_eq!(built.is_ok(), failures < 3, "{failures}: {built:?}");
            assert_eq!(stage.platform.faults.left(), 0);
            settle().await;
            let now = stage.platform.everything().len();
            assert_eq!(now - before, usize::from(built.is_ok()), "{failures}");
        }
        stage.assert_clean();
    });
}

#[test]
fn a_workspace_goes_away_with_its_lease() {
    play(async {
        let stage = Stage::new().await;
        let base = stage.base().await;
        let before = stage.platform.everything();
        for is_finished in [true, false] {
            let lease = stage.fleet.workspace(&base).await.unwrap();
            let machine = lease.machine().clone();
            let row = stage.row(&machine).await;
            assert_eq!(row.purpose, Purpose::Workspace { from: base.clone() });
            let files = Workspace::read_all(&*stage.platform, &machine).await;
            assert!(!files.unwrap().is_empty());
            if is_finished {
                lease.finish();
            } else {
                drop(lease);
            }
            settle().await;
            assert_eq!(stage.platform.everything(), before);
            assert_eq!(stage.rows().await, []);
        }
        stage.assert_clean();
    });
}

/// Its machines reach each other, and nobody else's.
#[test]
fn a_test_world_has_one_network_of_its_own() {
    play(async {
        let stage = Stage::new().await;
        let points = Points::list(&*stage.platform, &Which::AllOurs).await;
        assert_eq!(points.unwrap().len(), 3);
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(version("steps")),
            app: stage.base().await,
            serves: main_app("release-1"),
            database: stage.database().await,
        };
        let one = stage.fleet.copy_world(&copy).await.unwrap();
        let two = stage.fleet.copy_world(&copy).await.unwrap();
        let network = |machine| stage.platform.network(machine).unwrap();
        assert_eq!(network(&one.app), network(&one.database));
        assert_eq!(network(&two.app), network(&two.database));
        assert_ne!(network(&one.app), network(&two.app));
        let world = World::Test(one.id);
        let held = stage.lease_in(&world, &main_app("release-1")).await;
        assert_eq!(held.unwrap().machine, one.app);
        stage.assert_clean();
    });
}

/// Nobody may get a world in which only one of them works.
#[test]
fn a_test_world_with_a_broken_app_leaves_nothing() {
    play(async {
        let stage = Stage::new().await;
        let (good, broken) = (stage.base().await, stage.broken_app(BROKEN).await);
        let database = stage.database().await;
        let before = stage.platform.everything();
        let rows = stage.rows().await;
        for (first, second) in [(&good, &broken), (&broken, &good)] {
            let copy = WorldCopy {
                made_for: MadeFor::Check(version("steps")),
                app: first.clone(),
                serves: main_app("release-1"),
                database: database.clone(),
                beside: Some(SecondApp {
                    app: second.clone(),
                    serves: main_app("release-2"),
                }),
            };
            let world = stage.fleet.copy_world(&copy).await;
            let is_broken = matches!(world, Err(FleetError::CannotStart { .. }));
            assert!(is_broken, "{world:?}");
            settle().await;
            assert_eq!(stage.platform.everything(), before);
            assert_eq!(stage.rows().await, rows);
        }
        stage.assert_clean();
    });
}

/// virtax can lose a machine while it starts. The point is still there, so nobody may hear that the app was never
/// built: a wish would end for good, and its next try would have worked.
#[test]
fn a_machine_that_is_lost_while_it_starts_is_no_app_that_was_never_built() {
    #[derive(Debug, Clone, Copy)]
    enum Makes {
        Version,
        World,
        Fork,
    }
    async fn make(stage: &Stage, what: Makes, database: &PointId) -> Result<(), FleetError> {
        match what {
            Makes::Version => {
                let base = stage.base().await;
                stage.publish("child", &base).await.map(drop)
            }
            Makes::World => {
                let copy = WorldCopy {
                    beside: None,
                    made_for: MadeFor::Check(version("steps")),
                    app: stage.base().await,
                    serves: main_app("release-1"),
                    database: database.clone(),
                };
                stage.fleet.copy_world(&copy).await.map(drop)
            }
            Makes::Fork => stage.lease(&fork_of("ana")).await.map(drop),
        }
    }
    play(async {
        for what in [Makes::Version, Makes::World, Makes::Fork] {
            let stage = Stage::new().await;
            // It stays.
            let database = stage.database().await;
            let before = stage.platform.everything();
            stage.watch.hold(true);
            let makes = {
                let (stage, database) = (stage.clone(), database.clone());
                tokio::spawn(async move { make(&stage, what, &database).await })
            };
            loop {
                settle().await;
                if stage.watch.waiting()[0] == "the answer of fork" {
                    break;
                }
                stage.watch.let_go(0);
            }
            let machines = Machines::list(&*stage.platform, &Which::AllOurs).await;
            // Not the one of the database.
            let new = |id: &str| before.iter().all(|there| there != id);
            for machine in machines.unwrap() {
                if !new(machine.id.as_str()) {
                    continue;
                }
                let removed = Machines::remove(&*stage.platform, &machine.id).await;
                removed.unwrap();
            }
            stage.watch.hold(false);
            let gone = Err(FleetError::Platform(PlatformError::Gone));
            assert_eq!(makes.await.unwrap(), gone, "{what:?}");
            settle().await;
            assert_eq!(stage.platform.everything(), before, "{what:?}");

            make(&stage, what, &database).await.unwrap();
        }
    });
}
