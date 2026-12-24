#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod support;

use serde_json::json;
use support::*;
use yours_access::{Error, Operation, Output};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{Read, Write};
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, Saved};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_testkit::build::*;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

// Every case executes a one-defect request AND its otherwise identical valid control.
macro_rules! refuses {
    ($name:ident, $why:ident, |$r:ident| $change:block) => {
        #[test]
        fn $name() {
            #[allow(unused_mut)]
            let mut $r = Rig::current();
            $change
            let denied = $r.result();
            let allowed = Rig::current().result();
            assert_eq!((denied, allowed), (Err(Error::Refused(Refusal::$why)), Rig::missing_record()));
        }
    };
}

refuses!(line_1_unknown_machine, MachineUnknown, |r| {
    r.ledger = std::sync::Arc::new(yours_testkit::ledger::FakeLedger::default());
    run(r.ledger.save_version(&built("version-steps"))).unwrap();
});

macro_rules! not_running {
    ($($name:ident => $state:ident),+ $(,)?) => {$ (
        refuses!($name, MachineNotRunning, |r| {
            r.machine.state = MachineState::$state;
            r.sync();
        });
    )+ };
}
not_running! {
    line_1_starting => Starting, line_1_draining => Draining,
    line_1_sleeping => Sleeping, line_1_waking => Waking,
    line_1_retiring => Retiring, line_1_gone => Gone, line_1_uncertain => Unknown,
}

refuses!(
    line_1_database_is_not_a_page_server,
    MachineServesNobody,
    |r| {
        r.machine.purpose = Purpose::Database;
        r.sync();
    }
);
refuses!(
    line_1_workspace_is_not_a_page_server,
    MachineServesNobody,
    |r| {
        r.machine.purpose = Purpose::Workspace {
            from: point("clean-point"),
        };
        r.sync();
    }
);
refuses!(line_2_missing_pass, PassInvalid, |r| {
    r.wire = None;
});
refuses!(line_2_wrong_signature, PassInvalid, |r| {
    r.wire = Some(signed_bytes(
        &serde_json::to_vec(&claims(&r.pass)).unwrap(),
        &Secret::new([7; 32]),
    ));
});
refuses!(line_2_expired_at_exact_second, PassExpired, |r| {
    r.clock.pass(60);
});
refuses!(line_2_not_yet_valid, PassExpired, |r| {
    r.clock.set(at(r.clock.now().seconds() - 1));
});
refuses!(line_2_page_not_active, PageEnded, |r| {
    r.pages.clear();
});
refuses!(line_3_another_machine, OtherMachine, |r| {
    r.machine.id = machine("machine-reused-address");
    r.caller = r.machine.id.clone();
    r.sync();
});
refuses!(line_3_another_version, OtherVersion, |r| {
    r.machine.purpose = Purpose::App(Serves::Private {
        version: version("different-version"),
        person: r.pass.person.clone(),
        epoch: r.pass.epoch,
    });
    run(r.ledger.save_version(&built("different-version"))).unwrap();
    r.sync();
});
refuses!(line_4_another_private_owner, OtherPerson, |r| {
    r.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: person("pupil-2"),
        epoch: r.pass.epoch,
    });
    r.sync();
});
refuses!(line_4_another_fork_epoch, OldFork, |r| {
    r.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: r.pass.person.clone(),
        epoch: epoch(1),
    });
    r.sync();
});
refuses!(line_5_old_release, OldRelease, |r| {
    r.pass.release = release("release-before-switch");
    r.sync();
});
refuses!(line_5_stale_current_epoch, NotCurrent, |r| {
    run(r.live.change_access(
        &World::Live,
        &r.pass.person,
        &AccessChange::MoveTo(r.pass.app_version.clone()),
        r.clock.now(),
    ))
    .unwrap();
});
refuses!(line_5_another_current_version, NotCurrent, |r| {
    r.live = std::sync::Arc::new(yours_testkit::live::FakeLive::new(
        yours_testkit::school::School::invented(),
        release("release-1"),
    ));
    run(r.live.change_access(
        &World::Live,
        &r.pass.person,
        &AccessChange::MoveTo(wish("different-version")),
        r.clock.now(),
    ))
    .unwrap();
});
refuses!(line_5_missing_person_row, NotCurrent, |r| {
    let mut school = yours_testkit::school::School::invented();
    school.people.retain(|p| p.id != r.pass.person);
    r.live = std::sync::Arc::new(yours_testkit::live::FakeLive::new(
        school,
        release("release-1"),
    ));
});
refuses!(line_6_foreign_wish_read, OtherWish, |r| {
    r.op = Operation::Read(Read::Extra(extra("foreign-wish", "tick")));
});

