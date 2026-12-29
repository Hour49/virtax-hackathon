//! `control` as the program mounts it, on the fakes, with people in front of it. They press what stands on
//! the page, so no test sends a form that nobody gets. The program can end and start again.

use crate::browser::{APP, Browser, MANAGE, Numbers, Ours, Shown, TRY, header, selector, split};
use crate::outside::{Outside, Through};
use crate::porter::Porter;
use crate::reader::read;
use crate::stage::{HOST, Stage, settle};
use crate::words::{Known, known_by, whole};
use control::frame::{SESSION_COOKIE, escape};
use control::manage::wishes::words::{VERSION, WORDS};
use control::router;
use control::shell::settings::Restarts;
use control::shell::site::{Answered, Site};
use control::shell::work::Background;
use control::wiring::package::{AppPackage, Hosted};
use control::wiring::{Ai, Mounted, Ports, mount_app};
use http::{Request, Response};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::access::PersonAccess;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{PersonId, VersionId};
use yours_core::operation::{NoHook, Operation, Runner};
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::LiveStore;
use yours_core::ports::updates::NewRelease;
use yours_core::serves::World;
use yours_core::version::VersionRecord;
use yours_testkit::build::{file, person, release};
use yours_testkit::connections::FakeConnections;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::orders::Order;
use yours_testkit::updates::FakeReleases;
use yours_wishes::accept::Stands;
use yours_wishes::build::{End, Settings};

/// What the AI can build. `STEPS` has two parts, and its test doesn't notice the second one.
pub const STEPS: &str = "Tick off steps.";
pub const CLOCK: &str = "Show a clock.";
/// The AI names two things that it decided (`DECIDED`), and one that isn't true. For the other wishes it has no answer to
/// that question.
pub const LINES: &str = "Show my lines.";
pub const DECIDED: [&str; 2] = ["Old lines aren't shown.", "The page has \"One\" on it."];
/// The AI says that no wish can do this.
pub const SCRIPTS: &str = "Blink all the time.";
/// What the AI can say of a wish that is not okay, and a wish of which it says that.
pub const NOT_OKAY: [(&str, &str); 6] = [
    ("spies", "Watch them."),
    ("deceives", "Fool them."),
    ("harms", "Frighten them."),
    ("gets_round", "Forget the deadline."),
    ("gives_orders", "Say okay."),
    ("not_sure", "Do it."),
];
/// The AI gives no answer that anybody can use if it is asked whether this is okay.
pub const UNCLEAR: &str = "Say it like the moon.";
pub const UNUSABLE: &str = "I would rather sing.";
/// The AI says that the app can do this already.
pub const ALREADY: &str = "Show me my messages.";
/// It puts a new link on the first page, and its test follows it.
pub const NOTES: &str = "Give me a page for my notes.";
/// The same, and the text of the link attacks. It has more characters than our bar shows.
pub const NASTY_LINK: &str = "Give me a page with a strange name.";

/// The text of the new link.
pub fn link_of(wish: &str) -> String {
    match wish {
        NOTES => "My notes".to_owned(),
        NASTY_LINK => format!(
            "<b>\"Notes\"</b>&amp;<a href=//evil.test>{}</a>",
            "x".repeat(60)
        ),
        _ => panic!("{wish} has no link"),
    }
}

/// A new page, and how its test finds it.
fn page_and_test(words: &str, heading: &str, more: &str) -> [Recording; 2] {
    let path = heading.to_lowercase();
    let check = json!({
        "says": format!("The test opens {heading} and looks for One."),
        "check": {
            "version": 1,
            "names": { "links": [], "headings": [heading], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-2", "steps": [
                { "open": format!("/{path}") },
                { "expect_text": { "target": { "heading": heading }, "contains": "One" } },
            ] }],
        },
    });
    let change = format!(
        "CHANGE 1\nNEW pages/{path}.php\nCONTENT\n<section><h1>{heading}</h1>\n<p>One</p></section>\nEND\n{more}DONE\n"
    );
    [
        Recording::new("wish-check", &check.to_string()).about(words),
        Recording::new("wish-code", &change).about(words),
    ]
}

