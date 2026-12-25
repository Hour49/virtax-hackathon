//! The suite that the fake passes too. What it does not prove (`NOT_PROVEN`) is in the other files.

use crate::stage::{Stage, Story};
use std::sync::Arc;
use yours_core::ports::model::ModelError;
use yours_core::ports::updates::TryOrder;
use yours_core::ports::versions::RebuildError;
use yours_testkit::build::version;
use yours_testkit::run;
use yours_testkit::suite::build_again::{self, Setup};

async fn setup() -> Setup {
    let stage = Stage::new(&Story::fits().on_a_wish());
    let (id, rebuild) = (&stage.old.id, &stage.outside.rebuild);
    let why = "Block 1 (pages/home.php): There is no such file.".to_owned();
    rebuild.answer(id, 3, Err(RebuildError::NotUsable { why }));
    // Without the old parent, try 1 asks the AI as well. `fits` does not.
    let why = "This question is refused.".to_owned();
    rebuild.answer(id, 1, Err(ModelError::Refused { why }.into()));
    let not_now = TryOrder {
        old_parent: None,
        version: version("notes-later"),
        ..stage.order(1)
    };
    Setup {
        fits: stage.order(1),
        rebuilt: stage.order(2),
        useless: stage.order(3),
        not_now,
        fleet: stage.outside.fleet.clone(),
        files: stage.outside.platform.clone(),
        again: Arc::new(stage.again),
    }
}

#[test]
fn the_real_one_passes() {
    run(build_again::run(setup));
}
