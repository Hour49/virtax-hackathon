//! Ana ("pupil-1") made `steps`, kept it and uses it. Nico ("pupil-4") uses the normal app. "teacher-1" and "teacher-2"
//! own the app.

use crate::outside::Paper;
use crate::stage::{OTHER_OWNER, OWNER, Stage, click};
use std::sync::Arc;
use yours_core::access::Role;
use yours_core::ids::{Epoch, VersionId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, World};
use yours_core::sharing::{Open, OwnersNo};
use yours_sharing::joins::{LONGEST_TRIAL, Stands};
use yours_sharing::openings::{Openings, Problem, Trying};
use yours_testkit::build::{family, person, version, wish};
use yours_testkit::places::Places;
use yours_testkit::run;

pub const ANA: &str = "pupil-1";
pub const NICO: &str = "pupil-4";
pub const TEACHER: &str = "teacher-1";
pub const PARENT: &str = "parent-1";

pub fn steps() -> VersionId {
    version("steps")
}

/// A program whose calls pass these places, and in which this happens meanwhile.
pub fn program(stage: &Stage, places: &Arc<Places>, paper: &Arc<Paper>) -> Openings {
    let owners = vec![person(OWNER), person(OTHER_OWNER)];
    Openings::new(stage.for_people(places, paper), owners)
}

/// A program without trouble.
pub fn openings(stage: &Stage) -> Openings {
    program(stage, &Arc::default(), &Arc::default())
}

/// Ana has offered it, and nobody has answered.
pub fn offered() -> Stage {
    let stage = Stage::new();
    assert_eq!(run(openings(&stage).share(&person(ANA), &steps())), Ok(()));
    stage
}

/// And the owner said yes.
pub fn opened() -> Stage {
    let stage = offered();
    let yes = click(OWNER, "steps");
    assert_eq!(run(openings(&stage).open(&yes, &family("steps"))), Ok(()));
    stage
}

pub fn start(stage: &Stage, name: &str) -> Result<Trying, Problem> {
    run(openings(stage).start(&person(name), &steps()))
}

pub fn yes(stage: &Stage, name: &str, epoch: Epoch) -> Result<Stands, Problem> {
    run(openings(stage).yes(&person(name), &steps(), epoch))
}

pub fn no(stage: &Stage, name: &str, epoch: Epoch) -> Result<Stands, Problem> {
    run(openings(stage).no(&person(name), &steps(), epoch))
}

/// They tried it and keep it.
pub fn joins(stage: &Stage, name: &str) {
    let trying = start(stage, name).unwrap();
    assert_eq!(yes(stage, name, trying.epoch), Ok(Stands::Joined));
}

pub fn is_offered(stage: &Stage, name: &str) -> bool {
    let offers = run(openings(stage).offers(&person(name))).unwrap();
    assert!(offers.iter().all(|offer| offer.version == steps()));
    !offers.is_empty()
}

pub fn uses_steps(stage: &Stage, name: &str) -> bool {
    *stage.access(name).version() == wish("steps")
}

/// Past all our rules, as if one of them had been forgotten: this person has a trial of `steps`.
pub fn has_a_trial(stage: &Stage, name: &str) -> Epoch {
    let now = stage.clock.now();
    let change = AccessChange::StartTrial {
        version: steps(),
        until: now.plus(LONGEST_TRIAL),
        copies: None,
    };
    let who = person(name);
    let row = stage.live.change_access(&World::Live, &who, &change, now);
    run(row).unwrap().stored_trial().unwrap().epoch
}

pub fn gets_the_role(stage: &Stage, name: &str, role: Role) {
    let change = |school: &mut yours_testkit::school::School| {
        let mut people = school.people.iter_mut();
        people.find(|one| one.id == person(name)).unwrap().role = role;
    };
    stage.live.change_school(&World::Live, change).unwrap();
}

pub fn open_of(stage: &Stage) -> Open {
    stage.wish("steps").unwrap().open.unwrap()
}

/// Somebody else's click, straight into the ledger, whatever is there.
pub fn is_taken_back(stage: &Stage) {
    let was = open_of(stage);
    let now = Open {
        taken_back: Some(OwnersNo {
            by: person(OTHER_OWNER),
            at: stage.clock.now(),
        }),
        ..was.clone()
    };
    let steps = family("steps");
    let changed = stage.ledger.change_open(&steps, Some(&was), &now);
    run(changed).unwrap();
}

/// Back on the normal app, as with the button "Use this".
pub fn goes_home(stage: &Stage, name: &str) {
    stage.uses(name, "main");
    assert_eq!(*stage.access(name).version(), AppVersion::Main);
}