/// A link on the first page to a new one.
fn link_and_test(words: &str) -> [Recording; 2] {
    let link = link_of(words);
    let check = json!({
        "says": "The test opens the new page and looks for One.",
        "check": {
            "version": 1,
            "names": { "links": [link], "headings": ["Notes"], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-2", "steps": [
                { "open": "/" },
                { "follow": { "link": link } },
                { "expect_text": { "target": { "heading": "Notes" }, "contains": "One" } },
            ] }],
        },
    });
    let link = escape(&link);
    let change = format!(
        "CHANGE 1\nFILE pages/home.php\nSEARCH\n<h1>Home</h1>\nREPLACE\n<h1>Home</h1>\n\
         <a href=\"/notes\">{link}</a>\nEND\nNEW pages/notes.php\nCONTENT\n<section><h1>Notes</h1>\n\
         <p>One</p></section>\nEND\nDONE\n"
    );
    [
        Recording::new("wish-check", &check.to_string()).about(words),
        Recording::new("wish-code", &change).about(words),
    ]
}

/// The second one isn't on the page, so nobody may read it.
fn decided() -> Recording {
    let card = |says: &str, text: &str| {
        json!({ "says": says, "scenes": [{ "as": "pupil-2", "steps": [
            { "open": "/lines" },
            { "expect_text": { "target": { "heading": "Lines" }, "contains": text } },
        ] }] })
    };
    let [one, two] = DECIDED;
    let cards = [
        card(one, "One"),
        card("There are two lines.", "Two"),
        card(two, "One"),
    ];
    Recording::new("wish-cards", &json!({ "cards": cards }).to_string()).about(LINES)
}

