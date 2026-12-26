//! A trial saves only the small records of its own wish (spec 02, "What a trial may save"). The machine hears the same
//! "refused" as for everything, so only we can tell the router that it was the trial, and no mistake of the app.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use serde_json::json;
use support::*;
use yours_access::{Error, Operation, Output, PageEnd};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewSubmission, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::ids::RequestId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_core::text::Text;
use yours_testkit::build::*;
use yours_testkit::run;

/// `pupil-1` tries `version-trial`, which is built on their older wish `version-steps`.
fn tries() -> Rig {
    let rig = Rig::trial();
    let mut version = built("version-trial");
    version.parent = wish("version-steps");
    run(rig.ledger.save_version(&version)).unwrap();
    run(rig.live.migrate(&World::Live, &[contract_2()])).unwrap();
    rig
}

fn answers(rig: &Rig, change: &AccessChange) {
    let (person, now) = (&rig.pass.person, rig.clock.now());
    run(rig.live.change_access(&World::Live, person, change, now)).unwrap();
}

/// They said yes, and the same version is their app now.
fn after_the_yes() -> Rig {
    let mut rig = tries();
    answers(&rig, &AccessChange::Accept { epoch: epoch(3) });
    let fork = Visitor::new("pupil-1").on("version-trial", "version-trial", epoch(4));
    rig.machine.purpose = fork.machine().purpose;
    rig.pass.epoch = epoch(4);
    rig.sync();
    rig
}

fn save(number: u16, write: Write) -> Operation {
    Operation::Save {
        step: step(number),
        form: form(),
        write,
    }
}

/// What others would get, and the small records of the older wish.
fn only_after_the_yes() -> [Operation; 5] {
    let work = NewSubmission {
        assignment: row(5),
        work: Text::new("My work").unwrap(),
    };
    let delete = class_app_v2::Write::DeleteExtra(extra("version-steps", "tick"));
    [
        message("teacher-1"),
        save(1, Write::CreateSubmission(work)),
        save(1, put("version-steps", "tick", json!(true))),
        save(1, Write::DeleteExtra(extra("version-steps", "tick"))),
        Operation::SaveV2 {
            step: step(1),
            form: form(),
            write: delete,
        },
    ]
}

#[test]
fn the_router_hears_that_it_was_the_trial() {
    for (number, operation) in only_after_the_yes().into_iter().enumerate() {
        let mut rig = tries();
        let (access, page) = (rig.service(), rig.pass.request.clone());
        // The same form can save something that the trial keeps. So nobody may say that nothing was saved.
        rig.op = save(2, put("version-trial", "tick", json!(true)));
        rig.call(&access).unwrap();
        assert!(!access.trial_did_not_save(&page), "a record of its own");

        rig.op = operation;
        let refused = Err(Error::Refused(Refusal::TrialMayNotSave));
        assert_eq!(rig.call(&access), refused, "{number}");
        assert!(access.trial_did_not_save(&page), "{number}");

        // Whatever the app does after that.
        rig.op = save(3, put("version-trial", "tick", json!(false)));
        rig.call(&access).unwrap();
        assert!(access.trial_did_not_save(&page), "{number}");
        // It is certain, so it is not "we don't know".
        assert_eq!(access.end(&page, PageEnd::Finished), Ok(()));
        assert!(!access.trial_did_not_save(&page), "the page is over");
    }
}

/// Otherwise a version that somebody uses could make us say that it is only a trial.
#[test]
fn outside_of_a_trial_the_router_never_hears_that() {
    for (number, operation) in only_after_the_yes().into_iter().enumerate() {
        let mut rig = after_the_yes();
        let access = rig.service();
        rig.op = operation;
        rig.call(&access).unwrap();
        assert!(!access.trial_did_not_save(&rig.pass.request), "{number}");
    }
    let not_theirs = || save(1, put("version-colours", "tick", json!(true)));
    let mut only_looks = tries();
    only_looks.pages[0].may_write = false;
    let said_no = tries();
    answers(&said_no, &AccessChange::EndTrial { epoch: epoch(3) });
    for (mut rig, operation, why) in [
        (after_the_yes(), message("teacher-2"), Refusal::AppRule),
        (after_the_yes(), not_theirs(), Refusal::OtherWish),
        // And in a trial, what a yes would not change.
        (tries(), not_theirs(), Refusal::OtherWish),
        (
            only_looks,
            message("teacher-1"),
            Refusal::OperationNotAllowed,
        ),
        (said_no, message("teacher-1"), Refusal::NotCurrent),
    ] {
        let access = rig.service();
        rig.op = operation;
        assert_eq!(rig.call(&access), Err(Error::Refused(why)));
        assert!(!access.trial_did_not_save(&rig.pass.request), "{why:?}");
    }
}

/// Somebody can have two pages of one trial open.
#[test]
fn only_the_page_that_tried_to_save_hears_it() {
    let mut rig = tries();
    let mut other = rig.pages[0].clone();
    other.pass.request = RequestId::new("request-second").unwrap();
    rig.pages.push(other.clone());
    let access = rig.service();
    rig.op = message("teacher-1");
    rig.call(&access).unwrap_err();
    assert!(access.trial_did_not_save(&rig.pass.request));
    assert!(!access.trial_did_not_save(&other.pass.request));
}

/// A form can change what the same trial saved before, and send a message, too. The trial keeps the change and refuses the
/// message. So our page must not say that what they have saved stays as it is. What is always true: their own app stays as
/// it is.
#[test]
fn a_form_that_the_trial_refuses_can_change_what_the_trial_saved_before() {
    let mut rig = tries();
    let mut next_form = rig.pages[0].clone();
    next_form.pass.request = RequestId::new("request-second").unwrap();
    rig.pages.push(next_form.clone());
    let access = rig.service();
    let draft = |number, text: &str| save(number, put("version-trial", "draft", json!(text)));
    rig.op = draft(1, "My first sentence");
    rig.call(&access).unwrap();

    rig.wire = Some(signed(&claims(&next_form.pass)));
    rig.op = draft(2, "");
    rig.call(&access).unwrap();
    rig.op = message("teacher-1");
    let refused = Err(Error::Refused(Refusal::TrialMayNotSave));
    assert_eq!(rig.call(&access), refused);
    // Now they read our page.
    assert!(access.trial_did_not_save(&next_form.pass.request));

    rig.op = Operation::Read(Read::Extra(extra("version-trial", "draft")));
    let now = json!({ "found": true, "value": "" });
    assert_eq!(rig.call(&access), Ok(Output::Read(now)));
}
