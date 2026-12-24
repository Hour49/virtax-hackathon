use super::*;
use crate::router::{Ended, OurPages, Outside, PassError, Settings, Show};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::router::PageGate;
use yours_core::secret::Secret;
use yours_testkit::build::{person, release, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

#[derive(Default)]
struct Ends(AtomicUsize);

impl Passes for Ends {
    fn open(&self, _: &OpenPage) -> Result<Secret<String>, PassError> {
        Err(PassError {
            why: "no guest in this fixture".into(),
        })
    }

    fn close(&self, _: &RequestId) -> Ended {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ended {
            saves: Saves::Uncertain,
            data_took_too_long: false,
        }
    }
}

impl OurPages for Ends {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        page.status().to_string().into_bytes()
    }
}

#[test]
fn pass_guard_closes_once_on_completion_or_drop_and_keeps_uncertainty() {
    for finish in [false, true] {
        let passes = Ends::default();
        {
            let mut guard = OpenPass {
                passes: &passes,
                request: Some(RequestId::new("page").unwrap()),
            };
            if finish {
                assert_eq!(guard.close(), Saves::Uncertain);
            }
        }
        assert_eq!(passes.0.load(Ordering::SeqCst), 1);
    }
}

async fn signed_in() -> (Router, Arc<FakeLive>, Secret<String>) {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = Arc::new(FakeFleet::new(
        platform.clone(),
        ledger.clone(),
        clock.clone(),
    ));
    let ends = Arc::new(Ends::default());
    let outside = Outside {
        live: live.clone(),
        release: live.clone(),
        ledger,
        clock,
        fleet,
        dialer: platform,
        passes: ends.clone(),
        pages: ends,
        ids: Arc::new(FakeIds::default()),
    };
    let key = Secret::new("session".to_owned());
    live.add_session(&Session {
        key: key.clone(),
        person: person("pupil-1"),
        until: school_time().plus(3600),
    })
    .await
    .unwrap();
    (
        Router::start(outside, Settings::new("https", "yours.test")).await,
        live,
        key,
    )
}

#[test]
fn a_closed_gate_does_not_keep_a_signed_out_view_authenticated() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    runtime.block_on(async {
        let (router, live, key) = signed_in().await;
        let view = router.view(&key, Show::Current).await.unwrap();
        let enter = Request::get(view.enter.expose())
            .header("host", &view.address)
            .body(vec![])
            .unwrap();
        let entry = router.answer(enter).await;
        assert_eq!(entry.status(), 303);
        let cookie = entry.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        router.close().await;
        live.end_session(&key).await.unwrap();
        let request = Request::get("/")
            .header("host", &view.address)
            .header("cookie", cookie)
            .body(vec![])
            .unwrap();
        let now = tokio::time::Instant::now();
        let answer = router.answer(request).await;
        assert_eq!(answer.status(), 403);
        assert!(now.elapsed().is_zero());
    });
}
