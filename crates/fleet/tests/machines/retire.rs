//! Retiring waits for the answers that are still on their way, but not for ever.

use crate::orders::actors::actor;
use crate::orders::in_every_order;
use crate::stage::{Stage, fork, fork_of, play, settle, shared};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::machine::MachineState;
use yours_core::ports::fleet::{Fleet, FleetError, Retire};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Phase, PlatformError};
use yours_core::version::{Sharing, VersionRecord};
use yours_fleet::machines::Settings;
use yours_testkit::build::{epoch, person, version};

fn machines_only() -> Retire {
    Retire::Machines(version("steps"))
}

#[test]
fn a_machine_is_removed_when_its_last_lease_is_back() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        let (one, two) = (
            stage.lease(&shared()).await.unwrap(),
            stage.lease(&shared()).await.unwrap(),
        );
        let machine = one.machine.clone();
        let person = stage.clone();
        let retires = tokio::spawn(async move { person.fleet.retire(&machines_only()).await });
        let second = Duration::from_secs(1);
        for held in [one, two] {
            tokio::time::sleep(second).await;
            assert_eq!(stage.phase(&machine).await, Ok(Phase::Running));
            // It still answers, so the data service must not refuse it yet.
            assert_eq!(stage.row(&machine).await.state, MachineState::Running);
            assert!(!retires.is_finished());
            held.finish();
        }
        tokio::time::sleep(second).await;
        assert!(retires.is_finished(), "it does not wait for the time limit");
        retires.await.unwrap().unwrap();
        assert_eq!(stage.row(&machine).await.state, MachineState::Gone);
        assert_eq!(stage.platform.everything(), before, "its disk and network");
        stage.assert_clean();
    });
}

#[test]
fn a_lease_that_never_comes_back_does_not_stop_it_for_ever() {
    play(async {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        let held = stage.lease(&shared()).await.unwrap();
        let machine = held.machine.clone();
        let person = stage.clone();
        let retires = tokio::spawn(async move { person.fleet.retire(&machines_only()).await });
        let limit = Settings::default().lease_limit;
        tokio::time::sleep(limit - Duration::from_secs(1)).await;
        assert_eq!(stage.phase(&machine).await, Ok(Phase::Running));
        stage.watch.lease_limit_is_over();
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(retires.is_finished());
        retires.await.unwrap().unwrap();
        assert_eq!(stage.phase(&machine).await, Err(PlatformError::Gone));
        assert_eq!(stage.platform.everything(), before);
        // The lease comes back after all, and that changes nothing for the next machine.
        let new = stage.lease(&shared()).await.unwrap();
        assert_ne!(new.machine, machine);
        held.finish();
        stage
            .clock
            .pass(Settings::default().costs.times(0).remove_after.as_secs());
        stage.fleet.tidy().await.unwrap();
        assert_eq!(stage.phase(&new.machine).await, Ok(Phase::Running));
        stage.assert_clean();
    });
}

/// Two people are still waiting for a page of theirs from before a switch. The whole of it comes, and they
/// don't wait for each other. The fork of now goes on answering.
#[test]
fn an_old_fork_goes_when_its_last_page_is_done() {
    play(async {
        let stage = Stage::new().await;
        let (ana, ben) = (
            stage.lease(&fork_of("ana")).await.unwrap(),
            stage.lease(&fork_of("ben")).await.unwrap(),
        );
        let now = stage.visit(&fork("ana", epoch(3))).await.unwrap();
        let old = [ana.machine.clone(), ben.machine.clone()];
        let update = stage.clone();
        let retires = tokio::spawn(async move {
            let now = ["ana", "ben"].map(|name| (person(name), epoch(3)));
            update.fleet.retire(&Retire::OldForks(now.into())).await
        });
        for held in [ben, ana] {
            settle().await;
            for machine in &old {
                assert_eq!(stage.row(machine).await.state, MachineState::Running);
            }
            assert!(!retires.is_finished());
            assert_eq!(stage.visit(&fork("ana", epoch(3))).await, Ok(now.clone()));
            held.finish();
        }
        retires.await.unwrap().unwrap();
        for machine in &old {
            assert_eq!(stage.phase(machine).await, Err(PlatformError::Gone));
        }
        assert_eq!(stage.phase(&now).await, Ok(Phase::Running));
        stage.assert_clean();
    });
}