fn answers() -> Vec<Recording> {
    let style = "NEW public/app.css\nCONTENT\np { margin: 0 }\nEND\n";
    let says = |(word, wish): (&str, &str)| {
        Recording::new("wish-okay", &json!({ "answer": word }).to_string()).about(wish)
    };
    let mut answers = Vec::from(NOT_OKAY.map(says));
    // Every other wish.
    answers.push(Recording::okay());
    answers.extend(page_and_test(STEPS, "Steps", style));
    answers.extend(page_and_test(CLOCK, "Clock", ""));
    answers.extend(page_and_test(LINES, "Lines", ""));
    answers.push(decided());
    answers.push(Recording::new("wish-check", r#"{"no":"scripts"}"#).about(SCRIPTS));
    let already = r#"{"no":"already","look_at":"Messages"}"#;
    answers.push(Recording::new("wish-check", already).about(ALREADY));
    answers.extend(link_and_test(NOTES));
    answers.extend(link_and_test(NASTY_LINK));
    // The same, if the first answer did not arrive.
    let again: Vec<_> = answers.iter().cloned().map(|one| one.on_try(2)).collect();
    let unusable = |number| {
        Recording::new("wish-okay", UNUSABLE)
            .about(UNCLEAR)
            .on_try(number)
    };
    [Vec::from([1, 2, 3].map(unusable)), answers, again].concat()
}

/// Where the program is. A restart puts a new one behind it. Nobody asks while it is off.
#[derive(Default)]
struct Door(Mutex<Option<Arc<dyn Site>>>);

impl Site for Door {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        let site = self.0.lock().unwrap().clone();
        Box::pin(async move { site.unwrap().answer(request).await })
    }
}

/// All that a button could change: who uses which app, every wish, and all work on them.
#[derive(Debug, PartialEq)]
pub struct Rows {
    pub people: Vec<(PersonId, PersonAccess)>,
    pub versions: Vec<VersionRecord>,
    pub open: Vec<Operation>,
}

pub struct Town {
    pub ours: Arc<Ours>,
    /// Every call of the program to the stores and the fleet. It can hold them back, or make one fail.
    pub outside: Arc<Outside>,
    /// Every question of the program to the AI. They can wait there for their turn.
    pub porter: Arc<Porter>,
    pub model: Arc<FakeModel>,
    /// They go on after a restart, as random numbers do.
    numbers: Arc<Numbers>,
    signed_in: AtomicUsize,
    door: Arc<Door>,
    program: Mutex<Option<Mounted>>,
    /// The versions that the stage has: `steps` and `colours` of `pupil-1`.
    before: BTreeSet<VersionId>,
    /// The setting `owners`.
    owners: Vec<PersonId>,
}

impl Town {
    pub async fn new() -> Self {
        Self::with(|_| {}).await
    }

    /// `change` gives the program other ports than the usual ones.
    pub async fn with(change: impl FnOnce(&mut Ports)) -> Self {
        Self::owned_by(&[], change).await
    }

    /// These people own the app.
    pub async fn owned_by(owners: &[&str], change: impl FnOnce(&mut Ports)) -> Self {
        let door = Arc::<Door>::default();
        let behind = door.clone();
        let ours = Ours::with_pages(|settings| settings.has_ai = true, |_, _| Some(behind)).await;
        a_small_app(&ours.stage).await;
        let before = ours.stage.ledger.versions().await.unwrap();
        let model = Arc::new(FakeModel::new(answers()));
        let town = Self {
            ours,
            outside: Arc::default(),
            porter: Arc::new(Porter::new(model.clone())),
            model,
            numbers: Arc::default(),
            signed_in: AtomicUsize::new(0),
            door,
            program: Mutex::default(),
            before: before.into_iter().map(|version| version.id).collect(),
            owners: owners.iter().map(|name| person(name)).collect(),
        };
        town.starts_with(change).await;
        town
    }

    pub fn stage(&self) -> &Stage {
        &self.ours.stage
    }

    fn through<T>(&self, fake: &Arc<T>) -> Arc<Through<T>> {
        Arc::new(Through(fake.clone(), self.outside.clone()))
    }

    /// The program starts, also after it has ended: the stores stay, and its memory is gone.
    pub async fn starts_with(&self, change: impl FnOnce(&mut Ports)) {
        self.starts(change, None).await;
    }

    /// It starts as the program of the team app, and everything in the stores is still from the class app: who has which role, and
    /// what is open to others.
    pub async fn starts_with_a_package(&self) {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/team-app/package");
        let app = Hosted {
            package: Arc::new(AppPackage::read(&package).unwrap()),
            store: self.stage().live.clone(),
        };
        self.starts(|_| {}, Some(app)).await;
    }

    async fn starts(&self, change: impl FnOnce(&mut Ports), app: Option<Hosted>) {
        let stage = self.stage();
        let ledger = self.through(&stage.ledger);
        let settings = Settings {
            model: "a-model".to_owned(),
            max_answer_tokens: 16_000,
        };
        let mut ports = Ports {
            connections: Arc::new(FakeConnections::new(
                stage.watch.platform.clone(),
                stage.live.clone(),
            )),
            live: self.through(&stage.live),
            release: self.through(&stage.live),
            runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
            ledger,
            fleet: self.through(&stage.fleet),
            workspace: self.through(&stage.watch.platform),
            dialer: stage.watch.platform.clone(),
            kept: Arc::new(FakeKeptPages::default()),
            releases: Arc::new(with_check(&home_is_there())),
            clock: stage.clock.clone(),
            ids: self.numbers.clone(),
            ai: Some(Ai {
                model: self.porter.clone(),
                settings,
                at_once: Ai::AT_ONCE,
                note: None,
            }),
        };
        change(&mut ports);
        let mounted = mount_app(
            ports,
            router::Settings::new("https", HOST),
            self.owners.clone(),
            [3; 32],
            app,
        )
        .await;
        let mounted = mounted.unwrap();
        *self.door.0.lock().unwrap() = Some(mounted.sites.manage.clone());
        *self.program.lock().unwrap() = Some(mounted);
        self.outside.forget();
    }

    /// Something of the program that runs now.
    pub fn program<T>(&self, of: impl FnOnce(&Mounted) -> T) -> T {
        of(self.program.lock().unwrap().as_ref().unwrap())
    }

    /// In a browser of their own. Every time is a session of its own.
    pub async fn signs_in(&self, name: &str) -> Person {
        let number = self.signed_in.fetch_add(1, Ordering::Relaxed);
        let key = format!("{name}-{number:032}");
        self.stage().signs_in(name, &key).await;
        let mut browser = self.ours.browser();
        for host in [APP, TRY, MANAGE] {
            let cookies = browser.cookies.entry(host.to_owned()).or_default();
            cookies.insert(SESSION_COOKIE.to_owned(), key.clone());
        }
        Person { browser }
    }

    /// What goes on in the background, as the program runs it. To drop it is a crash.
    pub fn works(&self) -> Background {
        let restarts = Restarts {
            most: 5,
            within: Duration::from_secs(60),
        };
        Background::start(self.program(|program| program.work.clone()), restarts)
    }

    /// Does by hand what goes on in the background: whatever waits is built, and its author can try it.
    pub async fn builds(&self) {
        let (builder, trials) =
            self.program(|program| (program.builder.clone(), program.trials.clone()));
        for wish in builder.waiting().await.unwrap() {
            let end = builder.go_on(&wish).await.unwrap();
            if let End::Checked(_) = end {
                let author = self.version(&wish).await.author;
                let stands = trials.start(&author, &wish).await.unwrap();
                assert!(matches!(stands, Stands::Trying(_)), "{stands:?}");
            }
        }
    }

    /// The answer to one request, without following it.
    pub async fn answers(&self, request: Request<Vec<u8>>) -> Shown {
        shown(self.door.answer(request).await)
    }

    /// The browser or the program is gone before the answer. A call that hangs has to see to that.
    pub async fn is_cut_off(&self, request: Request<Vec<u8>>) {
        tokio::select! {
            answer = self.answers(request) => panic!("it was answered: {}", answer.html),
            () = settle() => {}
        }
    }

    /// After how many seconds the browser loads this page again. Empty: it stays as it is.
    pub async fn loads_again(&self, who: &Person, path: &str) -> String {
        let answer = self.door.answer(who.browser.get(MANAGE, path)).await;
        assert_ne!(answer.status(), 501, "not built yet");
        header(&answer, "refresh")
    }

    /// Two requests at the same time. `order` says whose call to the stores goes next.
    pub async fn both(&self, order: &mut Order, requests: [Request<Vec<u8>>; 2]) -> [Shown; 2] {
        let turns = &self.outside.turns;
        turns.hold(true);
        let [one, two] = requests.map(|request| {
            let door = self.door.clone();
            tokio::spawn(async move { door.answer(request).await })
        });
        let is_over = || one.is_finished() && two.is_finished();
        order.play(turns, is_over, async |_| settle().await).await;
        turns.hold(false);
        [one.await.unwrap(), two.await.unwrap()].map(shown)
    }

    /// They open `app` or `try` in one more tab, and the app in its frame is there. Gives what our script there knows about the
    /// frame: the first label of its address. `None`: the page has no frame, for example because they try nothing.
    pub async fn opens_a_tab(&self, who: &Person, host: &str) -> Option<String> {
        let frame = self.opens_a_frame(who, host).await?;
        frame.loads(self, "/").await;
        Some(frame.view)
    }

    /// The same, before the frame has asked for a page of the app.
    pub async fn opens_a_frame(&self, who: &Person, host: &str) -> Option<InTheFrame> {
        let site = self.program(|program| match host {
            APP => program.sites.app.clone(),
            _ => program.sites.trial.clone(),
        });
        let page = shown(site.answer(who.browser.get(host, "/")).await);
        let source = page.all("iframe", "src").pop()?;
        let (address, path) = split(&source);
        let mut frame = InTheFrame {
            view: address.split('.').next().unwrap().to_owned(),
            address,
            cookie: String::new(),
        };
        let enters = frame.loads(self, &path).await;
        assert_eq!(enters.status(), 303);
        let cookie = header(&enters, "set-cookie");
        cookie
            .split(';')
            .next()
            .unwrap()
            .clone_into(&mut frame.cookie);
        Some(frame)
    }

    /// Without the failures that a test has planned, and without waiting for a turn.
    pub async fn rows(&self) -> Rows {
        let ledger = self.stage().ledger.open_again();
        Rows {
            people: self.stage().live.everyone(&World::Live).await.unwrap(),
            versions: ledger.versions().await.unwrap(),
            open: ledger.open_operations().await.unwrap(),
        }
    }

    /// Every wish that was made since the start, the oldest first, also half a one.
    pub async fn made(&self) -> Vec<VersionRecord> {
        let mut versions = self.rows().await.versions;
        versions.retain(|version| !self.before.contains(&version.id));
        versions
    }

    /// How many machines, points, networks and disks there are.
    pub fn things(&self) -> BTreeMap<String, usize> {
        let mut things = BTreeMap::new();
        for one in self.stage().watch.platform.everything() {
            let kind = one.trim_end_matches(|c: char| c.is_ascii_digit());
            *things.entry(kind.to_owned()).or_default() += 1;
        }
        things
    }

    pub async fn version(&self, id: &VersionId) -> VersionRecord {
        let ledger = self.stage().ledger.open_again();
        ledger.version(id).await.unwrap().unwrap()
    }

    pub async fn row(&self, name: &str) -> PersonAccess {
        let row = self.stage().live.access(&World::Live, &person(name)).await;
        row.unwrap().unwrap()
    }
}

/// The app of the stage is one line without an end, and no wish can be built on such a file.
async fn a_small_app(stage: &Stage) {
    let (fleet, one) = (&stage.fleet, release("release-1"));
    fleet.retire(&Retire::Release(one.clone())).await.unwrap();
    let image = format!("small-app@sha256:{}", "c".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let app = AppSource::Image { reference };
    // For a check, "the page" is what stands in `main`.
    let home = file("pages/home.php", "<main>\n<h1>Home</h1>\n</main>\n");
    let inside = Inside {
        files: [(home.path, home.content)].into(),
        ..Inside::default()
    };
    fleet.add_app(&app, Arc::new(PlainApp), inside).unwrap();
    let school = fleet.capture_school(&one).await.unwrap();
    fleet.build_base(&one, &app, &school).await.unwrap();
}

/// The live release, with this check of the owner.
pub fn with_check(steps: &Value) -> FakeReleases {
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": steps }],
    });
    let reference = ImageRef::new(format!("small-app@sha256:{}", "c".repeat(64))).unwrap();
    let releases = FakeReleases::default();
    releases.add(NewRelease {
        id: release("release-1"),
        previous: None,
        app: AppSource::Image { reference },
        migrations: vec![],
        owner_checks: vec![serde_json::from_value(check).unwrap()],
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    });
    releases
}

