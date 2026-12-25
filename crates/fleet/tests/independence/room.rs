//! Room is reserved without a lock, so two starts at once must not count wrong.

use crate::interrupted::{begin, only_the_newest_goes_on};
use crate::orders::actors::{Actor, actor};
use crate::orders::in_every_order;
use crate::stage::{Held, Stage, fork_of, play, settle};
use crate::watch::Loses;
use std::sync::{Arc, Mutex};
use tokio::time::Instant;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, WorldCopy};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Capacity, Phase, PlatformError};
use yours_testkit::build::{main_app, version};
use yours_testkit::platform::{PlatformCall, PlatformFault};

/// Who got a machine and keeps it, and how many were sent away.
#[derive(Default)]
struct Got {
    held: Vec<Held>,
    full: usize,
}

fn stays(name: &'static str, stage: &Stage, got: &Arc<Mutex<Got>>) -> Actor {
    let (stage, got) = (stage.clone(), got.clone());
    actor(name, async move {
        match stage.lease(&fork_of(name)).await {
            Ok(held) => got.lock().unwrap().held.push(held),
            Err(FleetError::Full) => got.lock().unwrap().full += 1,
            Err(other) => panic!("{name}: {other:?}"),
        }
    })
}

/// Two new people come at once. `idle` forks sleep if they have to.
fn two_come(places: u64, idle: &[&str], gets: (usize, usize)) {
    in_every_order(async |order| {
        let stage = Stage::with_room_for(places).await;
        for name in idle {
            stage.visit(&fork_of(name)).await.unwrap();
            stage.clock.pass(1);
        }
        let got = Arc::<Mutex<Got>>::default();
        let actors = ["bea", "cleo"].map(|name| stays(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        let got = got.lock().unwrap();
        assert_eq!((got.held.len(), got.full), gets);
    });
}

#[test]
fn two_starts_with_room_for_one_in_every_order() {
    two_come(1, &[], (1, 1));
}

/// One takes the free place, and the other one puts Ana's fork to sleep.
#[test]
fn one_starts_and_the_other_makes_room_in_every_order() {
    two_come(2, &["ana"], (2, 0));
}

#[test]
fn two_starts_put_two_idle_forks_to_sleep_in_every_order() {
    two_come(2, &["ana", "dora"], (2, 0));
}

/// Bea's machine is there already, and the answer that says so never comes. So the platform's number
/// has it in it, and Ana's place is free again as soon as her fork sleeps, or is gone because it slept too often.
#[test]
fn a_place_that_was_made_counts_while_another_start_is_on_its_way() {
    let fork = play(async {
        let other = Stage::with_room_for(2).await;
        other.visit(&fork_of("ana")).await.unwrap();
        let before = other.watch.calls().len();
        other.visit(&fork_of("bea")).await.unwrap();
        let calls = other.watch.calls().split_off(before);
        calls.iter().position(|call| call.name == "fork").unwrap()
    });
    for (sleeps, then) in [(0, Ok(Phase::Asleep)), (100, Err(PlatformError::Gone))] {
        play(ana_gives_her_place(fork, sleeps, then));
    }
}

async fn ana_gives_her_place(fork: usize, sleeps: u32, then: Result<Phase, PlatformError>) {
    let stage = Stage::with_room_for(2).await;
    let ana = stage.visit(&fork_of("ana")).await.unwrap();
    let mut row = stage.row(&ana).await;
    row.sleeps = sleeps;
    stage.ledger.save_machine(&row).await.unwrap();
    stage.watch.lose(fork, Loses::CrashAfter);
    let person = stage.clone();
    tokio::spawn(async move { drop(person.lease(&fork_of("bea")).await) });
    settle().await;
    assert_eq!(
        stage.platform.room().await.unwrap().declared_bytes,
        512 << 20
    );
    let _cleo = stage.lease(&fork_of("cleo")).await.unwrap();
    assert_eq!(stage.phase(&ana).await, then, "{sleeps} sleeps");
    let full = stage.lease(&fork_of("dora")).await.err();
    assert_eq!(full, Some(FleetError::Full), "{sleeps} sleeps");
    stage.assert_clean();
}

/// The same two forks, but they have slept so often that they go away instead. Their places count as well.
#[test]
fn two_starts_remove_two_forks_that_slept_often_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::with_room_for(2).await;
        for name in ["ana", "dora"] {
            let machine = stage.visit(&fork_of(name)).await.unwrap();
            let mut row = stage.row(&machine).await;
            row.sleeps = 100;
            stage.ledger.save_machine(&row).await.unwrap();
            stage.clock.pass(1);
        }
        let got = Arc::<Mutex<Got>>::default();
        let actors = ["bea", "cleo"].map(|name| stays(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        let got = got.lock().unwrap();
        assert_eq!((got.held.len(), got.full), (2, 0));
        assert_eq!(stage.watch.count("sleep"), 0);
    });
}

/// Ana's fork slept so often that it goes away when Bea needs its room, and Ana comes back at that moment. One of them
/// gets the place, with a machine that runs.
#[test]
fn whoever_comes_back_while_their_fork_makes_room_for_somebody_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::with_room_for(1).await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        let mut row = stage.row(&machine).await;
        row.sleeps = 100;
        stage.ledger.save_machine(&row).await.unwrap();
        stage.clock.pass(1);
        let got = Arc::<Mutex<Got>>::default();
        let actors = ["ana", "bea"].map(|name| stays(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        let (held, full) = {
            let mut got = got.lock().unwrap();
            (std::mem::take(&mut got.held), got.full)
        };
        assert_eq!((held.len(), full), (1, 1));
        assert_eq!(stage.phase(&held[0].machine).await, Ok(Phase::Running));
        assert_eq!(stage.watch.count("sleep"), 0);
    });
}

