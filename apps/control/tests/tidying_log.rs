//! What the comparison with virtax leaves in the log. A process of its own, for the reason given in
//! `frame/log.rs`.
#![allow(clippy::unwrap_used, clippy::panic)]

use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::wiring::tidying::Tidying;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, PointId};
use yours_core::operation::{NoHook, StepError};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{PlatformError, Tag};
use yours_core::version::Base;
use yours_fleet::machines::{MachineFleet, Outside, Settings};
use yours_fleet::recover::Recovery;
use yours_testkit::build::{point, release, school_time};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::FakePlatform;
use yours_testkit::system::{FakeClock, FakeIds};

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

/// Its error repeats a text that a guest chose.
struct NoAnswer;

impl LiveDatabase for NoAnswer {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        let why = "the words of a pupil".to_owned();
        Box::pin(async { Err(PlatformError::Unknown { why }) })
    }

    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        unreachable!("nobody stops the live database here")
    }

    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        unreachable!("nobody stops the live database here")
    }

    fn go_back<'a>(&'a self, _: &'a PointId, _: &'a Tag) -> Answer<'a, (), StepError> {
        unreachable!("nobody goes back here")
    }
}

/// The ledger has a base, and virtax has nothing.
async fn tidying() -> Tidying {
    let (platform, ledger) = (
        Arc::new(FakePlatform::default()),
        Arc::new(FakeLedger::default()),
    );
    let image = format!("class-app@sha256:{}", "a".repeat(64));
    let base = Base {
        release: release("release-1"),
        app: AppSource::Image {
            reference: ImageRef::new(image).unwrap(),
        },
        point: point("the-lost-base"),
        school: point("the-lost-school"),
    };
    ledger.save_base(&base).await.unwrap();
    let outside = Outside {
        machines: platform.clone(),
        points: platform.clone(),
        networks: platform.clone(),
        disks: platform.clone(),
        capacity: platform.clone(),
        dialer: platform.clone(),
        workspace: platform,
        ledger,
        clock: Arc::new(FakeClock::new(school_time())),
        ids: Arc::new(FakeIds::default()),
        hook: Arc::new(NoHook),
    };
    let fleet = MachineFleet::new(outside, Settings::default());
    Tidying(Recovery::new(fleet, Arc::new(NoAnswer)))
}

#[tokio::test(start_paused = true)]
async fn what_is_lost_or_not_done_is_named_and_nothing_else_is_said() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _here = tracing::subscriber::set_default(subscriber);
    let restarts = Restarts {
        most: 0,
        within: Duration::from_secs(1),
    };
    let work = Background::start(vec![Arc::new(tidying().await)], restarts);
    tokio::time::sleep(Tidying::EVERY / 2).await;
    work.stop(Duration::from_secs(1)).await;

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    for part in ["the-lost-base", "the-lost-school", "LiveDatabase"] {
        assert_eq!(log.matches(part).count(), 1, "{part}: {log}");
    }
    assert!(!log.contains("pupil"), "{log}");
}
