//! The program ends at any moment and starts again. Then there is one wish with one trial, and nothing was paid
//! twice.

use crate::browser::Shown;
use crate::outside::Trouble;
use crate::porter::Bad;
use crate::stage::{BEN, play, settle};
use crate::town::{Person, STEPS, Town, fields, is};
use crate::work::pass;
use control::manage::wishes::work::Settling;
use std::collections::BTreeMap;
use yours_core::ids::{Epoch, PersonId, VersionId};
use yours_core::operation::Operation;
use yours_core::ports::model::ModelError;
use yours_core::serves::AppVersion;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::point;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_wishes::build::End;

/// All that is left in the end: the rows, whatever is on the platform, and the bill.
#[derive(Debug, PartialEq)]
pub struct Books {
    /// Which app each person uses, and which one they try.
    people: Vec<(PersonId, AppVersion, Option<VersionId>)>,
    /// They count the moves and the trials of each person.
    pub epochs: Vec<Epoch>,
    versions: Vec<VersionRecord>,
    open: Vec<Operation>,
    things: BTreeMap<String, usize>,
    paid: u64,
}

impl Books {
    pub async fn of(town: &Town) -> Self {
        let mut rows = town.rows().await;
        // After a crash, the same clean point can be made once more, and then it has another name.
        for version in &mut rows.versions {
            if let Some(build) = &mut version.build {
                build.clean_point = point("any");
            }
        }
        let epochs = rows.people.iter().map(|(_, row)| row.last_epoch());
        let epochs = epochs.collect();
        let people = rows.people.into_iter().map(|(person, row)| {
            let tries = row.stored_trial().map(|trial| trial.version.clone());
            (person, row.version().clone(), tries)
        });
        Self {
            people: people.collect(),
            epochs,
            versions: rows.versions,
            open: rows.open,
            things: town.things(),
            paid: town.model.spent_micro_dollars(),
        }
    }
}

/// Ben has the form open. Calls are counted from here.
pub async fn at_the_form() -> (Town, Person, Shown) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let form = ben.opens("/").await;
    town.outside.forget();
    (town, ben, form)
}

/// Ben has sent `STEPS`, and nobody has begun with it.
pub async fn sent() -> (Town, Person) {
    let (town, mut ben, form) = at_the_form().await;
    is(&ben.sends(&form, STEPS).await, "in line, it is next");
    town.outside.forget();
    (town, ben)
}

/// Undisturbed: all calls that the program makes for this wish, and what is left then.
pub fn undisturbed() -> (Vec<&'static str>, Books) {
    play(async {
        let (town, mut ben) = sent().await;
        let _works = town.works();
        settle().await;
        let calls = town.outside.calls();
        is(&ben.opens("/").await, "ready");
        (calls, Books::of(&town).await)
    })
}

/// Before each call to the stores and the fleet, so also before and after each step.
#[test]
fn a_wish_survives_every_stop() {
    let (calls, books) = undisturbed();
    for (number, name) in calls.iter().enumerate() {
        play(async {
            let when = format!("the program ended before call {number}, {name}");
            let (town, mut ben) = sent().await;
            town.outside.trouble(number, Trouble::CrashBefore);
            let works = town.works();
            settle().await;
            assert!(town.outside.calls().len() > number, "not true: {when}");
            drop(works);
            town.starts_with(|_| {}).await;
            let _works = town.works();
            settle().await;
            assert_eq!(Books::of(&town).await, books, "{when}");
            is(&ben.opens("/").await, "ready");
        });
    }
}

/// It passed its test, and the program ended before its trial began. It is not among the builder's open wishes
/// any more, so somebody has to look for it.
#[test]
fn a_checked_wish_gets_its_trial() {
    play(async {
        let (town, mut ben) = sent().await;
        let builder = town.program(|program| program.builder.clone());
        let end = builder.go_on(&town.made().await[0].id).await;
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        assert_eq!(builder.waiting().await, Ok(vec![]));
        is(&ben.opens("/").await, "it gets ready");
        let asked = town.model.asked().len();
        town.starts_with(|_| {}).await;
        let _works = town.works();
        settle().await;
        is(&ben.opens("/").await, "ready");
        assert_eq!(town.model.asked().len(), asked);
    });
}

