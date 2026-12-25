//! A test world has a database beside the app, and no code of any wish runs in that one. If it doesn't start, the fleet says
//! the same as of an app that ends its machine.

use super::on_a_wish::{on_two_wishes, third};
use super::support::NOTHING;
use crate::build::NotYet;
use yours_core::ports::ledger::Ledger;
use yours_testkit::build::release;
use yours_testkit::run;

/// As a fault of the version below, it would end each wish that stands on another one. A machine of the main app alone
/// starts, so whoever looks only at that one blames the wrong side.
#[test]
fn a_database_that_never_starts_is_no_fault_of_the_version_below() {
    let setup = on_two_wishes();
    let base = run(setup.fakes.ledger.base(&release("release-1")));
    let school = base.unwrap().unwrap().school;
    setup.fakes.platform.spoil_point(&school).unwrap();
    let end = setup.start_with(third());
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    assert_eq!(setup.asked(), ["wish-check 1"]);
    assert_eq!(setup.fakes.left(), NOTHING);
}
