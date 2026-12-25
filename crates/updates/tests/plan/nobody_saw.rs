//! Every test has passed, and nobody has seen all of the wish with live data (spec 05). The owner reads that, and there is
//! no "no" to it.

use crate::stage::{Row, Stage, V, new, owner};
use yours_core::version::{NotSeen, Part, Verdict, VersionResult};
use yours_updates::plan::{Doubt, Refused, doubt};

const ONE: [Row<'_>; 1] = [("steps", "main", &["ana"])];

/// The comparison says it with its verdict, as the run does.
fn nobody_saw(comparison: Verdict) -> Stage {
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    stage.all_pass_but("steps", Some(Part::Comparison));
    let not_seen = NotSeen {
        check_step: Some("journey check, step 2, on /assignments".to_owned()),
        ..NotSeen::default()
    };
    let build = new("steps", 1);
    stage.of("steps", V::NotSeen { build, not_seen });
    stage.finds("steps", Part::Comparison, comparison);
    stage
}

fn its_doubt(stage: &Stage) -> Option<Doubt> {
    doubt(stage.record.versions.values().next().unwrap())
}

#[test]
fn there_is_no_no_to_what_the_owner_only_reads() {
    let mut stage = nobody_saw(Verdict::Passed);
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
    assert_eq!(its_doubt(&stage), Some(Doubt::NobodySaw));
    let no = owner(&new("steps", 1), false);
    stage.refuses_of("steps", no.clone(), &Refused::NotAsked);
    stage.owner_says("steps", true);
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
    stage.refuses_of("steps", no, &Refused::NotAsked);
}

/// A page looks different too, so it is a question like every other one.
#[test]
fn a_real_question_about_the_same_build_has_a_no() {
    let mut stage = nobody_saw(Verdict::LooksDifferent);
    assert_eq!(its_doubt(&stage), Some(Doubt::Page));
    stage.owner_says("steps", false);
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
}