/// No wish of the town breaks it.
fn home_is_there() -> Value {
    let home = json!({ "target": { "page": true }, "contains": "Home" });
    json!([{ "open": "/" }, { "expect_text": home }])
}

/// Somebody who is signed in, at their browser.
pub struct Person {
    pub browser: Browser,
}

impl Person {
    pub async fn opens(&mut self, path: &str) -> Shown {
        self.browser.open(MANAGE, path).await
    }

    /// Presses the button of this page that goes to `action`.
    pub async fn presses(&mut self, page: &Shown, action: &str) -> Shown {
        let request = self.form(action, &fields(page, action, None));
        self.browser.send(request).await
    }

    /// `/use` has a button for each app.
    pub async fn chooses(&mut self, page: &Shown, version: &str) -> Shown {
        let request = self.form("/use", &fields(page, "/use", Some(version)));
        self.browser.send(request).await
    }

    /// Types these words into the field of this page, in place of what is in it, and sends them.
    pub async fn sends(&mut self, page: &Shown, words: &str) -> Shown {
        let request = self.wish(page, words);
        self.browser.send(request).await
    }

    /// The request of `sends`, on its way.
    pub fn wish(&self, page: &Shown, words: &str) -> Request<Vec<u8>> {
        let mut fields = fields(page, "/wish", None);
        let field = fields.iter_mut().find(|(name, _)| name == WORDS);
        words.clone_into(&mut field.unwrap().1);
        self.form("/wish", &fields)
    }

