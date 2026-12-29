//! **A yes is for the version in the click.** The epoch names a trial, and the click names a version. If the two don't belong
//! together, somebody would be asked about one change and get another one.

use crate::stage::Stage;
use crate::town::{NICO, opened, start, steps, uses_steps, yes};
use yours_core::ids::Epoch;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, World};
use yours_sharing::joins::{LONGEST_TRIAL, Stands};
use yours_sharing::openings::Problem;
use yours_testkit::build::{person, version};
use yours_testkit::run;

/// Nico tries `plan` of pupil-2, which is not offered to them any more, for example because their role has changed since.
fn tries_plan(stage: &Stage) -> Epoch {
    let now = stage.clock.now();
    let trial = AccessChange::StartTrial {
        version: version("plan"),
        until: now.plus(LONGEST_TRIAL),
        copies: None,
    };
    let nico = person(NICO);
    let row = stage.live.change_access(&World::Live, &nico, &trial, now);
    run(row).unwrap().stored_trial().unwrap().epoch
}

/// `steps` is open to them, so every other question about it has a yes.
#[test]
fn a_yes_to_one_version_never_accepts_another() {
    let stage = opened();
    let epoch = tries_plan(&stage);
    let before = stage.access(NICO);
    assert_eq!(yes(&stage, NICO, epoch), Err(Problem::NoSuchVersion));
    assert_eq!(
        stage.access(NICO),
        before,
        "the trial goes on, and nothing else"
    );
    assert_eq!(*before.version(), AppVersion::Main);
    for id in ["steps", "plan"] {
        let joined = stage.wish(id).map(|wish| wish.joined);
        assert!(joined.is_none_or(|joined| joined.is_empty()), "{id}");
    }

    // The same click with a trial of `steps` counts.
    let stage = opened();
    let trying = start(&stage, NICO).unwrap();
    assert_eq!(trying.version, steps());
    assert_eq!(yes(&stage, NICO, trying.epoch), Ok(Stands::Joined));
    assert!(uses_steps(&stage, NICO));
}
