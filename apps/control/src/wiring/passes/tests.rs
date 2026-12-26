//! What the router hears from the real access check when a page is over.

use super::*;
use serde_json::json;
use std::sync::Arc;
use yours_access::Operation;
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::FormId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::text::Text;
use yours_testkit::build::{Visitor, built, epoch, machine, person, put, release, step, version};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

/// What becomes of one save of a page.
#[derive(Clone, Copy, PartialEq)]
enum Save {
    /// A small record of the wish itself. The trial keeps it.
    Own,
    /// The same, and the database gives no answer.
    Lost,
    /// A message. No trial sends one.
    Message,
}

/// `pupil-1` tries `steps` and sends one form. Its page saves these things, and may save `most` in a day.
fn hears(saves: &[Save], most: usize) -> Saves {
    let visitor = Visitor::new("pupil-1").on("steps", "steps", epoch(2));
    let clock = Arc::new(FakeClock::new(visitor.now));
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let ledger = Arc::new(FakeLedger::default());
    run(ledger.save_machine(&visitor.machine())).unwrap();
    run(ledger.save_version(&built("steps"))).unwrap();
    let trial = AccessChange::StartTrial {
        version: version("steps"),
        until: visitor.now.plus(3600),
        copies: None,
    };
    let (world, who) = (World::Live, &visitor.person);
    run(live.change_access(&world, who, &trial, visitor.now)).unwrap();
    let access = Access::new(Secret::new([5; 32]), clock, ledger, live.clone(), vec![]);
    let access = access.with_most_saves(most);

    let form = FormId::new("b".repeat(32)).unwrap();
    let page = OpenPage {
        pass: visitor.pass(),
        form: Some(form.clone()),
        may_write: true,
    };
    let pass = Passes::open(&access, &page).unwrap();
    for (number, save) in (1..).zip(saves) {
        if *save == Save::Lost {
            live.faults.next(LiveCall::Save, LiveFault::Lost);
        }
        let write = match save {
            Save::Own | Save::Lost => put("steps", "tick", json!(true)),
            Save::Message => Write::CreateMessage(NewMessage {
                to: person("teacher-1"),
                about_pupil: person("pupil-1"),
                text: Text::new("hello").unwrap(),
            }),
        };
        let operation = Operation::Save {
            step: step(number),
            form: form.clone(),
            write,
        };
        let answer = run(access.execute(&machine("machine-1"), Some(&pass), &operation));
        assert_eq!(
            answer.is_ok(),
            *save == Save::Own && usize::from(number) <= most
        );
    }
    access.close(&page.pass.request).saves
}

/// One page can have several of them. What nobody knows comes first. A version that saved too much today would still
/// not save after a yes, so that comes before the trial.
#[test]
fn the_reason_that_matters_most_is_the_one_that_counts() {
    use Save::{Lost, Message, Own};
    for (saves, most, expected) in [
        (vec![Own], 9, Saves::Known),
        (vec![Own, Message], 9, Saves::NotInATrial),
        (vec![Message, Own], 9, Saves::NotInATrial),
        (vec![Message, Own], 1, Saves::TooMany),
        (vec![Message, Lost], 9, Saves::Uncertain),
        (vec![Lost, Message], 9, Saves::Uncertain),
    ] {
        assert_eq!(hears(&saves, most), expected);
    }
}
