use super::super::*;
use http::{Request, Response};
use std::future::{Future, pending};
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Limits, Page, PageRequest};
use yours_core::ports::live::Session;
use yours_testkit::build::{person, release, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

/// Reverse-order IDs and an unmoving clock distinguish insertion order from key/time order.
#[derive(Default)]
struct ReverseIds(AtomicU64);

impl Ids for ReverseIds {
    fn random(&self) -> [u8; 16] {
        (u128::MAX - u128::from(self.0.fetch_add(1, Ordering::SeqCst))).to_be_bytes()
    }
}

#[derive(Default)]
pub(super) struct Guest {
    pub open: AtomicUsize,
    pub closed: AtomicUsize,
    pub said: Mutex<Option<OurPage>>,
}

impl Passes for Guest {
    fn open(&self, _: &OpenPage) -> Result<Secret<String>, PassError> {
        self.open.fetch_add(1, Ordering::SeqCst);
        Ok(Secret::new("test-pass".to_owned()))
    }

    fn close(&self, _: &RequestId) -> Ended {
        self.open.fetch_sub(1, Ordering::SeqCst);
        self.closed.fetch_add(1, Ordering::SeqCst);
        Ended {
            saves: Saves::Known,
            data_took_too_long: false,
        }
    }
}

impl OurPages for Guest {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        *self.said.lock().unwrap() = Some(page.clone());
        b"our page".to_vec()
    }
}

impl Dialer for Guest {
    fn send<'a>(
        &'a self,
        _: &'a MachineId,
        request: &'a PageRequest,
        _: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            if request.path == "/hold" {
                pending::<()>().await;
            }
            if request.path == "/failed" {
                return Err(DialError::NoAnswer {
                    why: "test failure".into(),
                });
            }
            let form = request
                .headers
                .iter()
                .find(|(name, _)| name == "x-app-form-id")
                .unwrap();
            Ok(Page {
                status: 200,
                headers: vec![],
                body: form.1.as_bytes().to_vec(),
            })
        })
    }
}

pub(super) struct Fixture {
    pub router: Arc<Router>,
    pub guest: Arc<Guest>,
    live: Arc<FakeLive>,
}

impl Fixture {
    pub async fn new() -> Self {
        Self::with_settings(Settings::new("https", "yours.test")).await
    }

    pub async fn with_settings(settings: Settings) -> Self {
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let platform = Arc::new(FakePlatform::default());
        let fleet = Arc::new(FakeFleet::new(platform, ledger.clone(), clock.clone()));
        let source = AppSource::Image {
            reference: ImageRef::new(format!("class-app@sha256:{}", "a".repeat(64))).unwrap(),
        };
        fleet
            .add_app(&source, Arc::new(PlainApp), Inside::default())
            .unwrap();
        let school = fleet.capture_school(&release("release-1")).await.unwrap();
        fleet
            .build_base(&release("release-1"), &source, &school)
            .await
            .unwrap();
        let guest = Arc::new(Guest::default());
        let outside = Outside {
            live: live.clone(),
            release: live.clone(),
            ledger,
            clock,
            fleet,
            dialer: guest.clone(),
            passes: guest.clone(),
            pages: guest.clone(),
            ids: Arc::new(ReverseIds::default()),
        };
        Self {
            router: Arc::new(Router::start(outside, settings).await),
            guest,
            live,
        }
    }

    pub async fn login(&self, who: &str, key: &str) -> Secret<String> {
        let key = Secret::new(key.to_owned());
        self.live
            .add_session(&Session {
                key: key.clone(),
                person: person(who),
                until: school_time().plus(3600),
            })
            .await
            .unwrap();
        key
    }

    pub async fn tab(&self, key: &Secret<String>) -> Tab {
        let view = self.router.view(key, Show::Current).await.unwrap();
        let request = Request::get(view.enter.expose())
            .header("host", &view.address)
            .body(vec![])
            .unwrap();
        let response = self.router.answer(request).await;
        assert_eq!(response.status(), 303);
        let cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Tab {
            address: view.address,
            cookie,
        }
    }

    pub fn said(&self) -> OurPage {
        self.guest.said.lock().unwrap().clone().unwrap()
    }

    pub fn clean(&self) {
        assert_eq!(self.guest.open.load(Ordering::SeqCst), 0);
    }
}

pub(super) struct Tab {
    pub address: String,
    cookie: String,
}

impl Tab {
    pub fn page(&self, path: &str) -> Request<Vec<u8>> {
        Request::get(path)
            .header("host", &self.address)
            .header("cookie", &self.cookie)
            .header("sec-fetch-dest", "iframe")
            .body(vec![])
            .unwrap()
    }

    pub fn save(&self, form: &str) -> Request<Vec<u8>> {
        Request::post("/save")
            .header("host", &self.address)
            .header("cookie", &self.cookie)
            .header("origin", format!("https://{}", self.address))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(format!("_form_id={form}&text=my+homework").into_bytes())
            .unwrap()
    }

    pub async fn form(&self, fixture: &Fixture) -> String {
        let response = fixture.router.answer(self.page("/form")).await;
        assert_eq!(response.status(), 200);
        String::from_utf8(response.into_body()).unwrap()
    }
}

pub(super) fn poll<F: Future + ?Sized>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

pub(super) fn play(future: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(future);
}

pub(super) type ResponseFuture<'a> = Pin<Box<dyn Future<Output = Response<Vec<u8>>> + Send + 'a>>;
