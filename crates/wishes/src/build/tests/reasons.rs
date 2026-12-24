//! A first build on other wishes that ends for the owner, and the reason that is stored with it. The owner reads only the
//! reason, because the text beside it can quote somebody's code.

use super::on_a_wish::{on_two_wishes, third};
use super::runs::Setup;
use crate::build::{End, NewWish, No};
use crate::owner::ForOwner;
use crate::versions::{GONE, WRONG};
use yours_core::ports::fleet::FleetError;
use yours_testkit::build::{version, wish as version_of};

fn reason(setup: &Setup, new: NewWish) -> ForOwner {
    match setup.start_with(new) {
        Ok(End::No(No::Owner { reason, .. })) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_end_because_of_what_is_below_has_its_reason() {
    // Without its build, its check is gone as well, and a first build looks at the checks first.
    let expected = [ForOwner::EarlierCheck, ForOwner::BelowIsGone];
    for ((what, goes), expected) in GONE.into_iter().zip(expected) {
        let setup = on_two_wishes();
        setup.fakes.machines.change_version("first", goes);
        assert_eq!(reason(&setup, third()), expected, "{what}");
    }
    for (what, breaks) in WRONG {
        for id in ["first", "second"] {
            let setup = on_two_wishes();
            let machines = &setup.fakes.machines;
            machines.change_version(id, |row| breaks(row.build.as_mut().unwrap()));
            let others = reason(&setup, third());
            assert_eq!(others, ForOwner::BelowHasOtherFiles, "{what}, {id}");
        }
    }

    // No test world starts with the parent.
    let setup = on_two_wishes();
    let parent = setup.record(&version("second")).build.unwrap();
    let why = "planned".to_owned();
    let fails = vec![Err(FleetError::CannotStart { why }); 3];
    setup.fakes.machines.next_starts(&parent.clean_point, fails);
    assert_eq!(reason(&setup, third()), ForOwner::BelowDoesNotWork);

    // One too many.
    let setup = on_two_wishes();
    let mut parent = version_of("second");
    for number in 3..=32 {
        let id = format!("below-{number}");
        let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\n{id}\nEND\nDONE");
        let machines = &setup.fakes.machines;
        machines.add_version(&id, parent, "release-1", &page);
        parent = version_of(&id);
    }
    let last = NewWish { parent, ..third() };
    assert_eq!(reason(&setup, last), ForOwner::TooManyBelow);
}
