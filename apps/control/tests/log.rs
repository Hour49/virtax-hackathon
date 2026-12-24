//! What the data endpoint logs. A process of its own: `tracing` decides for the whole process which
//! log lines are wanted, so tests without a log next to this one would switch it off now and then.
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

#[path = "shell/stage.rs"]
mod stage;

use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use http::Method;
use stage::{DOORMAN, FORM, MESSAGE, classroom};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_log_names_the_reason_and_holds_no_key_pass_or_content() {
    let room = classroom("pupil-1");
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        room.send(room.save(Method::POST, "/v1/messages", MESSAGE));
        let mut wrong_key = room.save(Method::POST, "/v1/messages", MESSAGE);
        wrong_key
            .headers_mut()
            .insert(KEY_HEADER, "hunter2".parse().unwrap());
        // Without the key, this name is only a claim.
        wrong_key
            .headers_mut()
            .insert(MACHINE_HEADER, "machine-claimed".parse().unwrap());
        room.send(wrong_key);
        let mut wrong_body = room.save(Method::POST, "/v1/messages", MESSAGE);
        *wrong_body.body_mut() = MESSAGE.replace("to", "secretly").into();
        room.send(wrong_body);
        let mut wrong_machine = room.read("/v1/me");
        wrong_machine
            .headers_mut()
            .insert(MACHINE_HEADER, "machine-2".parse().unwrap());
        room.send(wrong_machine);
        let mut odd_machine = room.read("/v1/me");
        odd_machine
            .headers_mut()
            .insert(MACHINE_HEADER, "Odd machine".parse().unwrap());
        room.send(odd_machine);
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("MachineUnknown"), "{log}");
    let refused: Vec<_> = log
        .lines()
        .filter(|line| line.contains("data request refused"))
        .map(|line| line.contains("machine=machine-"))
        .collect();
    // The wrong key and the odd name have no machine that we could name.
    assert_eq!(refused, [false, true, true, false], "{log}");
    for hidden in [
        DOORMAN,
        "hunter2",
        "machine-claimed",
        "Odd machine",
        &room.pass,
        "My question",
        "secretly",
        FORM,
    ] {
        assert!(!log.contains(hidden), "{hidden}");
    }
}
