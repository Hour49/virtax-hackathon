//! Golden path 2 with everything real except virtax: the `live` wiring of `control`, its databases, both
//! releases of the class app, three wishes, and one that is built on another. `whole-update.sh` starts it. There is no
//! AI in it.
//!
//! virtax is a fake, so this says nothing about isolation, forks of memory or times.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod apps;
#[path = "../browser/mod.rs"]
mod browser;
mod docker;
mod film;
mod points;
mod virtax;
#[allow(dead_code)]
#[path = "../release_checks/wire.rs"]
mod wire;
mod wishes;

use apps::{ClassApp, source};
use browser::Browser;
use control::frame::StartSteps;
use control::shell::data::DataEndpoint;
use control::shell::log::log;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{LiveSchool, Outside, Real, Settings};
use control::shell::site::Public;
use control::updates::{OwnersUpdate, Standing};
use control::wiring::databases::Databases;
use control::wiring::kept_pages::KeptPagesFolder;
use control::wiring::live::{self, Live};
use control::wiring::visitors;
use docker::Docker;
use film::Film;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::time::sleep;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;
use virtax::Virtax;
use wire::Line;
use wishes::{ASKS, ASKS_TOO, BELOW_SAYS, FITS, FITS_NOT, ON_TOP, Wish, check_passes, puts_all_in};
use yours_adapter_postgres::v1::Postgres;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, UpdateId};
use yours_core::ports::connections::Connections;
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::ledger::Ledger;
use yours_core::serves::World;
use yours_fleet::machines;
use yours_testkit::guest::Inside;
use yours_testkit::platform::FakePlatform;
use yours_updates::run::{How, Question};

/// Uses the normal app.
const VISITOR: &str = "pupil-3";
/// What only the page of one release says.
const OLD: &str = "shared with you, in deadline order.";
const NEW: &str = "shared with you, in due order.";
const LONGEST: Duration = Duration::from_secs(900);
/// How often the first visits, all together, may load "The app is starting" again.
const LOADS_AGAIN: usize = 3;

fn setting(name: &str) -> String {
    let set = std::env::var(name);
    set.unwrap_or_else(|_| panic!("{name} is not set: start this with whole-update.sh"))
}

/// After how long the browser loads this page again, if it is the one of a machine that still starts. No other
/// failure counts, also not one that the browser would load again.
fn still_starts(page: &str) -> Option<Duration> {
    let (head, body) = page.split_once("\r\n\r\n")?;
    let ours = head.starts_with("HTTP/1.1 503") && body.contains("The app is starting");
    let seconds = head.lines().find_map(|line| line.strip_prefix("refresh: "));
    let seconds = seconds.filter(|_| ours)?;
    Some(Duration::from_secs(seconds.parse().ok()?))
}

/// What stays when `control` ends.
struct Server {
    settings: Settings,
    virtax: Arc<Virtax>,
    line: Arc<Line>,
}

impl Server {
    async fn new() -> Self {
        let profile = std::fs::read_to_string(setting("VX_UPDATE_PROFILE")).unwrap();
        let settings = Settings::read(&profile, &|name| std::env::var_os(name)).unwrap();
        let (run, gateway) = (setting("VX_UPDATE_RUN"), setting("VX_UPDATE_GATEWAY"));
        let docker = Docker::new(run.clone(), gateway.clone());
        let fake = Arc::new(FakePlatform::default());
        // In place of the doorman. Only containers of this run get there.
        let door = TcpListener::bind((gateway.as_str(), 9000)).await.unwrap();
        let line = Arc::<Line>::default();
        tokio::spawn(line.clone().serve(door));
        for (name, guest) in [("release-1", "class-app"), ("release-2", "class-app-v2")] {
            let app = ClassApp {
                image: format!("{run}:{name}"),
                docker: docker.clone(),
                scratch: PathBuf::from(setting("VX_UPDATE_SCRATCH")).join(name),
                line: line.clone(),
                running: Default::default(),
            };
            let inside = Inside {
                files: source(guest),
                ..Inside::default()
            };
            let image =
                ImageRef::new(setting(&format!("VX_UPDATE_{}", name.replace('-', "_")))).unwrap();
            fake.add_image(&image, Arc::new(app), inside);
        }
        let Outside::Real(real) = &settings.outside else {
            panic!("live must never get the fakes")
        };
        let database = real.database_image.clone();
        // The database itself is in the container of the machine.
        let nothing = Arc::new(yours_testkit::guest::PlainApp);
        fake.add_image(&database, nothing, Inside::default());
        let virtax = Virtax {
            fake,
            docker,
            database: (database, format!("{run}:postgres")),
            databases: Default::default(),
            points: Default::default(),
        };
        Self {
            virtax: Arc::new(virtax),
            settings,
            line,
        }
    }

