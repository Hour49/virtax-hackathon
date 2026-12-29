//! Everything wired together as the program does it: two people, two versions and a save, through the
//! public listener. The app in the machines asks the data listener, as the doorman would for it.

use crate::serve::LIMITS;
use crate::stage::{DOORMAN, MESSAGE, Street, door, soon, status};
use control::frame::{SANDBOX, SESSION_COOKIE};
use control::router;
use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{CutOff, Entrance, MOST_BYTES, Shell};
use control::shell::settings::Settings;
use control::shell::site::Public;
use control::wiring::{Mounted, Ports, mount, visitors};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::PointId;
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::guest::{CommandResult, DialError, Identity, Method, Page};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, Session};
use yours_core::ports::router::PageGate;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_testkit::build::{built, file, person, release, school_time, version, wish};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

const HOST: &str = "localhost:8080";
const ANA: &str = "pupil-1";
const BEN: &str = "pupil-2";

/// A save that a machine still wants to send when nobody waits for its page any more.
type Late = Arc<Mutex<Option<String>>>;

/// The class app in small. `/` shows whose version it is, the person's messages and a form. Sending
/// the form saves a message.
struct ClassApp {
    data: Street,
    late: Late,
    platform: Weak<FakePlatform>,
}

impl ClassApp {
    async fn ask(&self, visit: &Visit<'_>, line: &str, headers: &str, body: &str) -> String {
        let ask = self.request(visit, line, headers, body).await;
        self.data.ask(ask.as_bytes()).await
    }

    /// What the doorman makes of the app's request: it adds its key, and who the machine really is.
    async fn request(&self, visit: &Visit<'_>, line: &str, headers: &str, body: &str) -> String {
        let platform = self.platform.upgrade().unwrap();
        let machine = platform.who_is(visit.address).await.unwrap();
        let pass = header(visit, "x-app-pass");
        let length = body.len();
        format!(
            "{line} HTTP/1.1\r\nHost: data\r\nConnection: close\r\n{KEY_HEADER}: {DOORMAN}\r\n\
             {MACHINE_HEADER}: {machine}\r\nx-app-pass: {pass}\r\n{headers}\
             Content-Length: {length}\r\n\r\n{body}"
        )
    }

    async fn page(&self, visit: &Visit<'_>) -> Page {
        // The fleet asks this before anybody comes.
        if visit.request.path == "/health" {
            return html(200, "ok");
        }
        assert_ne!(visit.request.path, "/panic", "planned");
        let form = header(visit, "x-app-form-id");
        if visit.request.method == Method::Post {
            let headers = format!(
                "x-app-form-id: {form}\r\nx-app-step: 1\r\n\
                 Content-Type: application/json; charset=utf-8\r\n"
            );
            let line = "POST /v1/messages";
            if visit.request.path == "/late" {
                let save = self.request(visit, line, &headers, MESSAGE).await;
                *self.late.lock().unwrap() = Some(save);
                std::future::pending::<()>().await;
            }
            self.ask(visit, line, &headers, MESSAGE).await;
            // It says so whatever it heard, as a careless app does.
            return html(200, "saved");
        }
        let messages = self.ask(visit, "GET /v1/messages", "", "").await;
        let who = visit.inside.lock().unwrap();
        let who = who.files.values().next().unwrap();
        let who = String::from_utf8_lossy(who);
        html(200, &format!("{who} form={form} {messages}"))
    }
}

fn header<'a>(visit: &'a Visit<'_>, name: &str) -> &'a str {
    let mut headers = visit.request.headers.iter();
    let found = headers.find(|(known, _)| known == name);
    found.map(|(_, value)| value.as_str()).unwrap()
}

fn html(status: u16, body: &str) -> Page {
    Page {
        status,
        headers: vec![("content-type".into(), "text/html".into())],
        body: body.into(),
    }
}

impl GuestApp for ClassApp {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move { Ok(self.page(&visit).await) })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

/// The program on fakes. Ana uses her wish `steps`, and Ben the main app.
struct Together {
    shell: Shell,
    public: Street,
    data: Street,
    late: Late,
    gate: Arc<dyn PageGate>,
    live: Arc<FakeLive>,
}