/// Otherwise a page that is opened again and again would keep an old version alive.
#[test]
fn a_machine_that_is_being_retired_gets_no_new_visitors() {
    play(async {
        let stage = Stage::new().await;
        let held = stage.lease(&shared()).await.unwrap();
        let old = held.machine.clone();
        let person = stage.clone();
        let retires = tokio::spawn(async move { person.fleet.retire(&machines_only()).await });
        settle().await;
        let person = stage.clone();
        let visit = tokio::spawn(async move { person.visit(&shared()).await });
        settle().await;
        held.finish();
        retires.await.unwrap().unwrap();
        // It may have waited, or got a new one next to the old one.
        assert_ne!(visit.await.unwrap().unwrap(), old);
        stage.assert_clean();
    });
}

#[test]
fn retiring_a_version_and_its_visitors_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let held = stage.lease(&fork_of("ana")).await.unwrap();
        let old = held.machine.clone();
        let other = stage.clone();
        let retire = actor("retiring", async move {
            let what = Retire::Version(version("steps"));
            other.fleet.retire(&what).await.unwrap();
        });
        let end = actor("the end of the lease", async move { held.finish() });
        let (other, got) = (stage.clone(), Arc::new(Mutex::new(None)));
        let result = got.clone();
        let request = actor("a request", async move {
            let lease = other.lease(&fork_of("ana")).await;
            other
                .watch
                .turn("the request has its answer".to_owned())
                .await;
            *result.lock().unwrap() = Some(lease.as_ref().err().cloned());
            if let Ok(held) = lease {
                held.finish();
            }
        });
        order.play(&stage, vec![retire, end, request]).await;
        let got = got.lock().unwrap().clone();
        let fits = matches!(got, Some(None | Some(FleetError::NotBuilt)));
        assert!(fits, "{got:?}");
        assert_eq!(stage.phase(&old).await, Err(PlatformError::Gone));
        assert_eq!(stage.rows().await, []);
        let left = stage.platform.everything().len();
        assert_eq!(left, 2, "the points of the main app and its school");
        let late = stage.lease(&fork_of("ana")).await;
        assert_eq!(late.err(), Some(FleetError::NotBuilt));
    });
}

/// The retirement takes the build out of the row. Somebody else changes something else in it, twice, also
/// between the look at the row and the new one.
#[test]
fn a_retirement_loses_no_change_of_the_row() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let other = stage.clone();
        let retire = actor("retiring", async move {
            let what = Retire::Version(version("steps"));
            other.fleet.retire(&what).await.unwrap();
        });
        let other = stage.clone();
        let change = actor("somebody else", async move {
            let changes: [fn(&mut VersionRecord); 2] = [
                |row| row.sharing = Sharing::OwnerRefused,
                |row| row.cannot_start = true,
            ];
            for change in changes {
                other.watch.turn("a change".to_owned()).await;
                let ledger = &other.ledger;
                let row = ledger.version(&version("steps")).await;
                let mut row = row.unwrap().unwrap();
                change(&mut row);
                ledger.save_version(&row).await.unwrap();
            }
        });
        order.play(&stage, vec![retire, change]).await;
        let row = stage.ledger.version(&version("steps")).await;
        let row = row.unwrap().unwrap();
        assert_eq!(
            (row.sharing, row.cannot_start),
            (Sharing::OwnerRefused, true)
        );
        assert_eq!(row.build, None);
    });
}

/// Going to sleep and retiring want the same machine.
#[test]
fn retiring_and_the_regular_work_in_every_order() {
    in_every_order(async |order| {
        let stage = Stage::new().await;
        let before = stage.platform.everything();
        stage.visit(&fork_of("ana")).await.unwrap();
        stage
            .clock
            .pass(Settings::default().costs.times(0).sleep_after.as_secs());
        let (one, two) = (stage.clone(), stage.clone());
        let retire = actor("retiring", async move {
            one.fleet.retire(&machines_only()).await.unwrap();
        });
        let tidy = actor("the regular work", async move {
            two.fleet.tidy().await.unwrap();
        });
        order.play(&stage, vec![tidy, retire]).await;
        assert_eq!(stage.platform.everything(), before);
        assert_eq!(stage.rows().await, []);
    });
}