    fn real(&self) -> &Real {
        let Outside::Real(real) = &self.settings.outside else {
            panic!("live must never get the fakes")
        };
        real
    }

    /// The program itself, as `main` puts it together.
    async fn opens(&self) -> Open {
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = door.local_addr().unwrap();
        let router = visitors(&self.settings, address.port());
        let (platform, streams) = (self.virtax.clone(), self.virtax.clone());
        let owners = self.settings.owners.clone();
        let steps = StartSteps::default();
        let parts = live::start(self.real(), platform, streams, router, owners, &steps).await;
        let parts = parts.unwrap();
        let endpoint = || DataEndpoint::new(parts.doorman_key.clone(), parts.access.clone());
        self.line.answers_with(endpoint());
        let public = Entrance {
            door: Box::new(door),
            site: Arc::new(Public::new(&self.settings.host, parts.sites)),
        };
        let data = Entrance {
            door: Box::new(TcpListener::bind("127.0.0.1:0").await.unwrap()),
            site: Arc::new(endpoint()),
        };
        Open {
            browser: Browser { address },
            update: parts.owners_update.unwrap(),
            ledger: parts.ledger,
            shell: Shell::start(public, data, parts.work, self.settings.limits),
        }
    }

    /// The same machines, ledger and database, while no `control` runs.
    async fn live(&self, machine: &MachineId) -> Live {
        let databases = Databases {
            streams: self.virtax.clone(),
            password: self.real().database_password.clone(),
        };
        let store = Arc::new(Postgres::on_machines(Arc::new(databases)));
        let connected = Connections::connect(&*store, &World::Live, machine).await;
        connected.unwrap();
        let (ledger, platform) = (&self.real().ledger_file, self.virtax.clone());
        let live = Live::new(store, ledger, platform, machines::Settings::default()).await;
        live.unwrap()
    }
}

struct Open {
    browser: Browser,
    update: Arc<OwnersUpdate>,
    /// Only for reading.
    ledger: Arc<dyn Ledger>,
    shell: Shell,
}

impl Open {
    async fn stops(self) {
        let cut_off = self.shell.stop().await;
        assert!(cut_off.work.is_empty(), "{:?}", cut_off.work);
    }

    async fn sees(&self, session: &str) -> String {
        let page = self.browser.opens(session, "/").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        page
    }

    /// Everybody's first page, before the update: the sessions of those with a wish, and the visitor's. On a
    /// busy computer a machine can need longer than the router waits. Only here is that no failure: from the
    /// beginning of the update on, nobody may get such a page.
    async fn first_visits(&self, wishes: &[&Wish]) -> (Vec<String>, String) {
        let everybody = wishes.iter().map(|one| (one.who, one.reads(), Some(*one)));
        let (mut sessions, mut left) = (Vec::new(), LOADS_AGAIN);
        for (who, reads, wish) in everybody.chain([(VISITOR, OLD, None)]) {
            let session = self.browser.signs_in(who).await;
            let page = loop {
                let page = self.browser.opens(&session, "/").await;
                match still_starts(&page) {
                    Some(wait) if left > 0 => {
                        left -= 1;
                        println!("{who}: the app is starting, {left} more loads");
                        sleep(wait).await;
                    }
                    _ => break page,
                }
            };
            assert!(page.starts_with("HTTP/1.1 200"), "{who}: {page}");
            assert!(page.contains(reads), "{who}: {page}");
            if let Some(wish) = wish {
                let is_whole = wish.id != ON_TOP.id || page.contains(BELOW_SAYS);
                assert!(is_whole, "the wish below is missing on release 1: {page}");
                assert!(
                    check_passes(wish, &page).await,
                    "the test is wrong, not the update: {:?} fails its own check on release 1: {page}",
                    wish.id
                );
            }
            sessions.push(session);
        }
        let visitor = sessions.pop().unwrap();
        (sessions, visitor)
    }

    /// For whoever reads a red run: a page doesn't say why somebody has another app than expected.
    async fn says_what_became_of_them(&self, update: &UpdateId) {
        let row = self.ledger.update(update).await.unwrap().unwrap();
        for (wish, tested) in &row.versions {
            println!("{wish}: {}", serde_json::to_string(tested).unwrap());
        }
    }

