//! A fork without visitors sleeps, and goes away in the end.

use crate::stage::{Stage, fork, fork_of, play, runtime, settle};
use crate::watch::Loses;
use yours_core::machine::MachineState;
use yours_core::ports::guest::Method;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Machines, Phase, PlatformError};
use yours_fleet::machines::Settings;
use yours_testkit::build::epoch;
use yours_testkit::platform::{PlatformCall, PlatformFault};

#[test]
fn an_idle_fork_sleeps_wakes_and_is_removed_in_the_end() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        stage.page(&machine, Method::Post, " with a note").await;

        stage.put_idle_to_sleep().await;
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep));
        assert_eq!(stage.row(&machine).await.state, MachineState::Sleeping);
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        assert_eq!(held.machine, machine);
        let page = stage.page(&machine, Method::Get, "").await;
        assert_eq!(page, "the page of steps with a note");
        held.finish();

        stage.put_idle_to_sleep().await;
        let rest = Settings::default().costs.times(0).remove_after.as_secs();
        stage.clock.pass(rest);
        stage.fleet.tidy().await.unwrap();
        settle().await;
        assert_eq!(stage.phase(&machine).await, Err(PlatformError::Gone));
        assert_eq!(stage.row(&machine).await.state, MachineState::Gone);
        assert_eq!(stage.platform.everything(), before, "its disk and network");

        let new = stage.visit(&fork_of("ana")).await.unwrap();
        assert_ne!(new, machine);
        let page = stage.page(&new, Method::Get, "").await;
        assert_eq!(page, "the page of steps");
        stage.assert_clean();
    });
}

/// A yes gives its person a new epoch and so a new fork, and nobody ends the one of the trial. Nobody can reach that
/// one any more, so it goes like any other idle fork, however often its person uses their version.
#[test]
fn the_fork_of_a_trial_goes_although_its_person_uses_their_version() {
    play(async {
        let stage = Stage::new().await;
        let trial = stage.visit(&fork("ana", epoch(2))).await.unwrap();
        let before = stage.platform.everything().len();
        let theirs = stage.visit(&fork("ana", epoch(3))).await.unwrap();
        let times = Settings::default().costs.times(0);
        let (sleeps, goes) = (times.sleep_after, times.remove_after);
        assert_eq!((sleeps.as_secs(), goes.as_secs()), (379, 2_184));

        let mut now = 0;
        for (then, phase) in [
            (378, Ok(Phase::Running)),
            (379, Ok(Phase::Asleep)),
            (2_183, Ok(Phase::Asleep)),
            (2_184, Err(PlatformError::Gone)),
        ] {
            stage.clock.pass(then - now);
            now = then;
            let used = stage.visit(&fork("ana", epoch(3))).await.unwrap();
            stage.fleet.tidy().await.unwrap();
            settle().await;
            assert_eq!(stage.phase(&trial).await, phase, "after {then} s");
            assert_eq!(stage.phase(&used).await, Ok(Phase::Running));
            assert_eq!(used, theirs, "after {then} s");
        }
        assert_eq!(stage.platform.everything().len(), before);
        stage.assert_clean();
    });
}

/// The time counts from the end of the last answer.
#[test]
fn a_fork_is_idle_only_after_its_last_lease() {
    play(async {
        let stage = Stage::new().await;
        let (one, two) = (
            stage.lease(&fork_of("ana")).await.unwrap(),
            stage.lease(&fork_of("ana")).await.unwrap(),
        );
        let machine = one.machine.clone();
        let running = async || stage.phase(&machine).await == Ok(Phase::Running);
        let sleep_after = Settings::default().costs.times(0).sleep_after.as_secs();
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        stage.fleet.tidy().await.unwrap();
        assert!(running().await);
        one.finish();
        stage.clock.pass(sleep_after);
        stage.fleet.tidy().await.unwrap();
        assert!(running().await, "the other lease is open");
        two.finish();
        stage.clock.pass(sleep_after - 1);
        stage.fleet.tidy().await.unwrap();
        assert!(running().await, "not idle for long enough");
        stage.clock.pass(1);
        stage.fleet.tidy().await.unwrap();
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep));
        stage.assert_clean();
    });
}

/// One fork that fails does not keep the others awake for ever.
#[test]
fn a_fork_that_does_not_go_to_sleep_does_not_stop_the_others() {
    play(async {
        let stage = Stage::new().await;
        let mut machines = Vec::new();
        for name in ["ana", "bea", "cleo"] {
            machines.push(stage.visit(&fork_of(name)).await.unwrap());
        }
        let fault = PlatformFault::NotNow;
        stage.platform.faults.next(PlatformCall::Sleep, fault);
        stage
            .clock
            .pass(Settings::default().costs.times(0).sleep_after.as_secs());
        stage.fleet.tidy().await.unwrap_err();
        let mut asleep = 0;
        for machine in &machines {
            asleep += usize::from(stage.phase(machine).await == Ok(Phase::Asleep));
        }
        assert_eq!(asleep, 2);
        // The one that did not sleep still answers, and sleeps the next time.
        for name in ["ana", "bea", "cleo"] {
            stage.visit(&fork_of(name)).await.unwrap();
        }
        stage.put_idle_to_sleep().await;
        for machine in &machines {
            assert_eq!(stage.phase(machine).await, Ok(Phase::Asleep));
        }
        stage.assert_clean();
    });
}

