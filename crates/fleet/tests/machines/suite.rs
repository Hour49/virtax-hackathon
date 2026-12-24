//! The suite that every fleet has to pass, on the real fleet.

use crate::stage::{FRONTS, Stage, app, play, settle};
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::Answer;
use yours_core::formats::release::AppSource;
use yours_core::ids::{PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::serves::{Serves, World};
use yours_fleet::machines::MachineFleet;
use yours_testkit::build::file;
use yours_testkit::guest::{BROKEN, computes, waits};
use yours_testkit::suite;
use yours_testkit::suite::fleet::Place;

#[test]
fn the_fleet_passes_the_suite() {
    play(suite::fleet::run(async || {
        let stage = Stage::empty();
        let database = stage.database().await;
        let newest = Arc::new(Newest(Mutex::new(stage.clone())));
        let [school, crash, publish] = [newest.clone(), newest.clone(), newest.clone()];
        let [platform, all] = [stage.platform.clone(), stage.platform.clone()];
        suite::fleet::Setup {
            database,
            fleet: newest,
            dialer: stage.platform.clone(),
            workspace: stage.platform,
            ledger: stage.ledger,
            break_machine: Box::new(move |machine| {
                let broken = platform.break_machine(machine);
                Box::pin(async { broken })
            }),
            app: app("a"),
            next_app: app("b"),
            fronts: FRONTS.map(str::to_owned),
            file: file("pages/new.php", "").path,
            address: "/new".to_owned(),
            broken: BROKEN.to_owned(),
            computes,
            waits,
            make_school: Box::new(move |_| {
                let stage = school.stage();
                Box::pin(async move { Ok(stage.new_school().await) })
            }),
            crash_in_copy: Box::new(move |copy| {
                let crash = crash.clone();
                Box::pin(async move { crash.crash_in_copy(copy).await })
            }),
            crash_in_publish: Box::new(move |new, place| {
                let publish = publish.clone();
                Box::pin(async move { publish.crash_in_publish(new, place).await })
            }),
            everything: Box::new(move || {
                let everything = all.everything();
                Box::pin(async { Ok(everything) })
            }),
        }
    }));
}

/// The fleet since the last restart. The one before stands still for ever, as after a crash.
struct Newest(Mutex<Stage>);

impl Newest {
    fn stage(&self) -> Stage {
        let stage = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        stage.clone()
    }

    fn fleet(&self) -> Arc<MachineFleet> {
        self.stage().fleet
    }

    /// It ends when the first machine runs, and nothing of the second one is there.
    async fn crash_in_copy(&self, copy: &WorldCopy) -> Result<(), FleetError> {
        let stage = self.stage();
        stage.watch.hold(true);
        let (fleet, copy) = (stage.fleet.clone(), copy.clone());
        let copies = tokio::spawn(async move { fleet.copy_world(&copy).await });
        let mut disks = 0;
        loop {
            settle().await;
            let waiting = stage.watch.waiting();
            disks += usize::from(waiting[0] == "copy a disk");
            if disks == 2 {
                break;
            }
            stage.watch.let_go(0);
        }
        copies.abort();
        self.restart();
        Ok(())
    }

    async fn crash_in_publish(&self, new: &NewBuild, place: Place) -> Result<(), FleetError> {
        let stage = self.stage();
        stage.watch.hold(place == Place::Middle);
        let (fleet, new) = (stage.fleet.clone(), new.clone());
        let publishes = tokio::spawn(async move { fleet.publish(&new).await });
        match place {
            Place::Middle => loop {
                settle().await;
                if stage.watch.waiting()[0] == "the answer of fork" {
                    break;
                }
                stage.watch.let_go(0);
            },
            // Whoever would have saved it is gone.
            Place::Answer => drop(publishes.await),
        }
        self.restart();
        Ok(())
    }

    fn restart(&self) {
        let next = self.stage().restart();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = next;
    }
}

impl Fleet for Newest {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        Box::pin(async move { self.fleet().build_base(release, app, school).await })
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(async move { self.fleet().workspace(from).await })
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(async move { self.fleet().publish(build).await })
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        Box::pin(async move { self.fleet().lease(world, serves).await })
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        Box::pin(async move { self.fleet().copy_world(copy).await })
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        Box::pin(async move { self.fleet().free_room().await })
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(async move { self.fleet().retire(what).await })
    }
}