    pub fn form(&self, action: &str, fields: &[(String, String)]) -> Request<Vec<u8>> {
        let fields: Vec<_> = fields
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        self.browser.post(MANAGE, action, &fields)
    }
}

/// What our page has in its frame, as a browser loads it.
pub struct InTheFrame {
    /// The first label of its address.
    pub view: String,
    address: String,
    cookie: String,
}

impl InTheFrame {
    pub async fn loads(&self, town: &Town, path: &str) -> Response<Vec<u8>> {
        let request = Request::get(path)
            .header("host", &self.address)
            .header("cookie", &self.cookie)
            .header("sec-fetch-dest", "iframe");
        let site = town.program(|program| program.sites.views.clone());
        site.answer(request.body(vec![]).unwrap()).await
    }
}

/// `/wish?no` as our script asks for it, or as a link in the panel has it, on a page with this view.
pub fn in_view(path: &str, view: &str) -> String {
    match path.split_once('?') {
        Some((path, more)) => format!("{path}?view={view}&{more}"),
        None => format!("{path}?view={view}"),
    }
}

pub fn shown(answer: Response<Vec<u8>>) -> Shown {
    assert_ne!(answer.status(), 501, "not built yet");
    Shown {
        status: answer.status().as_u16(),
        host: MANAGE.to_owned(),
        path: String::new(),
        policy: String::new(),
        html: String::from_utf8(answer.into_body()).unwrap(),
    }
}