    /// Until the update is over, or asks the owner something. Somebody uses the normal app meanwhile. The second
    /// one is how many pages they got.
    async fn goes_on(&self, visitor: &str) -> (Stops, usize) {
        let (since, mut pages, mut last) = (Instant::now(), 0, None);
        loop {
            let standing = self.update.standing();
            if last.as_ref() != Some(&standing) {
                println!("{:>6} ms  {standing:?}", since.elapsed().as_millis());
            }
            match &standing {
                Standing::Over { how, .. } => return (Stops::Over(how.clone()), pages),
                Standing::WaitsForOwner { questions } => {
                    return (Stops::Asks(questions.clone()), pages);
                }
                Standing::Nothing | Standing::Works | Standing::TriesAgain { .. } => {}
            }
            assert!(since.elapsed() < LONGEST, "not over in time: {standing:?}");
            last = Some(standing);
            let page = self.browser.opens(visitor, "/").await;
            assert!(!page.starts_with("HTTP/1.1 5"), "{page}");
            pages += 1;
            sleep(Duration::from_millis(200)).await;
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Stops {
    Asks(Vec<Question>),
    Over(How),
}

#[test]
fn only_a_machine_that_still_starts_is_loaded_again() {
    let page = |status: &str, refresh: &str, body: &str| {
        still_starts(&format!("HTTP/1.1 {status}\r\n{refresh}\r\n{body}"))
    };
    let (again, starting) = ("refresh: 5\r\n", "<h1>The app is starting</h1>");
    let busy = "503 Service Unavailable";
    assert_eq!(page(busy, again, starting), Some(Duration::from_secs(5)));
    for (status, refresh, body) in [
        (busy, "", starting),
        (busy, "", "The app is starting\r\nrefresh: 5\r\n"),
        (busy, "refresh: 2\r\n", "<h1>Another page of ours</h1>"),
        ("502 Bad Gateway", again, starting),
        ("200 OK", again, starting),
    ] {
        assert_eq!(
            page(status, refresh, body),
            None,
            "{status} {refresh} {body}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-update.sh"]
async fn an_update_through_the_live_wiring_carries_a_wish_over_and_keeps_the_others_safe() {
    // As in the program, so that a run that fails can be read.
    log(LevelFilter::INFO, std::io::stderr).init();
    let server = Server::new().await;
    let (platform, streams) = (server.virtax.clone(), server.virtax.clone());
    let database = live::first_database(server.real(), LiveSchool::Test, platform, streams).await;
    let database = database.unwrap();
    server.opens().await.stops().await;
    let film = Film::of_this_run();
    let wishes = puts_all_in(&server.live(&database).await, film.is_some()).await;

    let open = server.opens().await;
    let (sessions, visitor) = open.first_visits(&wishes).await;

    let update = film::begins(film.as_ref(), &open).await;
    let (stops, pages) = open.goes_on(&visitor).await;
    assert!(pages > 10, "{pages} pages");
    let Stops::Asks(questions) = stops else {
        panic!("nobody was asked: {stops:?}")
    };
    let question = film::question(film.as_ref(), &questions);
    // The run has put both pages where the frames of the owner's page read them.
    let shown = KeptPagesFolder::beside(&server.real().ledger_file);
    let kept = shown.kept(&update, &question.version).await.unwrap();
    let kept = kept.expect("the owner would see no pages");
    assert_eq!(kept.build, question.build);
    let home = kept.differs.pairs.iter();
    let home = { home }.find(|pair| pair.old.address.as_str() == "/");
    let home = home.expect("the wish is about the first page");
    for (page, app) in [(&home.old, OLD), (&home.new, NEW)] {
        assert!(page.html.contains(ASKS.reads()) && page.html.contains(app));
    }
    film::says_yes(film.as_ref(), &open, &update, question).await;
    let (stops, _) = open.goes_on(&visitor).await;
    assert_eq!(stops, Stops::Over(How::Switched));
    open.says_what_became_of_them(&update).await;
    let left = shown.kept(&update, &question.version).await.unwrap();
    assert!(left.is_none(), "copies of people's pages are left");
    if let Some(film) = &film {
        film.is_over().await;
        // The owner's second yes counts too.
        let page = open.sees(&sessions[3]).await;
        assert!(
            page.contains(NEW) && page.contains(ASKS_TOO.reads()),
            "{page}"
        );
    } else {
        // Its own change does not have the words of the wish below it.
        let page = open.sees(&sessions[3]).await;
        for says in [NEW, ON_TOP.reads(), BELOW_SAYS] {
            assert!(page.contains(says), "{says:?} is missing: {page}");
        }
    }

    let page = open.sees(&sessions[0]).await;
    assert!(page.contains(NEW) && page.contains(FITS.says), "{page}");
    // Git can't do it and nobody asks an AI. The old version works with the new data, so its user keeps it.
    let page = open.sees(&sessions[1]).await;
    assert!(page.contains(FITS_NOT.says), "{page}");
    let page = open.sees(&sessions[2]).await;
    assert!(page.contains(NEW) && page.contains(ASKS.reads()), "{page}");
    let page = open.sees(&visitor).await;
    assert!(page.contains(NEW) && !page.contains(FITS.says), "{page}");

    server.virtax.docker.stood_still();
    // Only the live database is left of all the copies.
    assert_eq!(server.virtax.databases.lock().unwrap().len(), 1);
    open.stops().await;
}
