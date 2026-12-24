//! The cards of a wish on top of somebody else's. Whoever made that one can let its machine start no more, also once the
//! check of the new wish has passed (`docs/specs/04-wish-builder.md`, "When something doesn't work").

use super::code::{CODE, checked, code_says};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use crate::build::{Card, Cards, NewWish, NoCard};
use serde_json::json;
use yours_core::ports::fleet::FleetError;
use yours_core::serves::AppVersion;
use yours_testkit::build::{version, wish as version_of};
use yours_testkit::model::Recording;

/// So many runs come before the first card: two without the wish, and with it two for its own check and two for `first`.
const BEFORE: usize = 6;

/// A wish on the version `first`. The AI names three things that it decided, and the steps of each pass.
fn on_a_wish() -> Setup {
    let card = |says: &str| {
        json!({ "says": says, "scenes": [{ "as": "teacher-1", "steps": [
            { "open": "/" },
            { "expect_text": { "target": { "page": true }, "contains": "Hello" } },
        ] }] })
    };
    let cards = ["One.", "Two.", "Three."].map(card);
    let cards = json!({ "cards": cards });
    let answers = vec![
        check_says(1, CHECK),
        code_says(1, CODE),
        Recording::new("wish-cards", &cards.to_string()),
    ];
    let mut setup = Setup::new(app(), answers, honest);
    let first = "CHANGE 1\nNEW pages/first.php\nCONTENT\nfirst\nEND\nDONE";
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", first);
    setup.fakes.nothing_is_ours();
    setup
}

/// The version has passed its check by then, so this ends no wish and delays none. It only costs the cards that are left.
#[test]
fn a_parent_that_starts_no_more_costs_a_wish_only_its_cards() {
    // In the second case the world starts once more, and our own side fails in it.
    for starts_once_more in [false, true] {
        let setup = on_a_wish();
        let parent = setup.record(&version("first")).build.unwrap().clean_point;
        setup.after_run(BEFORE + 1, move |setup| {
            let machines = &setup.fakes.machines;
            if starts_once_more {
                setup.break_runs(1);
                machines.next_starts(&parent, [Ok(())]);
            }
            let why = "planned".to_owned();
            machines.next_starts(&parent, vec![Err(FleetError::CannotStart { why }); 20]);
        });
        let made = checked(setup.start_with(NewWish {
            parent: version_of("first"),
            ..wish()
        }));
        let expected = Cards {
            shown: vec![Card::new("One.").unwrap()],
            missing: vec![NoCard::NotTried(2), NoCard::NotTried(3)],
        };
        assert_eq!(made.cards, expected, "{starts_once_more}");
        assert_eq!(setup.fakes.left(), NOTHING, "{starts_once_more}");
    }
}