#[test]
fn line_6_foreign_wish_save_has_no_effect() {
    let mut bad = Rig::current();
    bad.op = Operation::Save {
        step: step(1),
        form: form(),
        write: put("foreign-wish", "tick", json!(true)),
    };
    let denied = bad.result();
    let stored = run(bad.live.record(
        &World::Live,
        &bad.pass.person,
        &extra("foreign-wish", "tick"),
    ));
    let mut good = Rig::current();
    good.op = Operation::Save {
        step: step(1),
        form: form(),
        write: put("version-steps", "tick", json!(true)),
    };
    let allowed = good.result();
    assert_eq!(denied, Err(Error::Refused(Refusal::OtherWish)));
    assert_eq!(stored, Ok(None));
    assert_eq!(
        allowed,
        Ok(Output::Saved(Saved::Now(json!({"value": true}))))
    );
}

#[test]
fn line_7_pupil_may_message_own_teacher_only() {
    let mut bad = Rig::current();
    bad.op = message("teacher-2");
    let denied = bad.result();
    let mut good = Rig::current();
    good.op = message("teacher-1");
    let allowed = good.result();
    assert_eq!(denied, Err(Error::Refused(Refusal::AppRule)));
    let Ok(Output::Saved(Saved::Now(value))) = allowed else {
        panic!("expected an allowed message, got {allowed:?}")
    };
    assert_eq!(value["from"], "pupil-1");
    assert_eq!(value["to"], "teacher-1");
    let visible = run(bad.live.read(
        &Visitor::new("teacher-2").arrive(),
        &Read::Messages { about_pupil: None },
        bad.clock.now(),
    ))
    .unwrap();
    assert!(!visible.to_string().contains("test message"));
}

#[test]
fn line_3_main_machine_release_is_checked_before_live_release() {
    let mut bad = Rig::main();
    bad.machine.purpose = Purpose::App(main_app("release-before-switch"));
    bad.sync();
    let denied = bad.result();
    let allowed = Rig::main().result();
    assert_eq!(denied, Err(Error::Refused(Refusal::OtherRelease)));
    assert_me(allowed);
}

fn assert_me(result: Result<Output, Error>) {
    let Ok(Output::Read(value)) = result else {
        panic!("expected me, got {result:?}")
    };
    assert_eq!(value["person"]["id"], "pupil-1");
}

#[test]
fn main_fallback_uses_current_wish_epoch() {
    let good = Rig::main();
    let mut stale = Rig::main();
    stale.pass.epoch = epoch(1);
    stale.sync();
    let denied = stale.result();
    let allowed = good.result();
    assert_eq!(denied, Err(Error::Refused(Refusal::NotCurrent)));
    assert_me(allowed);
}

