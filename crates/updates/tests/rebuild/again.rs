//! The same order a second time: after a trouble, after a crash, and after the owner's "Stop".

use crate::outside::Broken;
use crate::stage::{NOTHING, Stage, Story, same, until_it_ends};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::updates::BuildAgain;

/// The reply cache knows a question by everything that is in it. So the same one costs nothing the second
/// time, also when the first one was paid and then the clean point could not be made.
#[test]
fn the_same_order_asks_the_same_and_makes_the_same() {
    for number in 1..=3 {
        let stage = Stage::new(&Story::does_not_fit());
        let order = stage.order(number);
        let no_room = Broken {
            publish: Some(FleetError::Full),
            ..Broken::default()
        };
        stage.breaks(no_room);
        let answer = stage.tries(&order);
        assert!(answer.is_err(), "{answer:?}");

        stage.breaks(Broken::default());
        let first = stage.good(&order);
        stage.retire(&order.version);
        let stage = stage.restarts();
        let second = stage.good(&order);
        assert_eq!(same(first), same(second));
        let asked = stage.asked();
        assert_eq!(asked.len(), 3);
        assert!(asked.iter().all(|one| *one == asked[0]), "{asked:?}");
    }
}

/// The program ends before and after each call. What is left then belongs to `order.version`, so the run can
/// remove it by that name.
#[test]
fn it_can_be_cut_off_anywhere() {
    let ends = |story: &Story, number: u8| {
        let undisturbed = Stage::new(story);
        let build = same(undisturbed.good(&undisturbed.order(number)));
        for place in 1..100 {
            let stage = Stage::ending_at(story, place);
            let order = stage.order(number);
            let is_over = until_it_ends(stage.again.one_try(&order)).is_some();
            let stage = stage.restarts();
            stage.retire(&order.version);
            assert_eq!(stage.left(), NOTHING, "place {place}");
            assert_eq!(same(stage.good(&order)), build, "place {place}");
            if is_over {
                return place - 1;
            }
        }
        panic!("the try has no end");
    };
    // At least: the new parent, the two old apps or the question, and the clean point.
    assert!(ends(&Story::fits(), 1) >= 14);
    assert!(ends(&Story::does_not_fit(), 1) >= 16);
    assert!(ends(&Story::fits().on_a_wish(), 2) >= 8);
}
