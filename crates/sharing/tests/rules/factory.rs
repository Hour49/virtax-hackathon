//! Into the factory and out of it.

use crate::stage::{ALL_STATES, all_passed, build_of, hash, wish_of};
use yours_core::sharing::{FactoryPart, Outcome};
use yours_core::version::{Sharing, VersionRecord};
use yours_sharing::factory::{NotNow, enter, leave};

fn in_factory() -> VersionRecord {
    VersionRecord {
        sharing: Sharing::InFactory,
        ..wish_of("steps", "ana")
    }
}

#[test]
fn every_way_into_the_factory() {
    for state in ALL_STATES {
        let expected = match state {
            Sharing::Candidate | Sharing::FactoryFailed | Sharing::OwnerRefused => {
                Ok(Sharing::InFactory)
            }
            Sharing::Private | Sharing::InFactory | Sharing::WaitingForOwner | Sharing::Shared => {
                Err(NotNow::WrongState(state))
            }
        };
        assert_eq!(enter(state), expected, "{state:?}");
    }
}

/// Each part on its own keeps the version from the owner: when it fails, when it is unsure, and when it did
/// not run.
#[test]
fn the_owner_is_asked_only_if_every_part_passed() {
    let row = in_factory();
    let passed = all_passed(build_of(&row));
    assert_eq!(leave(&row, &passed), Ok(Sharing::WaitingForOwner));
    for part in FactoryPart::ALL {
        for outcome in [Some(Outcome::Failed), Some(Outcome::Unsure), None] {
            let mut report = passed.clone();
            report.found.remove(&part);
            report.found.extend(outcome.map(|outcome| (part, outcome)));
            let failed = Ok(Sharing::FactoryFailed);
            assert_eq!(leave(&row, &report), failed, "{part:?}: {outcome:?}");
        }
    }
}

#[test]
fn a_report_counts_for_its_own_build_and_only_in_the_factory() {
    let other = all_passed(hash("steps, built again"));
    assert_eq!(leave(&in_factory(), &other), Err(NotNow::OtherBuild));
    let mut no_build = in_factory();
    let passed = all_passed(build_of(&no_build));
    no_build.build = None;
    assert_eq!(leave(&no_build, &passed), Err(NotNow::OtherBuild));
    for state in ALL_STATES {
        let row = VersionRecord {
            sharing: state,
            ..in_factory()
        };
        let expected = if state == Sharing::InFactory {
            Ok(Sharing::WaitingForOwner)
        } else {
            Err(NotNow::WrongState(state))
        };
        assert_eq!(leave(&row, &passed), expected, "{state:?}");
    }
}
