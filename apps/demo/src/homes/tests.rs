//! Who gets a container, and what becomes of one that is no use. The test is Docker and the apps. The clock stands still, and
//! jumps as soon as everybody only waits. So these times cost nothing.

use super::*;
use crate::docker::{NoWay, Pages};
use control::shell::serve::{Connection, Door, Entrance, NextConnection};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, Site};
use std::collections::{BTreeMap, BTreeSet};
use std::future::pending;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU8, AtomicUsize};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::time::sleep;
use yours_core::formats::change::FilePath;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Method, PageRequest};

/// Its relay runs. The app is still starting, or it has died.
const NOT_TAKEN: u8 = 0;
const LISTENS: u8 = 1;
/// Its relay too.
const GONE: u8 = 2;

/// What is in one container.
struct App {
    state: AtomicU8,
    /// Pages that it is making.
    open: AtomicUsize,
    /// How long it takes for one.
    page: Duration,
}

impl App {
    fn new(state: u8, page_ms: u64) -> Arc<Self> {
        Arc::new(Self {
            state: AtomicU8::new(state),
            open: AtomicUsize::new(0),
            page: Duration::from_millis(page_ms),
        })
    }

    fn is(&self, state: u8) -> bool {
        self.state.load(Ordering::SeqCst) == state
    }

    /// After this time. Never what it was before, or a dead one would come back.
    fn becomes(self: Arc<Self>, state: u8, after_ms: u64) {
        tokio::spawn(async move {
            sleep(Duration::from_millis(after_ms)).await;
            self.state.fetch_max(state, Ordering::SeqCst);
        });
    }
}

struct Way(Arc<App>);

impl Pages for Way {
    fn connect(&self) -> Answer<'_, Box<dyn Connection>, NoWay> {
        Box::pin(async {
            if self.0.is(NOT_TAKEN) {
                return Err(NoWay::NotTaken);
            }
            if self.0.is(GONE) {
                return Err(NoWay::Gone("gone".to_owned()));
            }
            let (ours, mut its) = duplex(1 << 12);
            let app = self.0.clone();
            app.open.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let (mut asked, mut more) = ([0; 1 << 12], [0; 1]);
                let _ = its.read(&mut asked).await;
                let (mut from, mut to) = tokio::io::split(its);
                tokio::select! {
                    () = sleep(app.page) => {
                        let _ = to.write_all(b"HTTP/1.1 200 OK\r\n\r\nhere").await;
                    }
                    // Whoever asked has gone away.
                    _ = from.read(&mut more) => {}
                }
                app.open.fetch_sub(1, Ordering::SeqCst);
            });
            Ok(Box::new(ours) as Box<dyn Connection>)
        })
    }
}

/// No app here asks for data.
struct Never;

impl Door for Never {
    fn next(&mut self) -> NextConnection<'_> {
        Box::pin(pending())
    }
}

impl Site for Never {
    fn answer<'a>(&'a self, _: http::Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(pending())
    }
}

/// Docker has made the container that was ordered, and this is in it.
fn made(order: Order, app: &Arc<App>) {
    let entrance = Entrance {
        door: Box::new(Never),
        site: Arc::new(Never),
    };
    let limits = Limits {
        request_time: Duration::from_secs(10),
        stop_time: Duration::from_secs(1),
        restarts: Restarts {
            most: 1,
            within: Duration::from_secs(1),
        },
    };
    let container = Container::new(Arc::new(Way(app.clone())), order.files.clone());
    order.answer(Ok(Home::new(container, Waiting::start(entrance, limits))));
}

/// A page of the version with this number.
async fn page(homes: &Homes, version: u64) -> Result<Page, DialError> {
    let path = FilePath::new("pages/new.php").unwrap();
    let inside = Mutex::new(Inside {
        files: [(path, version.to_string().into_bytes())].into(),
        ..Inside::default()
    });
    let request = PageRequest {
        method: Method::Get,
        path: "/".to_owned(),
        headers: vec![],
        body: vec![],
    };
    let visit = Visit {
        machine: &MachineId::new("machine-1").unwrap(),
        address: IpAddr::from([127, 0, 0, 1]),
        request: &request,
        inside: &inside,
    };
    homes.answer(visit).await
}

/// Its app died before it took a first connection. That looks like one that is still starting.
#[tokio::test(start_paused = true)]
async fn one_that_died_before_its_first_page_is_replaced() {
    let (homes, mut wants) = Homes::new(vec![], Files::new(), 8);
    let count = Arc::new(AtomicUsize::new(0));
    let containers = count.clone();
    tokio::spawn(async move {
        while let Some(order) = wants.orders.recv().await {
            let is_first = containers.fetch_add(1, Ordering::SeqCst) == 0;
            let state = if is_first { NOT_TAKEN } else { LISTENS };
            made(order, &App::new(state, 1));
        }
    });
    let mut answers = vec![];
    for _ in 0..20 {
        answers.push(page(&homes, 1).await.is_ok());
        sleep(Duration::from_secs(30)).await;
    }
    let count = count.load(Ordering::SeqCst);
    assert!(
        answers.contains(&true),
        "20 pages in {answers:?}, containers made: {count}"
    );
}

