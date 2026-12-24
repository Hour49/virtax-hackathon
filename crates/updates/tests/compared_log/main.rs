//! What a comparison that failed writes into the log. A process of its own, because the log belongs to the whole
//! process.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../record/site.rs"]
mod site;

use serde_json::json;
use site::*;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use yours_core::formats::release::{FieldName, OperationKind};
use yours_core::ids::{ClassId, Hash};
use yours_core::version::Verdict as Said;
use yours_testkit::build::person;
use yours_updates::compare::{
    CompareInput, Comparison, Fault, Gap, Look, Reason, StepKey, Verdict, compare,
};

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

/// What the log has after one comparison, and what came out of it.
fn logged(level: LevelFilter, stage: &Stage) -> (String, Said) {
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let ended = tracing::subscriber::with_default(log, || stage.compares());
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    (kept, ended.unwrap().verdict)
}

/// A teacher writes a message, and the version sends it twice, as in the live run of 24 December 2026.
fn sent_twice() -> Stage {
    let mut stage = stage(json!([{"open": "/messages"}, {"open": "/kestrel?of=ana"}]));
    stage.app.known_pages = ["/messages".to_owned()].into();
    for world in [A, A2, A_PLUS, B, B_PLUS] {
        let sends = if world == B_PLUS { 2 } else { 1 };
        let mut names = vec!["messages.list"];
        names.extend(vec!["messages.create"; sends]);
        let (mut one, mut other) = (html("Ana is ill").with(&names), html("Bob").with(&[]));
        for reply in [&mut one, &mut other] {
            for saved in reply.operations() {
                if saved.operation.as_str() == "messages.create" {
                    saved.kind = OperationKind::Write;
                }
                saved.about = vec![person("pupil-secret")];
                saved.classes = vec![ClassId::new("class-secret").unwrap()];
                let text = Hash::of(b"\"Ana is ill\"");
                saved.content = [(FieldName::new("secret_field").unwrap(), text)].into();
            }
        }
        stage.at(world, "GET /messages", one);
        stage.at(world, "GET /kestrel?of=ana", other);
    }
    stage.compare = compare;
    stage
}

fn ends(
    input: &CompareInput,
    step: Option<u16>,
    verdict: fn(Option<StepKey>) -> Verdict,
) -> Comparison {
    let step = step.map(|number| key("check", number, "pupil-1"));
    Comparison {
        overall: verdict(step),
        ..all_same(input)
    }
}

fn failed(step: Option<StepKey>) -> Verdict {
    let place = Some("save 2".to_owned());
    Verdict::Failed(Reason {
        kind: Fault::Saves,
        step,
        place,
    })
}

/// One test, so that nothing else runs in this process meanwhile.
#[test]
fn a_failure_is_logged_with_how_often_each_world_did_what_and_nothing_else() {
    let mut stage = sent_twice();
    let (log, verdict) = logged(LevelFilter::INFO, &stage);
    assert_eq!(verdict, Said::Failed);
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(log.contains("a comparison failed"), "{log}");
    assert!(log.contains("journey check, step 1, on /messages"), "{log}");
    let counts = "messages.create 1 1 1 1 2, messages.list 1 1 1 1 1";
    assert!(log.contains(counts), "{log}");

    // Nothing of a person, of a class, of a text or of an address that isn't ours, however much is logged.
    let at_the_other: fn(&CompareInput) -> Comparison = |input| ends(input, Some(2), failed);
    for compare in [compare, at_the_other] {
        stage.compare = compare;
        let (log, verdict) = logged(LevelFilter::TRACE, &stage);
        assert_eq!(verdict, Said::Failed);
        assert!(log.contains("a comparison failed"), "{log}");
        let hash = Hash::of(b"\"Ana is ill\"").to_string();
        for private in ["pupil", "secret", "ill", "kestrel", "ana", &hash] {
            let log = log.to_lowercase();
            assert!(!log.contains(private), "{private}: {log}");
        }
    }

    // Without a step there is nothing to count, and nobody asks after a comparison that didn't fail.
    let others: [fn(&CompareInput) -> Comparison; 4] = [
        |input| ends(input, None, failed),
        |input| ends(input, Some(1), |_| Verdict::Same),
        |input| {
            ends(input, Some(1), |step| {
                let (kind, place) = (Look::LooksDifferent, None);
                Verdict::NeedsPerson(Reason { kind, step, place })
            })
        },
        |input| {
            ends(input, Some(1), |step| {
                let (kind, place) = (Gap::NoAnswer, None);
                Verdict::Unsure(Reason { kind, step, place })
            })
        },
    ];
    for compare in others {
        stage.compare = compare;
        let (log, _) = logged(LevelFilter::INFO, &stage);
        assert_eq!(log, "");
    }
}
