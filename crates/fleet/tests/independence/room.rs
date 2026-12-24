//! Room is reserved without a lock, so two starts at once must not count wrong.

use crate::orders::actors::{Actor, actor};
use crate::orders::in_every_order;
use crate::stage::{Held, Stage, fork_of, play, settle};
use crate::watch::Loses;
use std::sync::{Arc, Mutex};
use tokio::time::Instant;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::platform::{Capacity, Phase};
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
/// has it in it, and Ana's place is free again as soon as her fork sleeps.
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
    play(async {
        let stage = Stage::with_room_for(2).await;
        let ana = stage.visit(&fork_of("ana")).await.unwrap();
        stage.watch.lose(fork, Loses::CrashAfter);
        let person = stage.clone();
        tokio::spawn(async move { drop(person.lease(&fork_of("bea")).await) });
        settle().await;
        assert_eq!(
            stage.platform.room().await.unwrap().declared_bytes,
            512 << 20
        );
        let _cleo = stage.lease(&fork_of("cleo")).await.unwrap();
        assert_eq!(stage.phase(&ana).await, Ok(Phase::Asleep));
        let full = stage.lease(&fork_of("dora")).await.err();
        assert_eq!(full, Some(FleetError::Full));
        stage.assert_clean();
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