/// Two pages wait for the same container, after a Docker that took some seconds. They hear why before their own time is over: after
/// that, they would only hear that Docker is slow. For the terminal it is one trouble.
#[tokio::test(start_paused = true)]
async fn whoever_waits_for_an_app_that_never_starts_hears_that() {
    let (homes, mut wants) = Homes::new(vec![], Files::new(), 8);
    let docker = async {
        let order = wants.orders.recv().await.unwrap();
        sleep(Duration::from_secs(5)).await;
        made(order, &App::new(NOT_TAKEN, 0));
    };
    let (one, other, ()) = tokio::join!(page(&homes, 1), page(&homes, 1), docker);
    let why = "its app did not start".to_owned();
    for its in [one, other] {
        let why = why.clone();
        assert_eq!(its.err(), Some(DialError::NotReached { why }));
    }
    assert_eq!(wants.troubles.try_recv(), Ok(why));
    assert!(wants.troubles.try_recv().is_err(), "it says that twice");
}

/// Numbers that look like chance, and are the same in each run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % most
    }
}

const PLACES: usize = 3;
const VERSIONS: u64 = 7;

/// A slow Docker that fails now and then, apps that start late, and containers that die. Once `calm` is set, nothing goes wrong any
/// more. It panics if there are too many containers, or if one goes with a page open.
async fn docker(mut wants: Wants, mut dice: Dice, calm: Arc<AtomicBool>) {
    let (mut there, mut names) = (BTreeMap::new(), BTreeSet::new());
    while let Some(order) = wants.orders.recv().await {
        sleep(Duration::from_millis(1 + dice.below(3_000))).await;
        let goes = order.instead_of.as_ref();
        if let Some(gone) = goes.and_then(|name| there.remove(name)) {
            let gone: Arc<App> = gone;
            if gone.is(LISTENS) {
                let open = gone.open.load(Ordering::SeqCst);
                assert_eq!(open, 0, "it was removed with an open page");
            }
            gone.state.store(GONE, Ordering::SeqCst);
        }
        assert!(names.insert(order.name.clone()), "a name came twice");
        let is_calm = calm.load(Ordering::SeqCst);
        if !is_calm && dice.below(6) == 0 {
            order.answer(Err("Docker failed".to_owned()));
            continue;
        }
        let is_late = !is_calm && dice.below(4) == 0;
        let state = if is_late { NOT_TAKEN } else { LISTENS };
        let app = App::new(state, dice.below(4_000));
        there.insert(order.name.clone(), app.clone());
        assert!(there.len() <= PLACES, "{} containers", there.len());
        app.clone().becomes(LISTENS, dice.below(20_000));
        if !is_calm && dice.below(4) == 0 {
            app.clone().becomes(GONE, dice.below(5_000));
        }
        made(order, &app);
    }
}

/// Asks for one version after the other, and often goes away before the page is there. Some wait as long as they are let.
async fn visitor(homes: Arc<Homes>, mut dice: Dice) {
    for _ in 0..15 {
        let version = dice.below(VERSIONS);
        let patience = Duration::from_millis(dice.below(25_000));
        let _ = timeout(patience, page(&homes, version)).await;
        sleep(Duration::from_millis(dice.below(500))).await;
    }
}

/// In each place.
fn open_pages(homes: &Homes) -> Vec<usize> {
    let places = lock(&homes.kept.places);
    places.all.iter().map(|one| one.open).collect()
}

#[tokio::test(start_paused = true)]
async fn no_place_is_lost_and_there_are_never_too_many() {
    for seed in 0..100 {
        let (homes, wants) = Homes::new(vec![], Files::new(), PLACES);
        let (homes, calm) = (Arc::new(homes), Arc::new(AtomicBool::new(false)));
        let docker = tokio::spawn(docker(wants, Dice(seed), calm.clone()));
        let visitors = (0..12).map(|who| visitor(homes.clone(), Dice(seed * 1_000 + who)));
        let visitors: Vec<_> = visitors.map(tokio::spawn).collect();
        for visitor in visitors {
            visitor.await.unwrap();
        }
        calm.store(true, Ordering::SeqCst);
        sleep(Duration::from_secs(60)).await;
        let open = open_pages(&homes);
        assert!(open.len() <= PLACES, "seed {seed}: {open:?}");
        assert!(open.iter().all(|open| *open == 0), "seed {seed}: {open:?}");
        for version in 0..VERSIONS {
            // The first look may find a container that has died.
            let mut its = page(&homes, version).await;
            if its.is_err() {
                its = page(&homes, version).await;
            }
            assert!(its.is_ok(), "seed {seed}: {its:?}");
        }
        assert!(!docker.is_finished(), "seed {seed}: Docker found a mistake");
        docker.abort();
    }
}
