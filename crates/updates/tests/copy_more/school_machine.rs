//! The real `SchoolMaker` on the fake platform.

use crate::outside::{Going, Seam};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, ReleaseId};
use yours_core::operation::StepError;
use yours_core::ports::platform::{Machines, Networks, Phase, Tag, Which};
use yours_testkit::build::{operation, release};
use yours_testkit::fleet::SIZE;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::places::Places;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::copy::{SchoolFiller, SchoolMachine, SchoolMaker, SchoolParts};

/// What was filled, for which release, and what the machine was doing then.
pub struct Filler {
    platform: Arc<FakePlatform>,
    places: Arc<Places>,
    filled: Mutex<Vec<(MachineId, ReleaseId)>>,
    fails: bool,
}

impl Filler {
    pub fn new(platform: &Arc<FakePlatform>, places: &Arc<Places>, fails: bool) -> Self {
        Self {
            platform: platform.clone(),
            places: places.clone(),
            filled: Mutex::default(),
            fails,
        }
    }
}

impl SchoolFiller for Filler {
    fn fill<'a>(
        &'a self,
        machine: &'a MachineId,
        release: &'a ReleaseId,
    ) -> Answer<'a, (), StepError> {
        Box::pin(self.places.around("fill", async {
            assert_eq!(self.platform.phase(machine).await, Ok(Phase::Running));
            if self.fails {
                let why = "the database does not answer".to_owned();
                return Err(StepError::Failed { why });
            }
            let mut filled = self.filled.lock().unwrap();
            filled.push((machine.clone(), release.clone()));
            Ok(())
        }))
    }
}

struct Stage {
    platform: Arc<FakePlatform>,
    places: Arc<Places>,
    filler: Arc<Filler>,
    schools: SchoolMachine,
    /// Something else that is there.
    before: Vec<String>,
}

fn tag(step: usize) -> Tag {
    let operation = operation("school-1");
    Tag { operation, step }
}

fn stage(places: Places, fails: bool) -> Stage {
    let platform = Arc::new(FakePlatform::default());
    let image = ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap();
    platform.add_image(&image, Arc::new(PlainApp), Inside::default());
    // The same operation, but another step.
    let other = tag(2);
    let network = run(Networks::create(&*platform, &other)).unwrap();
    run(Machines::create(&*platform, &image, SIZE, &network, &other)).unwrap();
    let places = Arc::new(places);
    let seam = Arc::new(Seam {
        inner: platform.clone(),
        places: places.clone(),
    });
    let filler = Arc::new(Filler::new(&platform, &places, fails));
    let schools = SchoolMachine::new(SchoolParts {
        machines: seam.clone(),
        networks: seam.clone(),
        disks: seam,
        filler: filler.clone(),
        image,
        size: SIZE,
    });
    let before = platform.everything();
    Stage {
        platform,
        places,
        filler,
        schools,
        before,
    }
}

impl Stage {
    fn has_nothing_new(&self) {
        assert_eq!(self.platform.everything(), self.before);
    }
}

#[test]
fn a_school_is_a_machine_of_its_own_that_was_filled_once() {
    let stage = stage(Places::default(), false);
    let second = release("release-2");
    let machine = run(stage.schools.make(&second, &tag(1))).unwrap();
    let filled = stage.filler.filled.lock().unwrap().clone();
    assert_eq!(filled, [(machine.clone(), second)]);
    let its = run(Machines::list(&*stage.platform, &Which::MadeBy(tag(1))));
    let its: Vec<_> = its.unwrap().into_iter().map(|seen| seen.id).collect();
    assert_eq!(its, [machine]);
    // A machine, its disk and its network.
    assert_eq!(stage.platform.everything().len(), stage.before.len() + 3);
    for _ in 0..2 {
        run(stage.schools.remove(&tag(1))).unwrap();
        stage.has_nothing_new();
    }
}

/// A point of an empty database would look like a school.
#[test]
fn a_database_that_was_not_filled_is_an_error() {
    let stage = stage(Places::default(), true);
    let made = run(stage.schools.make(&release("release-2"), &tag(1)));
    assert!(matches!(made, Err(StepError::Failed { .. })), "{made:?}");
    run(stage.schools.remove(&tag(1))).unwrap();
    stage.has_nothing_new();
}

#[test]
fn a_half_made_one_goes_too() {
    let second = release("release-2");
    for place in 1.. {
        let stage = stage(Places::ending_at(place), false);
        drop(Going::new(stage.schools.make(&second, &tag(1))).go_on());
        if stage.places.passed() < place {
            break;
        }
        // The next program.
        let platform = stage.platform.clone();
        let places = Arc::new(Places::default());
        let seam = Arc::new(Seam {
            inner: platform,
            places,
        });
        let next = SchoolMachine::new(SchoolParts {
            machines: seam.clone(),
            networks: seam.clone(),
            disks: seam,
            filler: stage.filler.clone(),
            image: ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap(),
            size: SIZE,
        });
        run(next.remove(&tag(1))).unwrap();
        stage.has_nothing_new();
    }
    for call in [
        PlatformCall::CreateNetwork,
        PlatformCall::CreateMachine,
        PlatformCall::Arrived,
    ] {
        for fault in [PlatformFault::NotNow, PlatformFault::LostButDone] {
            let stage = stage(Places::default(), false);
            stage.platform.faults.next(call, fault);
            assert!(run(stage.schools.make(&second, &tag(1))).is_err());
            run(stage.schools.remove(&tag(1))).unwrap();
            stage.has_nothing_new();
        }
    }
}
