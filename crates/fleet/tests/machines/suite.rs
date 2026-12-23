//! The suite that every fleet has to pass, on the real fleet.

use crate::stage::{FRONTS, Stage, app, play};
use yours_testkit::build::file;
use yours_testkit::guest::BROKEN;
use yours_testkit::suite;

#[test]
fn the_fleet_passes_the_suite() {
    play(suite::fleet::run(async || {
        let stage = Stage::empty();
        let platform = stage.platform.clone();
        suite::fleet::Setup {
            database: stage.database().await,
            fleet: stage.fleet,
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
        }
    }));
}