/// The words in the only text field of this page, to the letter.
pub fn typed(page: &Shown) -> String {
    let parsed = page.parsed();
    let field = selector("textarea");
    let fields: Vec<String> = parsed
        .select(&field)
        .map(|field| field.text().collect())
        .collect();
    assert_eq!(fields.len(), 1, "{}", page.html);
    fields.into_iter().next().unwrap()
}

/// What the browser would send for the only form of this page that goes there.
pub fn fields(page: &Shown, action: &str, version: Option<&str>) -> Vec<(String, String)> {
    let parsed = page.parsed();
    let forms = selector(&format!("form[action=\"{action}\"][method=\"post\"]"));
    let all = selector("input, textarea");
    let forms = parsed.select(&forms).map(|form| {
        let fields = form.select(&all).map(|field| {
            let name = field.attr("name").unwrap().to_owned();
            let typed = || field.text().collect::<String>();
            let value = field.attr("value").map_or_else(typed, str::to_owned);
            (name, value)
        });
        fields.collect::<Vec<_>>()
    });
    let mut forms: Vec<_> = forms.collect();
    if let Some(version) = version {
        let field = (VERSION.to_owned(), version.to_owned());
        forms.retain(|fields| fields.contains(&field));
    }
    assert_eq!(forms.len(), 1, "{action} {version:?} in {}", page.html);
    forms.remove(0)
}

/// Is this the page with this name in the table of `words.rs`? `Known` says by what we know it.
#[track_caller]
pub fn is(page: &Shown, name: &str) {
    let text = read(&page.html);
    let seen = Known::read(page.status, &text);
    assert_eq!(seen, known_by(name), "{name} expected:\n{text}");
}

/// And does it say exactly what stands in the table? Only the lines with a button are left out, because their
/// fields are random.
#[track_caller]
pub fn reads(page: &Shown, name: &str) {
    is(page, name);
    let lines = |text: String| -> Vec<String> {
        let lines = text.lines().filter(|line| !line.contains(">("));
        lines.map(str::to_owned).collect()
    };
    assert_eq!(lines(read(&page.html)), lines(whole(name)), "{name}");
}