/// Whatever the rule lets it do last: it sleeps no more often than that.
fn most_sleeps() -> u32 {
    let costs = Settings::default().costs;
    (0..)
        .find(|sleeps| !costs.is_worth_a_sleep(*sleeps))
        .unwrap()
}

/// Each sleep takes room on the disk, and removing the fork gives all of it back.
#[test]
fn a_fork_that_slept_often_is_removed_and_not_put_to_sleep_again() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        for sleeps in 1..=most_sleeps() {
            stage.put_idle_to_sleep().await;
            assert_eq!(stage.phase(&machine).await, Ok(Phase::Asleep), "{sleeps}");
            assert_eq!(stage.row(&machine).await.sleeps, sleeps);
            assert_eq!(stage.visit(&fork_of("ana")).await.unwrap(), machine);
            assert_eq!(stage.row(&machine).await.sleeps, sleeps, "waking is free");
        }
        stage.put_idle_to_sleep().await;
        assert_eq!(stage.row(&machine).await.state, MachineState::Gone);
        assert_eq!(stage.watch.count("sleep"), most_sleeps() as usize);
        assert_eq!(stage.platform.everything(), before, "its disk and network");

        // The next one begins at zero.
        let new = stage.visit(&fork_of("ana")).await.unwrap();
        assert_ne!(new, machine);
        assert_eq!(stage.row(&new).await.sleeps, 0);
        stage.assert_clean();
    });
}

/// The program ends just before virtax is asked, or just after. The new one can't know which, so the sleep has to
/// be in the ledger before.
#[test]
fn a_sleep_is_counted_before_virtax_is_asked_and_the_count_survives_a_restart() {
    let sleep = play(async {
        let other = Stage::new().await;
        other.visit(&fork_of("ana")).await.unwrap();
        let before = other.watch.calls().len();
        other.put_idle_to_sleep().await;
        let calls = other.watch.calls().split_off(before);
        calls.iter().position(|call| call.name == "sleep").unwrap()
    });
    for (how, asleep) in [(Loses::CrashBefore, false), (Loses::CrashAfter, true)] {
        let first = runtime();
        let (stage, machine) = first.block_on(async {
            let stage = Stage::new().await;
            let machine = stage.visit(&fork_of("ana")).await.unwrap();
            let sleep_after = Settings::default().costs.times(0).sleep_after;
            stage.clock.pass(sleep_after.as_secs());
            stage.watch.lose(sleep, how);
            let fleet = stage.fleet.clone();
            tokio::spawn(async move { drop(fleet.tidy().await) });
            settle().await;
            (stage, machine)
        });
        drop(first);
        let stage = stage.restart();
        runtime().block_on(async {
            assert_eq!(stage.row(&machine).await.sleeps, 1, "{how:?}");
            let phase = stage.phase(&machine).await;
            assert_eq!(phase == Ok(Phase::Asleep), asleep, "{how:?}");
            stage.visit(&fork_of("ana")).await.unwrap();
            let sleeps = stage.row(&machine).await.sleeps;
            assert_eq!(sleeps, 1, "{how:?}: it is the sleep that was counted");
            stage.put_idle_to_sleep().await;
            assert_eq!(stage.row(&machine).await.sleeps, 2, "{how:?}");
            stage.assert_clean();
        });
    }
}

/// Stopping the VM puts every machine to sleep, and the ledger hears of it only when somebody looks.
#[test]
fn a_fork_that_somebody_else_put_to_sleep_has_slept_once_more() {
    play(async {
        let stage = Stage::new().await;
        let machine = stage.visit(&fork_of("ana")).await.unwrap();
        Machines::sleep(&*stage.platform, &machine).await.unwrap();
        assert_eq!(stage.visit(&fork_of("ana")).await.unwrap(), machine);
        assert_eq!(stage.row(&machine).await.sleeps, 1, "a visitor found it");

        // And when only the regular work comes by, with a row that says nothing.
        let mut row = stage.row(&machine).await;
        row.state = MachineState::Unknown;
        stage.ledger.save_machine(&row).await.unwrap();
        Machines::sleep(&*stage.platform, &machine).await.unwrap();
        stage.fleet.tidy().await.unwrap();
        let row = stage.row(&machine).await;
        assert_eq!((row.state, row.sleeps), (MachineState::Sleeping, 2));
        stage.fleet.tidy().await.unwrap();
        assert_eq!(stage.row(&machine).await.sleeps, 2, "looking is no sleep");
        stage.assert_clean();
    });
}

/// Somebody needs its place long before its time. A sleep that isn't worth it is not worth it then either.
#[test]
fn a_fork_that_slept_often_makes_room_by_going_away() {
    play(async {
        for (sleeps, goes) in [(most_sleeps() - 1, false), (most_sleeps(), true)] {
            let stage = Stage::with_room_for(1).await;
            let machine = stage.visit(&fork_of("ana")).await.unwrap();
            let mut row = stage.row(&machine).await;
            row.sleeps = sleeps;
            stage.ledger.save_machine(&row).await.unwrap();
            stage.lease(&fork_of("bea")).await.unwrap();
            let state = match goes {
                true => MachineState::Gone,
                false => MachineState::Sleeping,
            };
            assert_eq!(stage.row(&machine).await.state, state, "{sleeps} sleeps");
            stage.assert_clean();
        }
    });
}