#[test]
fn shared_machine_keeps_people_separate() {
    let mut rig = Rig::current();
    shared(&mut rig);
    rig.op = Operation::Read(Read::Submissions {
        assignment: None,
        pupil: Some(person("pupil-2")),
    });
    let other = rig.result();
    rig.op = Operation::Read(Read::Submissions {
        assignment: None,
        pupil: Some(person("pupil-1")),
    });
    let own = rig.result();
    assert_eq!(other, Ok(Output::Read(json!({"items": []}))));
    let Ok(Output::Read(value)) = own else {
        panic!("expected own submissions, got {own:?}")
    };
    let items = value["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item["pupil"] == "pupil-1"));
}

#[test]
fn inherited_wish_is_allowed() {
    let mut rig = Rig::current();
    let mut version = built("version-steps");
    version.parent = wish("parent-version");
    run(rig.ledger.save_version(&version)).unwrap();
    run(rig.ledger.save_version(&built("parent-version"))).unwrap();
    rig.op = Operation::Read(Read::Extra(extra("parent-version", "tick")));
    expect_allowed(&rig);
}

#[test]
fn missing_version_facts_fail_closed() {
    let mut rig = Rig::current();
    rig.ledger = std::sync::Arc::new(yours_testkit::ledger::FakeLedger::default());
    run(rig.ledger.save_machine(&rig.machine)).unwrap();
    assert_eq!(rig.result(), Err(Error::LedgerUnavailable));
}

#[test]
fn ledger_failure_is_not_an_unknown_machine_or_an_allow() {
    let rig = Rig::current();
    rig.ledger.faults.next(LedgerCall::Read, LedgerFault::Fails);
    assert_eq!(rig.result(), Err(Error::LedgerUnavailable));
    assert_eq!(rig.ledger.faults.left(), 0);
}

#[test]
fn live_failure_is_not_empty_success() {
    let rig = Rig::current();
    rig.live.faults.next(LiveCall::Read, LiveFault::Fails);
    assert_eq!(rig.result(), Err(Error::StoreUnavailable));
    assert_eq!(rig.live.faults.left(), 0);
}

#[test]
fn decision_1_precedes_2() {
    let mut rig = Rig::current();
    rig.machine.state = MachineState::Retiring;
    rig.sync();
    rig.wire = None;
    let first = rig.result();
    rig.machine.state = MachineState::Running;
    run(rig.ledger.save_machine(&rig.machine)).unwrap();
    let second = rig.result();
    assert_eq!(
        (first, second),
        (
            Err(Error::Refused(Refusal::MachineNotRunning)),
            Err(invalid())
        )
    );
}

#[test]
fn decision_2_precedes_3() {
    let mut rig = Rig::current();
    rig.machine.id = machine("other-machine");
    rig.caller = rig.machine.id.clone();
    rig.sync();
    rig.wire = None;
    let first = rig.result();
    rig.wire = Some(signed(&claims(&rig.pass)));
    let second = rig.result();
    assert_eq!(
        (first, second),
        (Err(invalid()), Err(Error::Refused(Refusal::OtherMachine)))
    );
}

#[test]
fn decision_3_precedes_4() {
    let mut rig = Rig::current();
    rig.machine.purpose = Purpose::App(Serves::Private {
        version: version("wrong-version"),
        person: person("pupil-2"),
        epoch: epoch(2),
    });
    run(rig.ledger.save_version(&built("wrong-version"))).unwrap();
    rig.sync();
    let first = rig.result();
    rig.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: person("pupil-2"),
        epoch: epoch(2),
    });
    rig.sync();
    let second = rig.result();
    assert_eq!(
        (first, second),
        (
            Err(Error::Refused(Refusal::OtherVersion)),
            Err(Error::Refused(Refusal::OtherPerson))
        )
    );
}

#[test]
fn decision_4_precedes_5() {
    let mut rig = Rig::current();
    rig.pass.release = release("old-release");
    rig.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: person("pupil-2"),
        epoch: epoch(2),
    });
    rig.sync();
    let first = rig.result();
    rig.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: person("pupil-1"),
        epoch: epoch(2),
    });
    rig.sync();
    let second = rig.result();
    assert_eq!(
        (first, second),
        (
            Err(Error::Refused(Refusal::OtherPerson)),
            Err(Error::Refused(Refusal::OldRelease))
        )
    );
}

#[test]
fn decision_5_precedes_6() {
    let mut rig = Rig::current();
    rig.pass.release = release("old-release");
    rig.sync();
    rig.op = Operation::Read(Read::Extra(extra("foreign-wish", "tick")));
    let first = rig.result();
    rig.pass.release = release("release-1");
    rig.sync();
    let second = rig.result();
    assert_eq!(
        (first, second),
        (
            Err(Error::Refused(Refusal::OldRelease)),
            Err(Error::Refused(Refusal::OtherWish))
        )
    );
}

#[test]
fn decision_6_precedes_7() {
    let mut trial = Rig::trial();
    trial.op = message("teacher-2");
    let first = trial.result();
    let mut current = Rig::current();
    current.op = message("teacher-2");
    let second = current.result();
    assert_eq!(
        (first, second),
        (
            Err(Error::Refused(Refusal::TrialMayNotSave)),
            Err(Error::Refused(Refusal::AppRule))
        )
    );
}

#[test]
fn current_request_succeeds_at_signing_and_last_valid_second() {
    let rig = Rig::current();
    let access = rig.service();
    let at_issue = rig.call(&access);
    rig.clock.pass(59);
    let before_expiry = rig.call(&access);
    assert_eq!(
        (at_issue, before_expiry),
        (Rig::missing_record(), Rig::missing_record())
    );
}

#[test]
fn read_only_page_cannot_save() {
    let mut rig = Rig::current();
    rig.pages[0].may_write = false;
    let read = rig.result();
    rig.op = message("teacher-1");
    let save = rig.result();
    assert_eq!(
        (read, save),
        (
            Rig::missing_record(),
            Err(Error::Refused(Refusal::OperationNotAllowed))
        )
    );
}

#[test]
fn allowed_extra_delete_reaches_store() {
    let mut rig = Rig::current();
    rig.op = Operation::Save {
        step: step(1),
        form: form(),
        write: Write::DeleteExtra(extra("version-steps", "tick")),
    };
    assert_eq!(rig.result(), Ok(Output::Saved(Saved::Now(json!(null)))));
}