/// The program ends while somebody sends a wish. The page says if it is there, and the same form still works.
#[test]
fn a_wish_is_written_down_or_it_is_not_there() {
    let calls = play(async {
        let (town, ben, form) = at_the_form().await;
        town.answers(ben.wish(&form, STEPS)).await;
        town.outside.calls()
    });
    for (number, name) in calls.iter().enumerate() {
        for trouble in [Trouble::CrashBefore, Trouble::CrashAfter] {
            play(async {
                let when = format!("{trouble:?} at call {number}, {name}");
                let (town, mut ben, form) = at_the_form().await;
                town.outside.trouble(number, trouble);
                town.is_cut_off(ben.wish(&form, STEPS)).await;
                town.starts_with(|_| {}).await;
                let shows = match town.rows().await.open.len() {
                    0 => "no wish, a pupil",
                    _ => "in line, it is next",
                };
                is(&ben.opens("/").await, shows);
                is(&ben.sends(&form, STEPS).await, "in line, it is next");
                assert_eq!(town.made().await.len(), 1, "{when}");
                assert_eq!(town.rows().await.open.len(), 1, "{when}");
            });
        }
    }
}

/// The program ends while somebody says yes or no.
#[test]
fn an_answer_counts_or_it_does_not() {
    let asked = async |answer: &str| {
        let (town, mut ben) = sent().await;
        town.builds().await;
        let question = ben.opens(answer).await;
        town.outside.forget();
        let request = ben.form(answer, &fields(&question, answer, None));
        (town, ben, question, request)
    };
    for (answer, shows, state) in [
        ("/trial/yes", "their own app", WishState::Accepted),
        ("/trial/no", "the trial is over", WishState::Refused),
    ] {
        let calls = play(async {
            let (town, _, _, request) = asked(answer).await;
            town.answers(request).await;
            town.outside.calls()
        });
        for (number, name) in calls.iter().enumerate() {
            play(async {
                let when = format!("{answer}: the program ended after call {number}, {name}");
                let (town, mut ben, question, request) = asked(answer).await;
                town.outside.trouble(number, Trouble::CrashAfter);
                town.is_cut_off(request).await;
                town.starts_with(|_| {}).await;
                let (shows_now, state_now) = match town.row(BEN).await.stored_trial() {
                    Some(_) => ("ready", WishState::Trying),
                    None => (shows, state),
                };
                is(&ben.opens("/").await, shows_now);
                assert_eq!(town.made().await[0].state, state_now, "{when}");
                is(&ben.presses(&question, answer).await, shows);
                assert_eq!(town.made().await[0].state, state, "{when}");
            });
        }
    }
}

/// While the program was off, the time of a trial ran out.
#[test]
fn an_old_trial_is_cleared_away_before_the_first_request() {
    play(async {
        for fails in [false, true] {
            let (town, _) = sent().await;
            let before = town.things();
            town.builds().await;
            assert_ne!(town.things(), before);
            town.stage().clock.pass(8 * 24 * 3600);
            let faults = &town.stage().fleet.faults;
            if fails {
                faults.next(FleetCall::Retire, FleetFault::Lost);
            }
            // It starts, also when that fails. Then it is done a minute later.
            town.starts_with(|_| {}).await;
            assert_eq!(faults.left(), 0);
            assert_eq!(town.row(BEN).await.stored_trial(), None);
            if fails {
                assert_ne!(town.things(), before);
                let _works = town.works();
                pass(Settling::EVERY.as_secs() + 1).await;
            }
            assert_eq!(town.made().await[0].state, WishState::Refused);
            assert_eq!(town.things(), before);
        }
    });
}

/// Somebody has repaired it, and starts the program again. Then nobody waits for five more minutes.
#[test]
fn a_restart_forgets_the_pauses() {
    play(async {
        let (town, mut ben) = sent().await;
        town.porter.sends_away(STEPS, Bad::Says(ModelError::Busy));
        let works = town.works();
        pass(1_000).await;
        is(&ben.opens("/").await, "it waits");
        drop(works);
        town.porter.is_kind();
        town.starts_with(|_| {}).await;
        let _works = town.works();
        settle().await;
        is(&ben.opens("/").await, "ready");
    });
}
