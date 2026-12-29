#![allow(clippy::unwrap_used)]
mod support;

use serde_json::json;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use support::*;
use yours_access::{Error, GuestRefusal, Operation, Output, sign, verify};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::Read;
use yours_core::formats::class_app_v2;
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::live::ReleaseState;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_testkit::build::*;
use yours_testkit::run;

fn public_refusal() -> GuestRefusal {
    GuestRefusal {
        status: 403,
        content_type: "application/json".to_owned(),
        cache_control: "no-store".to_owned(),
        body: "{\"error\":\"refused\"}".to_owned(),
    }
}

#[test]
fn every_internal_refusal_has_identical_guest_response() {
    let reasons = [
        Refusal::MachineUnknown,
        Refusal::MachineServesNobody,
        Refusal::MachineNotRunning,
        Refusal::PassInvalid,
        Refusal::PassExpired,
        Refusal::PageEnded,
        Refusal::OtherMachine,
        Refusal::OtherVersion,
        Refusal::OtherRelease,
        Refusal::OtherPerson,
        Refusal::OldFork,
        Refusal::OldRelease,
        Refusal::NotCurrent,
        Refusal::OperationNotAllowed,
        Refusal::OtherWish,
        Refusal::TrialMayNotSave,
        Refusal::AppRule,
    ];
    let results: Vec<_> = reasons
        .into_iter()
        .map(|reason| Error::Refused(reason).guest())
        .collect();
    assert_eq!(results, vec![public_refusal(); reasons.len()]);
}

#[test]
fn infrastructure_errors_never_expose_internal_details_to_guest() {
    let errors = [
        Error::LedgerUnavailable,
        Error::StoreUnavailable,
        Error::GateClosed,
        Error::OtherContent,
        Error::TookTooLong,
        Error::TooManySaves,
    ];
    let results: Vec<_> = errors.into_iter().map(|error| error.guest()).collect();
    assert_eq!(results, vec![public_refusal(); errors.len()]);
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

fn audited(rig: &Rig) -> (Result<Output, Error>, String) {
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let result = tracing::subscriber::with_default(subscriber, || rig.result());
    (result, capture.text())
}

#[test]
fn every_decision_line_logs_its_first_refusal() {
    type Case = (Refusal, fn(&mut Rig));
    let cases: [Case; 7] = [
        (Refusal::MachineNotRunning, |r| {
            r.machine.state = MachineState::Retiring;
            r.sync();
        }),
        (Refusal::PassInvalid, |r| {
            r.wire = None;
        }),
        (Refusal::OtherMachine, |r| {
            r.machine.id = machine("other-machine");
            r.caller = r.machine.id.clone();
            r.sync();
        }),
        (Refusal::OtherPerson, |r| {
            r.machine.purpose = Purpose::App(Serves::Private {
                version: version("version-steps"),
                person: person("pupil-2"),
                epoch: epoch(2),
            });
            r.sync();
        }),
        (Refusal::OldRelease, |r| {
            r.pass.release = release("old-release");
            r.sync();
        }),
        (Refusal::OtherWish, |r| {
            r.op = Operation::Read(Read::Extra(extra("foreign-wish", "tick")));
        }),
        (Refusal::AppRule, |r| {
            r.op = message("teacher-2");
        }),
    ];
    let results: Vec<_> = cases
        .into_iter()
        .map(|(reason, change)| {
            let mut rig = Rig::current();
            change(&mut rig);
            let (result, log) = audited(&rig);
            if rig.wire.is_some() {
                assert_no_secrets(&log, &rig);
            }
            (result, log.contains(&format!("{reason:?}")))
        })
        .collect();
    let expected: Vec<_> = cases
        .into_iter()
        .map(|(reason, _)| (Err(Error::Refused(reason)), true))
        .collect();
    assert_eq!(results, expected);
}

/// A refused save in contract 2 leaves the reason in the log and nothing of what was written.
#[test]
fn the_log_holds_nothing_of_a_save_in_contract_2() {
    let mut rig = Rig::current();
    let write = json!({
        "to": "teacher-2", "about_pupil": "pupil-1", "text": "a private note", "teacher_only": true
    });
    rig.op = Operation::SaveV2 {
        step: step(1),
        form: form(),
        write: class_app_v2::Write::CreateMessage(serde_json::from_value(write).unwrap()),
    };
    run(rig.live.migrate(&World::Live, &[contract_2()])).unwrap();
    let (result, log) = audited(&rig);
    assert_eq!(result, Err(Error::Refused(Refusal::AppRule)));
    assert!(log.contains("AppRule"), "{log}");
    assert_no_secrets(&log, &rig);
    for word in ["private", "teacher-2", "teacher_only"] {
        assert!(!log.contains(word), "{log}");
    }
}

#[test]
fn diagnostics_log_first_refusal_without_key_or_whole_pass() {
    let mut rig = Rig::current();
    rig.machine.purpose = Purpose::App(Serves::Private {
        version: version("version-steps"),
        person: person("pupil-2"),
        epoch: epoch(2),
    });
    rig.pass.release = release("old-release");
    rig.sync();
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let access = rig.service();
    let result = tracing::subscriber::with_default(subscriber, || rig.call(&access));
    let log = capture.text();
    assert_eq!(result, Err(Error::Refused(Refusal::OtherPerson)));
    assert!(
        log.contains("OtherPerson"),
        "first refusal name missing from audit log"
    );
    assert!(
        !log.contains("OldRelease"),
        "a later check must not replace the first refusal"
    );
    assert_no_secrets(&log, &rig);
    assert_no_secrets(&format!("{access:?} {result:?}"), &rig);
}

fn assert_no_secrets(text: &str, rig: &Rig) {
    let key = key();
    let key_text = std::str::from_utf8(key.expose()).unwrap();
    assert!(!text.contains(key_text));
    assert!(!text.contains(&format!("{:?}", key.expose())));
    assert!(!text.contains(rig.wire.as_ref().unwrap().expose()));
    assert!(!text.contains(&serde_json::to_string(&rig.pass).unwrap()));
}

#[test]
fn signing_verification_and_parse_errors_do_not_log_secrets() {
    let rig = Rig::current();
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let (signed, valid, malformed) = tracing::subscriber::with_default(subscriber, || {
        (
            sign(&key(), &rig.pass),
            verify(&key(), rig.wire.as_ref().unwrap(), rig.clock.as_ref()),
            verify(
                &key(),
                &Secret::new(format!("{}-bad", rig.wire.as_ref().unwrap().expose())),
                rig.clock.as_ref(),
            ),
        )
    });
    assert_eq!(malformed, Err(invalid()));
    assert!(signed.is_ok(), "signer must exist: {signed:?}");
    assert_eq!(valid, Ok(rig.pass.clone()));
    assert_no_secrets(&capture.text(), &rig);
    let wire = signed.unwrap();
    assert_eq!(format!("{wire:?} {wire}"), "[hidden] [hidden]");
    assert_eq!(format!("{:?} {}", key(), key()), "[hidden] [hidden]");
}
