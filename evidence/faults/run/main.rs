//! Planted faults and harmless changes in front of the real detectors (spec 09, issue #53). `evidence/faults/run.sh`
//! starts it. The class app, the visits, the data endpoint with its rules, the check runner, the recorder and the
//! comparison are the real ones. virtax and the database are fakes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../../../crates/updates/tests/past_us/kept.rs"]
mod kept;
#[allow(dead_code)]
#[path = "../../../crates/updates/tests/run/outside.rs"]
mod outside;
mod says;
mod stage;
#[allow(dead_code)]
#[path = "../../../apps/control/tests/release_checks/wire.rs"]
mod wire;

use serde::Deserialize;
use stage::Stage;
use std::path::PathBuf;
use yours_core::formats::check::Check;
use yours_core::formats::release::LabelRename;
use yours_core::ids::PersonId;
use yours_testkit::school::Extra;

/// One line of `plan.json`, from `versions.py`. The four apps are names in the network of containers.
#[derive(Deserialize)]
pub struct Line {
    pub id: String,
    pub wish: u8,
    /// The frozen one. `None`: the wish has none.
    pub check: Option<Check>,
    /// The labels that have a new text in release 2. Whose entries these are, `versions.py` decides.
    pub label_renames: Vec<LabelRename>,
    /// Whoever made the wish, by the rule in `versions.py`.
    pub author: PersonId,
    pub old: String,
    pub old_with_wish: String,
    pub new: String,
    pub new_with_wish: String,
    /// The same wish on the plain new release, without a fault.
    pub right: String,
    /// What the author has saved with the wish before the update.
    pub saved_before: Vec<Extra>,
    pub proof: Option<Proof>,
    /// For a difference that shows only after something was done. This version fails at something that it expects.
    pub only_the_right_one_passes: Option<Check>,
}

/// Shows that the difference is really there, whatever the detectors say. A page of the right version and one of
/// this line: only one of them has the text.
#[derive(Deserialize)]
pub struct Proof {
    #[serde(rename = "as")]
    pub person: PersonId,
    pub open: String,
    pub text: String,
    pub is_there: bool,
}

fn setting(name: &str) -> PathBuf {
    let set = std::env::var_os(name);
    set.unwrap_or_else(|| panic!("{name} is not set: start this with evidence/faults/run.sh"))
        .into()
}

/// One line of JSON for each line of the plan, as soon as it is known.
#[tokio::test]
#[ignore = "needs the versions in containers: evidence/faults/run.sh"]
async fn what_every_detector_says() {
    let plan = std::fs::read(setting("FAULTS_PLAN")).unwrap();
    let plan: Vec<Line> = serde_json::from_slice(&plan).unwrap();
    assert!(!plan.is_empty());
    let mut out = String::new();
    for line in &plan {
        let stage = Stage::new(line).await;
        stage.prove(line).await;
        let said = stage.all_detectors(line).await;
        out += &format!("{said}\n");
        std::fs::write(setting("FAULTS_SAID"), &out).unwrap();
        println!("{} done", line.id);
    }
}