/// Waking needs room like starting.
#[test]
fn a_wake_and_a_start_with_room_for_one_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        stage.visit(&fork_of("bea")).await.unwrap();
        stage.put_idle_to_sleep().await;
        stage.platform.set_server(crate::stage::room_for(1));
        let got = Arc::<Mutex<Got>>::default();
        let actors = ["bea", "cleo"].map(|name| stays(name, &stage, &got));
        order.play(&stage, actors.into()).await;
        let got = got.lock().unwrap();
        assert_eq!((got.held.len(), got.full), (1, 1));
    });
}

#[test]
fn a_fork_that_does_not_sleep_does_not_keep_the_others_from_making_room() {
    play(async {
        let stage = Stage::with_room_for(2).await;
        let mut machines = Vec::new();
        for name in ["ana", "bea"] {
            machines.push(stage.visit(&fork_of(name)).await.unwrap());
            stage.clock.pass(1);
        }
        let fault = PlatformFault::NotNow;
        stage.platform.faults.next(PlatformCall::Sleep, fault);
        stage.lease(&fork_of("cleo")).await.unwrap();
        assert_eq!(stage.phase(&machines[1]).await, Ok(Phase::Asleep));
        stage.assert_clean();
    });
}

/// Somebody puts Ana's fork to sleep, and that takes for ever. The next one takes Bea's.
#[test]
fn a_fork_that_takes_for_ever_to_sleep_is_passed_over() {
    play(async {
        let stage = Stage::with_room_for(2).await;
        let mut machines = Vec::new();
        for name in ["ana", "bea"] {
            machines.push(stage.visit(&fork_of(name)).await.unwrap());
            stage.clock.pass(1);
        }
        let sleep = {
            let other = Stage::with_room_for(1).await;
            other.visit(&fork_of("ana")).await.unwrap();
            let before = other.watch.calls().len();
            other.visit(&fork_of("cleo")).await.unwrap();
            let calls = other.watch.calls().split_off(before);
            calls.iter().position(|call| call.name == "sleep").unwrap()
        };
        stage.watch.lose(sleep, Loses::CrashBefore);
        let person = stage.clone();
        let slow = tokio::spawn(async move { person.lease(&fork_of("cleo")).await.is_ok() });
        settle().await;
        assert_eq!(stage.watch.count("sleep"), 1);
        let now = Instant::now();
        stage.lease(&fork_of("dora")).await.unwrap();
        assert_eq!(Instant::now(), now);
        assert_eq!(stage.phase(&machines[1]).await, Ok(Phase::Asleep));
        assert!(!slow.is_finished());
        stage.assert_clean();
    });
}