async fn together() -> Together {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let (public, public_door) = door();
    let (data, data_door) = door();
    let late = Late::default();
    let app = ClassApp {
        data: data.clone(),
        late: late.clone(),
        platform: Arc::downgrade(&platform),
    };
    let parent = main_app(&fleet, app).await;
    anas_version(&fleet, &ledger, parent).await;
    sign_in(&live).await;
    let ports = ports(&live, ledger, fleet, platform, clock);
    let Mounted {
        access,
        sites,
        gate,
        work,
        ..
    } = mount(ports, router::Settings::new("http", HOST), vec![], [3; 32])
        .await
        .unwrap();
    let shell = Shell::start(
        Entrance {
            door: public_door,
            site: Arc::new(Public::new("localhost", sites)),
        },
        Entrance {
            door: data_door,
            site: Arc::new(DataEndpoint::new(Secret::new(DOORMAN.into()), access, None)),
        },
        work,
        LIMITS,
    );
    let together = Together {
        shell,
        public,
        data,
        late,
        gate,
        live,
    };
    let steps = AccessChange::MoveTo(wish("steps"));
    together.change(ANA, &steps).await;
    together
}

/// Everything outside of the program.
fn ports(
    live: &Arc<FakeLive>,
    ledger: Arc<FakeLedger>,
    fleet: FakeFleet,
    platform: Arc<FakePlatform>,
    clock: Arc<FakeClock>,
) -> Ports {
    Ports {
        connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
        live: live.clone(),
        release: live.clone(),
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        fleet: Arc::new(fleet),
        workspace: platform.clone(),
        dialer: platform,
        releases: Arc::new(yours_testkit::updates::FakeReleases::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
        ai: None,
        kept: Arc::new(FakeKeptPages::default()),
    }
}

async fn sign_in(live: &FakeLive) {
    for name in [ANA, BEN] {
        let session = Session {
            key: Secret::new(format!("session-of-{name}")),
            person: person(name),
            until: school_time().plus(3600),
        };
        live.add_session(&session).await.unwrap();
    }
}

async fn anas_version(fleet: &FakeFleet, ledger: &FakeLedger, parent: PointId) {
    let build = NewBuild {
        version: version("steps"),
        parent,
        files: vec![file("pages/who.php", "Ana's own version")],
    };
    fleet.publish(&build).await.unwrap();
    ledger.save_version(&built("steps")).await.unwrap();
}

async fn main_app(fleet: &FakeFleet, app: ClassApp) -> PointId {
    let image = format!("class-app@sha256:{}", "a".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let source = AppSource::Image { reference };
    let who = file("pages/who.php", "The main app");
    let inside = Inside {
        files: [(who.path, who.content)].into(),
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(app), inside).unwrap();
    let release = release("release-1");
    let school = fleet.capture_school(&release).await.unwrap();
    fleet.build_base(&release, &source, &school).await.unwrap()
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text
        .split_once(before)
        .unwrap_or_else(|| panic!("{text}"))
        .1;
    rest.split_once(after).unwrap_or_else(|| panic!("{text}")).0
}

/// A frame that is open in a browser.
struct Frame {
    address: String,
    cookie: String,
}

impl Together {
    async fn change(&self, name: &str, change: &AccessChange) {
        let (person, now) = (person(name), school_time());
        let changed = self.live.change_access(&World::Live, &person, change, now);
        changed.await.unwrap();
    }

    async fn get(&self, host: &str, path: &str, cookie: &str) -> String {
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
        );
        self.public.ask(ask.as_bytes()).await
    }

    /// The person loads our page at `app` or `try`, and the browser opens the frame in it.
    async fn opens(&self, name: &str, label: &str) -> Frame {
        let session = format!("{SESSION_COOKIE}=session-of-{name}");
        let page = self.get(&format!("{label}.{HOST}"), "/", &session).await;
        assert_eq!(status(&page), "200", "{page}");
        let source = between(&page, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        // On `app`, the frame in which somebody points at a place comes after it (spec 12, part 2).
        let named = [";", " "].map(|end| format!("frame-src http://{address}{end}"));
        assert!(named.iter().any(|named| page.contains(named)), "{page}");
        let closed = format!("sandbox=\"{}\"", SANDBOX.join(" "));
        assert!(page.contains(&closed), "{page}");
        let entered = self.get(address, &format!("/{path}"), "").await;
        assert_eq!(status(&entered), "303", "{entered}");
        Frame {
            address: address.to_owned(),
            cookie: between(&entered, "set-cookie: ", ";").to_owned(),
        }
    }

    async fn shows(&self, frame: &Frame) -> String {
        let page = self.get(&frame.address, "/", &frame.cookie).await;
        assert_eq!(status(&page), "200", "{page}");
        page
    }

    /// Sends the form with this ID and one more field, as `application/x-www-form-urlencoded`.
    async fn sends(&self, frame: &Frame, form: &str, field: &str) -> String {
        let body = format!("_form_id={form}&{field}");
        let head = self.save_head(frame, "/", body.len());
        self.public.ask(format!("{head}{body}").as_bytes()).await
    }

    fn save_head(&self, frame: &Frame, path: &str, length: usize) -> String {
        let Frame { address, cookie } = frame;
        format!(
            "POST {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nCookie: {cookie}\r\n\
             Origin: http://{address}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
             Content-Length: {length}\r\n\r\n"
        )
    }
}

/// The text of `MESSAGE`. The invented school has none like it.
const SAVED: &str = "My question";

#[tokio::test(start_paused = true)]
async fn two_people_see_two_versions_and_a_save_arrives() {
    let program = together().await;
    let ana = program.opens(ANA, "app").await;
    let ben = program.opens(BEN, "app").await;
    let page = program.shows(&ana).await;
    assert!(page.contains("Ana's own version"), "{page}");
    assert!(
        page.contains("HTTP/1.1 200 OK\r\n") && !page.contains(SAVED),
        "{page}"
    );
    assert!(program.shows(&ben).await.contains("The main app"));

    let form = between(&page, "form=", " ");
    let saved = program.sends(&ana, form, "text=hello").await;
    assert!(saved.ends_with("\r\n\r\nsaved"), "{saved}");
    assert!(program.shows(&ana).await.contains(SAVED));
    // Ben's page still has data, and nothing of Ana's.
    let page = program.shows(&ben).await;
    assert!(
        page.contains("\"items\"") && !page.contains(SAVED),
        "{page}"
    );

    // Neither the address nor the cookie alone opens Ana's frame.
    for cookie in ["", &ben.cookie] {
        let page = program.get(&ana.address, "/", cookie).await;
        assert_eq!(status(&page), "403", "{page}");
    }
    assert_eq!(soon(program.shell.stop()).await, CutOff::default());
}

#[tokio::test(start_paused = true)]
async fn a_trial_opens_on_its_own_address_only() {
    let program = together().await;
    let session = format!("{SESSION_COOKIE}=session-of-{BEN}");
    let host = format!("try.{HOST}");
    let none = program.get(&host, "/", &session).await;
    assert!(
        none.contains("not trying") && !none.contains("<iframe"),
        "{none}"
    );

    let trial = AccessChange::StartTrial {
        version: version("steps"),
        until: school_time().plus(600),
        copies: None,
    };
    program.change(BEN, &trial).await;
    let trial = program.opens(BEN, "try").await;
    let normal = program.opens(BEN, "app").await;
    assert!(program.shows(&trial).await.contains("Ana's own version"));
    assert!(program.shows(&normal).await.contains("The main app"));
}

/// The database gave no answer. The app says "saved" all the same, so the person gets our page, with
/// the text and without running it.
#[tokio::test(start_paused = true)]
async fn an_uncertain_save_shows_our_page_and_the_text() {
    let program = together().await;
    let ana = program.opens(ANA, "app").await;
    let page = program.shows(&ana).await;
    let form = between(&page, "form=", " ");
    program.live.faults.next(LiveCall::Save, LiveFault::Lost);
    let field = "text=%3Cscript%3Ealert(1)%3C%2Fscript%3E";
    let answer = program.sends(&ana, form, field).await;
    assert_eq!(program.live.faults.left(), 0);
    assert_eq!(status(&answer), "502", "{answer}");
    assert!(
        answer.contains("We don&#39;t know whether this was saved"),
        "{answer}"
    );
    assert!(
        answer.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{answer}"
    );
    assert!(!answer.contains("<script"), "{answer}");
}

/// The gate cut a save, and then the update went back. The release, the version and the epoch fit again,
/// so nothing but the closed pass refuses what the machine sends now. Without the gate, the same save
/// is good.
#[tokio::test(start_paused = true)]
async fn a_save_that_the_gate_cut_cannot_save_after_the_update_went_back() {
    for is_cut in [false, true] {
        let program = together().await;
        let ana = program.opens(ANA, "app").await;
        let page = program.shows(&ana).await;
        let body = format!("_form_id={}&text=hello", between(&page, "form=", " "));
        let ask = program.save_head(&ana, "/late", body.len()) + &body;
        let update_goes_back = async {
            sleep(Duration::from_millis(1)).await;
            if is_cut {
                program.gate.close().await;
                program.live.close_gate(&World::Live).await.unwrap();
                program.live.open_gate(&World::Live).await.unwrap();
                program.gate.open();
            }
            let late = program.late.lock().unwrap().take().unwrap();
            program.data.ask(late.as_bytes()).await
        };
        let (page, late) = tokio::join!(program.public.ask(ask.as_bytes()), update_goes_back);
        assert_eq!(status(&late), if is_cut { "403" } else { "201" }, "{late}");
        // Both hear the same: the app never answered.
        assert_eq!(status(&page), "502", "{page}");
        assert!(page.contains("know whether this was saved"), "{page}");
        let shown = program.shows(&ana).await;
        assert_eq!(shown.contains(SAVED), !is_cut, "{shown}");
    }
}

/// The listener stops reading, and the router says it: with its page and its protection.
#[tokio::test(start_paused = true)]
async fn a_save_that_is_too_large_gets_our_page() {
    let program = together().await;
    let ana = program.opens(ANA, "app").await;
    let head = program.save_head(&ana, "/", MOST_BYTES + 1);
    let answer = program.public.ask(head.as_bytes()).await;
    assert_eq!(status(&answer), "413", "{answer}");
    assert!(answer.contains("nothing was saved"), "{answer}");
    assert!(answer.contains("content-security-policy: "), "{answer}");
}

#[tokio::test(start_paused = true)]
async fn without_a_session_there_is_no_frame() {
    let program = together().await;
    let twice = format!("{SESSION_COOKIE}=session-of-{ANA}; {SESSION_COOKIE}=session-of-{ANA}");
    for cookie in ["", &format!("{SESSION_COOKIE}=another"), &twice] {
        let page = program.get(&format!("app.{HOST}"), "/", cookie).await;
        assert!(page.contains("Who do you want to be?"), "{page}");
        // People sign in on `app` only.
        let asks = program.get(&format!("try.{HOST}"), "/", cookie).await;
        assert_eq!(status(&asks), "303", "{asks}");
        let app = format!("location: http://app.{HOST}/");
        assert!(asks.contains(&app), "{asks}");
        for page in [page, asks] {
            assert!(!page.contains("<iframe"), "{page}");
            assert!(page.contains("frame-ancestors 'none'"), "{page}");
        }
    }
}

/// A mistake of ours in the middle of a page. The app may have saved before it.
#[tokio::test(start_paused = true)]
async fn a_panic_gets_our_page_and_a_save_is_called_uncertain() {
    let program = together().await;
    let ana = program.opens(ANA, "app").await;
    let page = program.shows(&ana).await;
    let body = format!("_form_id={}", between(&page, "form=", " "));
    let head = program.save_head(&ana, "/panic", body.len());
    let save = program.public.ask(format!("{head}{body}").as_bytes()).await;
    assert_eq!(status(&save), "502", "{save}");
    assert!(save.contains("whether this was saved"), "{save}");
    let view = program.get(&ana.address, "/panic", &ana.cookie).await;
    assert!(view.contains("could not be shown"), "{view}");
    // Nothing is left open: the next page works, and the stop waits for nobody.
    program.shows(&ana).await;
    assert_eq!(soon(program.shell.stop()).await, CutOff::default());
}

/// The address and the `Origin` of a frame have the port in them, except the usual one.
#[test]
fn visitors_are_told_the_port_that_we_really_have() {
    let offline = include_str!("../../profiles/offline.json");
    let settings = Settings::read(offline, &|_| None).unwrap();
    let seen = |settings: &Settings, port| {
        let router = visitors(settings, port);
        format!("{}://{}", router.scheme, router.host)
    };
    assert_eq!(seen(&settings, 40123), "http://localhost:40123");
    assert_eq!(seen(&settings, 80), "http://localhost");
    // Then something else has the certificate and the port.
    let behind = offline.replace("\"http\"", "\"https\"");
    let settings = Settings::read(&behind, &|_| None).unwrap();
    assert_eq!(seen(&settings, 8080), "https://localhost");
}
