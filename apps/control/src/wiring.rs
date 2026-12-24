//! Connects the features to the ports they use. Live never substitutes a fake.

use crate::shell::settings::{Outside, Settings};
use crate::shell::site::{Answered, Site, Sites};
use crate::shell::work::{Jobs, Work};
use http::{HeaderValue, Request, Response, StatusCode};
use std::io::Read;
use std::sync::Arc;
use yours_access::Access;
use yours_core::ids::ReleaseId;
use yours_core::secret::Secret;
use yours_core::time::Time;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

pub struct Parts {
    pub access: Arc<Access>,
    pub sites: Sites,
    pub work: Vec<Arc<dyn Work>>,
    pub doorman_key: Secret<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WiringError {
    #[error("no connection to {part}")]
    NotConnected { part: &'static str },
    #[error("system randomness unavailable")]
    Randomness,
    #[error("invalid offline seed")]
    OfflineSeed,
}

pub async fn connect(settings: &Settings) -> Result<Parts, WiringError> {
    match &settings.outside {
        Outside::Fakes => offline(),
        // The real adapters do not implement these ports yet. Do not connect any fake beside them.
        Outside::Real(_) => Err(WiringError::NotConnected {
            part: "postgres adapter",
        }),
    }
}

fn offline() -> Result<Parts, WiringError> {
    let release = ReleaseId::new("offline-1").map_err(|_| WiringError::OfflineSeed)?;
    let time = Time::from_seconds(1_798_027_200).map_err(|_| WiringError::OfflineSeed)?;
    let live = Arc::new(FakeLive::new(School::invented(), release));
    let access = Arc::new(Access::new(
        Secret::new(random()?),
        Arc::new(FakeClock::new(time)),
        Arc::new(FakeLedger::default()),
        live.clone(),
        vec![],
    ));
    let page = Arc::new(OfflinePage);
    Ok(Parts {
        access,
        sites: Sites {
            app: page.clone(),
            trial: page.clone(),
            manage: page,
            views: Arc::new(NoView),
        },
        work: vec![Arc::new(Jobs::new(live.clone(), live, vec![]))],
        doorman_key: Secret::new(random()?.iter().map(|byte| format!("{byte:02x}")).collect()),
    })
}

fn random() -> Result<[u8; 32], WiringError> {
    let mut bytes = [0; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|_| WiringError::Randomness)?;
    Ok(bytes)
}

/// The startup page until the frame/manage features mount their own sites.
struct OfflinePage;

impl Site for OfflinePage {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async {
            let mut answer = Response::new(b"<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Control offline</title><h1>Control is running offline</h1><p>The local services are ready.</p></html>".to_vec());
            answer.headers_mut().insert(
                "content-type",
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            answer
                .headers_mut()
                .insert("cache-control", HeaderValue::from_static("no-store"));
            answer.headers_mut().insert(
                "content-security-policy",
                HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
            );
            answer
        })
    }
}

struct NoView;

impl Site for NoView {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { crate::shell::site::empty(StatusCode::NOT_FOUND) })
    }
}