/// Bea comes and stops after any number of calls, or before the answer of one: also when her call
/// has happened and nobody told her. Cleo comes and stops somewhere too. Then Bea does all that she
/// can, and Cleo goes on last. The watch says if a machine starts or wakes without room.
///
/// The orders above rarely let anybody wait for so long: each step of it is a difference.
fn both_pause(places: u64, idle: &[&str], bea_sleeps: bool, gets: (usize, usize)) {
    let scene = async |[first, second]: [usize; 2]| {
        let stage = Stage::new().await;
        if bea_sleeps {
            stage.visit(&fork_of("bea")).await.unwrap();
            stage.put_idle_to_sleep().await;
        }
        stage.platform.set_server(crate::stage::room_for(places));
        let _busy = stage.lease(&fork_of("busy")).await.unwrap();
        for name in idle {
            stage.visit(&fork_of(name)).await.unwrap();
            stage.clock.pass(1);
        }
        let got = Arc::<Mutex<Got>>::default();
        let [bea, cleo] = ["bea", "cleo"].map(|name| stays(name, &stage, &got));
        let bea = begin(&stage, first, bea.does).await;
        let cleo = tokio::spawn(cleo.does);
        settle().await;
        for _ in 0..second {
            if stage.watch.waiting().len() > 1 {
                stage.watch.let_go(1);
                settle().await;
            }
        }
        let paused = [!bea.is_finished(), !cleo.is_finished()];
        if !stage.watch.waiting().is_empty() {
            stage.watch.let_go(0);
        }
        only_the_newest_goes_on(&stage).await;
        bea.await.unwrap();
        cleo.await.unwrap();
        let got = got.lock().unwrap();
        let numbers = (got.held.len(), got.full);
        assert_eq!(numbers, gets, "after {first} and {second} calls");
        stage.assert_clean();
        paused
    };
    let mut played = 0;
    for first in 0.. {
        let mut paused = [true; 2];
        for second in 0.. {
            paused = play(scene([first, second]));
            played += 1;
            if !paused[1] || second > 60 {
                break;
            }
        }
        if !paused[0] {
            break;
        }
    }
    assert!(played > 100, "{played}");
}

#[test]
fn one_place_and_a_late_start() {
    both_pause(2, &[], false, (1, 1));
}

#[test]
fn two_places_and_a_late_start() {
    both_pause(3, &[], false, (2, 0));
}

#[test]
fn one_idle_fork_and_a_late_sleep() {
    both_pause(2, &["ana"], false, (1, 1));
}

#[test]
fn two_idle_forks_and_a_late_sleep() {
    both_pause(3, &["ana", "dora"], false, (2, 0));
}

#[test]
fn one_idle_fork_and_a_late_wake() {
    both_pause(2, &["ana"], true, (1, 1));
}

#[test]
fn two_idle_forks_and_a_late_wake() {
    both_pause(3, &["ana", "dora"], true, (2, 0));
}

/// A test world needs three places. Not even all idle forks together make so much room.
#[test]
fn nobody_goes_to_sleep_for_something_that_does_not_fit_anyway() {
    play(async {
        let stage = Stage::new().await;
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(version("steps")),
            app: stage.base().await,
            serves: main_app("release-1"),
            database: stage.school("release-1").await,
        };
        let _main = stage.lease(&main_app("release-1")).await.unwrap();
        let ana = stage.visit(&fork_of("ana")).await.unwrap();
        let _bea = stage.lease(&fork_of("bea")).await.unwrap();
        stage.platform.set_server(crate::stage::room_for(4));
        let full = stage.fleet.copy_world(&copy).await;
        assert_eq!(full, Err(FleetError::Full));
        assert_eq!(stage.phase(&ana).await, Ok(Phase::Running));
        // One place more, and it is worth it.
        stage.platform.set_server(crate::stage::room_for(5));
        stage.fleet.copy_world(&copy).await.unwrap();
        assert_eq!(stage.phase(&ana).await, Ok(Phase::Asleep));
        stage.assert_clean();
    });
}
