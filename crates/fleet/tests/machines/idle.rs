//! A fork without visitors sleeps, and goes away in the end.

use crate::stage::{Stage, fork, fork_of, play, settle};
use yours_core::machine::MachineState;
use yours_core::ports::guest::Method;
use yours_core::ports::platform::{Phase, PlatformError};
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
        let rest = Settings::default().remove_after.as_secs();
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
        let settings = Settings::default();
        let (sleeps, goes) = (settings.sleep_after, settings.remove_after);
        assert_eq!((sleeps.as_secs(), goes.as_secs()), (408, 2_184));

        let mut now = 0;
        for (then, phase) in [
            (407, Ok(Phase::Running)),
            (408, Ok(Phase::Asleep)),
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
        let sleep_after = Settings::default().sleep_after.as_secs();
        stage.clock.pass(Settings::default().remove_after.as_secs());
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
        stage.clock.pass(Settings::default().sleep_after.as_secs());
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
