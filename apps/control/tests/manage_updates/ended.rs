//! The wishes that ended because the owner has to look at them, on the page about updates. The rows are written by hand,
//! as the ledger has them.

use crate::office::Office;
use crate::stage::play;
use serde_json::{Value, json};
use yours_core::ids::OperationId;
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::version::{UpdateState, VersionRecord, WishState};
use yours_testkit::build::built;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const HEADING: &str = "Wishes that we couldn't finish";
const SECRET: &str = "the line that the AI wrote";

/// A wish that came to nothing in its first step.
async fn ends(office: &Office, wish: &str, no: Value) {
    let row = VersionRecord {
        state: WishState::NotBuilt,
        build: None,
        ..built(wish)
    };
    let step = PlannedStep {
        name: "app".to_owned(),
        state: StepState::Done(json!({ "no": no })),
    };
    let operation = Operation {
        id: OperationId::new(wish).unwrap(),
        kind: "build-wish".to_owned(),
        input: Value::Null,
        steps: vec![step],
        state: OperationState::Done,
    };
    let ledger = &office.ours.stage.ledger;
    ledger.save_version(&row).await.unwrap();
    ledger.add_operation(&operation).await.unwrap();
}

fn for_the_owner(reason: &str) -> Value {
    json!({ "owner": { "reason": reason, "why": SECRET } })
}

/// The form of a row before there were reasons.
#[test]
fn an_older_row_can_still_be_read() {
    play(async {
        let office = Office::new().await;
        ends(&office, "old-one", json!({ "owner": { "why": SECRET } })).await;
        let text = office.page().await.text();
        assert!(text.contains(HEADING) && text.contains("old-one"), "{text}");
        assert!(
            text.contains("No reason was stored for this wish."),
            "{text}"
        );
        assert!(!text.contains(SECRET), "{text}");
    });
}

/// Each name is one that the ledger keeps, so it can't get another one.
#[test]
fn every_reason_has_its_own_sentence() {
    play(async {
        let mut sentences = std::collections::BTreeSet::new();
        for reason in [
            "not_stored",
            "app_files",
            "app_not_read",
            "earlier_check",
            "below_is_gone",
            "below_has_other_files",
            "too_many_below",
            "below_does_not_work",
            "check_not_usable",
            "no_text_field",
            "more_than_one_fits",
            "refused",
            "does_not_start",
            "other_files",
        ] {
            let office = Office::new().await;
            ends(&office, "one", for_the_owner(reason)).await;
            let text = office.page().await.text();
            assert!(text.contains(HEADING), "{reason}: {text}");
            assert!(!text.contains("We can't read"), "{reason}: {text}");
            assert!(!text.contains(SECRET), "{reason}: {text}");
            assert!(
                sentences.insert(text),
                "{reason} says the same as another one"
            );
        }
    });
}

/// The other ends are about the words of the person, and they have read why.
#[test]
fn only_what_the_owner_has_to_look_at_is_there() {
    play(async {
        let office = Office::new().await;
        assert!(!office.page().await.text().contains(HEADING));
        ends(&office, "scripts", json!("scripts")).await;
        // An update made this one, so it has no operation.
        let rebuilt = VersionRecord {
            state: WishState::NotBuilt,
            ..built("rebuilt")
        };
        let ledger = &office.ours.stage.ledger;
        ledger.save_version(&rebuilt).await.unwrap();
        let text = office.page().await.text();
        assert!(!text.contains(HEADING), "{text}");
    });
}

#[test]
fn the_newest_five_are_there() {
    play(async {
        let office = Office::new().await;
        for number in 1..=6 {
            ends(&office, &format!("wish-{number}"), for_the_owner("refused")).await;
            ends(&office, &format!("other-{number}"), json!("no_change")).await;
        }
        let text = office.page().await.text();
        let places: Vec<_> = (1..=6).map(|n| text.find(&format!("wish-{n}"))).collect();
        assert_eq!(places[0], None, "{text}");
        assert!(places[1..].iter().all(Option::is_some), "{text}");
        assert!(
            places[1..].is_sorted_by(|older, newer| older > newer),
            "{text}"
        );
        assert!(!text.contains("other-"), "{text}");
    });
}

/// Each one costs a look into the ledger, and the page must not get slower with every wish.
#[test]
fn it_looks_only_at_the_newest_fifty() {
    play(async {
        let office = Office::new().await;
        ends(&office, "wish-old", for_the_owner("refused")).await;
        ends(&office, "wish-new", for_the_owner("refused")).await;
        for number in 1..50 {
            ends(&office, &format!("other-{number}"), json!("no_change")).await;
        }
        let text = office.page().await.text();
        assert!(text.contains("wish-new"), "{text}");
        assert!(!text.contains("wish-old"), "{text}");
    });
}

/// "None" and "we don't know" are two answers.
#[test]
fn what_cannot_be_read_is_never_left_out() {
    play(async {
        let office = Office::new().await;
        ends(&office, "good", for_the_owner("refused")).await;
        ends(&office, "strange", json!({ "owner": "in another form" })).await;
        let text = office.page().await.text();
        assert!(
            text.contains("We can't read now why this wish has ended."),
            "{text}"
        );
        assert!(text.contains("strange") && text.contains("good"), "{text}");
    });
    play(async {
        let office = Office::new().await;
        ends(&office, "good", for_the_owner("refused")).await;
        let faults = &office.ours.stage.ledger.faults;
        faults.next(LedgerCall::ReadOperation, LedgerFault::Fails);
        let text = office.page().await.text();
        assert!(
            text.contains("We can't read now why this wish has ended."),
            "{text}"
        );
        assert_eq!(faults.left(), 0);
    });
}

/// Then the page is about the update, and it loads itself again every few seconds.
#[test]
fn during_an_update_they_are_not_there() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        ends(&office, "one", for_the_owner("refused")).await;
        assert!(!office.page().await.text().contains(HEADING));
    });
}
