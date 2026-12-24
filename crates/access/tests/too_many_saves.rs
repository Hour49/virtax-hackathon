//! Each save leaves its answer in the database for a day, and a version decides how often it saves. So a
//! person can save only so often through one version in 24 hours.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use serde_json::json;
use support::*;
use yours_access::{Access, ActivePage, Error, Operation, Output, PageEnd};
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::RequestId;
use yours_core::machine::Purpose;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, Saved};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_testkit::build::*;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

/// Smaller than the real one, because the store in memory is slow.
const MOST: u16 = 30;
const TOO_MANY: Result<Output, Error> = Err(Error::TooManySaves);
const DAY: u64 = 24 * 60 * 60;

/// `pupil-1`, who opens one page after the other.
struct Pupil {
    rig: Rig,
    access: Access,
    pages: u32,
}

impl Pupil {
    fn new() -> Self {
        let mut rig = Rig::current();
        rig.pages.clear();
        let access = rig.service().with_most_saves(MOST.into());
        let pages = 0;
        Self { rig, access, pages }
    }

    fn uses(&mut self, version: AppVersion, epoch_now: u64) {
        let (live, person) = (&self.rig.live, &self.rig.pass.person);
        let change = AccessChange::MoveTo(version.clone());
        run(live.change_access(&World::Live, person, &change, self.rig.clock.now())).unwrap();
        self.rig.machine.purpose = match &version {
            AppVersion::Main => Purpose::App(main_app("release-1")),
            AppVersion::Wish(_) => {
                Visitor::new("pupil-1")
                    .on("version-steps", "version-steps", epoch(epoch_now))
                    .machine()
                    .purpose
            }
        };
        run(self.rig.ledger.save_machine(&self.rig.machine)).unwrap();
        self.rig.pass.app_version = version;
        self.rig.pass.epoch = epoch(epoch_now);
    }

    /// One save of a page that was sent with this form: a small record, or in the normal app, which has none, a
    /// message.
    fn saves(&mut self, form_name: &str, number: u16) -> Result<Output, Error> {
        self.pages += 1;
        let old = &self.rig.pass;
        let about = PassFor {
            person: old.person.clone(),
            app_version: old.app_version.clone(),
            epoch: old.epoch,
            release: old.release.clone(),
            machine: old.machine.clone(),
            action: action(form_name),
            request: RequestId::new(format!("page-{}", self.pages)).unwrap(),
        };
        let page = ActivePage {
            pass: Pass::new(about, self.rig.clock.now()),
            world: World::Live,
            may_write: true,
            form: Some(form()),
            fixed_time: None,
        };
        let write = match self.rig.pass.app_version {
            AppVersion::Main => Write::CreateMessage(NewMessage {
                to: person("teacher-1"),
                about_pupil: person("pupil-1"),
                text: Text::new("hello").unwrap(),
            }),
            AppVersion::Wish(_) => put("version-steps", "one", json!(1)),
        };
        let operation = Operation::Save {
            step: step(number),
            form: form(),
            write,
        };
        let request = page.pass.request.clone();
        let wire = self.access.open(page).unwrap();
        let answer = run(self
            .access
            .execute(&self.rig.caller, Some(&wire), &operation));
        // The router asks this before it shows the app's answer.
        assert_eq!(self.access.too_many_saves(&request), answer == TOO_MANY);
        self.access.end(&request, PageEnd::Finished).unwrap();
        answer
    }

    /// As many as one version may save in a day.
    fn saves_as_often_as_it_may(&mut self) {
        for number in 0..MOST {
            let form = format!("form-{}", number / 10);
            assert_eq!(self.saves(&form, number % 10 + 1), now(), "{number}");
        }
    }
}

fn now() -> Result<Output, Error> {
    Ok(Output::Saved(Saved::Now(json!({ "value": 1 }))))
}

fn before() -> Result<Output, Error> {
    Ok(Output::Saved(Saved::Before(json!({ "value": 1 }))))
}

#[test]
fn one_save_more_is_refused_and_the_store_never_hears_of_it() {
    let mut pupil = Pupil::new();
    pupil.saves_as_often_as_it_may();
    // Whatever the store is asked from here on fails, and says so.
    pupil.rig.live.faults.next(LiveCall::Save, LiveFault::Fails);
    let refused = pupil.saves("one more", 1);
    assert_eq!(refused, TOO_MANY);
}

#[test]
fn an_answered_save_is_still_answered_at_the_limit() {
    let mut pupil = Pupil::new();
    assert_eq!(pupil.saves("form-0", 1), now());
    for _ in 0..3 {
        assert_eq!(pupil.saves("form-0", 1), before());
    }
    // The repeats did not count, so all of these still fit.
    for number in 1..MOST {
        let form = format!("form-{}", number / 10);
        assert_eq!(pupil.saves(&form, number % 10 + 1), now(), "{number}");
    }
    assert_eq!(pupil.saves("one more", 1), TOO_MANY);
    assert_eq!(pupil.saves("form-0", 1), before());
}

/// Otherwise a hostile version uses up the number, and the person can't save in the normal app.
#[test]
fn the_same_person_still_saves_in_the_normal_app() {
    let mut pupil = Pupil::new();
    pupil.saves_as_often_as_it_may();
    assert_eq!(pupil.saves("one more", 1), TOO_MANY);
    pupil.uses(AppVersion::Main, 3);
    let saved = pupil.saves("in the normal app", 1);
    assert!(
        matches!(saved, Ok(Output::Saved(Saved::Now(_)))),
        "{saved:?}"
    );
    // And going away and back does not empty the count.
    pupil.uses(wish("version-steps"), 4);
    assert_eq!(pupil.saves("one more", 1), TOO_MANY);
}

#[test]
fn a_day_later_it_may_save_again() {
    let mut pupil = Pupil::new();
    pupil.saves_as_often_as_it_may();
    pupil.rig.clock.pass(DAY - 1);
    assert_eq!(pupil.saves("one more", 1), TOO_MANY);
    // It counts in whole hours, so it can take one hour longer.
    pupil.rig.clock.pass(60 * 60 + 1);
    assert_eq!(pupil.saves("one more", 1), now());
}
