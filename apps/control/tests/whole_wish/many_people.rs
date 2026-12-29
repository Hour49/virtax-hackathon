//! All 60 people of the team app, 16 of them in a version of their own: everybody presses at the same moment, again and
//! again, and their pages run at the same time (`wire.rs`). Then it is counted in the database and on everybody's pages.
//! Is a save lost or there twice? Does somebody see a row of another team, or a tick of somebody else?
//!
//! `whole-wish.sh many` starts it. Each save is one line in the file `VX_WISH_RAW`. With `VX_WISH_STATEMENTS`, another
//! file, Postgres logs its statements while everybody saves, so that `evidence/team-app-many/waiting.py` can say how long
//! saves wait for each other.

use crate::person::{Page, Person};
use crate::stage::{Open, Server, setting};
use crate::{READY, not_on_the_main_app, sends_the_wish};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Barrier, Semaphore};
use tokio::task::JoinSet;
use tokio::time::sleep;
use yours_core::version::WishState;

const ROUNDS: usize = 5;
/// So many admins get the wish with the numbers, and so many members the one with the list. All eight guests have one too.
const OF_A_ROLE: usize = 4;
/// So many wishes are built at the same time. The next ones are sent when there is room.
const AT_ONCE: usize = 4;
const LINES: usize = 4;
/// At some moment at least so many saves have to be open together, or this is no test of many saves at the same time.
/// One container alone can have four, one for each of its PHP processes. So with five, at least two containers save at
/// the same time. It was four before run 8 of `evidence/team-app-many`, which had 24.
const OPEN_TOGETHER: usize = 5;
/// Of each task on which everybody works in one round, one after the other.
const STATES: [(&str, &str); 4] = [
    ("todo", "To do"),
    ("doing", "Doing"),
    ("review", "In review"),
    ("done", "Done"),
];
/// Everything that is typed here begins so. Then comes the team that may see it.
const MARK: &str = "vx-";

/// Which app somebody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Has {
    Normal,
    Busy,
    Paste,
    Waiting,
}

impl Has {
    /// The folder of the wish in guests/team-app/wishes.
    fn name(self) -> &'static str {
        match self {
            Self::Normal => "the normal app",
            Self::Busy => "busy-people",
            Self::Paste => "paste-a-list",
            Self::Waiting => "waiting-for",
        }
    }
}

/// The invented people and their work, as the package has them.
struct Festival {
    tables: Value,
}

#[derive(Debug, Clone)]
struct Team {
    id: String,
    /// A guest reads and comments only.
    works: bool,
}

impl Festival {
    fn read() -> Self {
        let data = guest_file("package/data.json");
        Self {
            tables: data["tables"].clone(),
        }
    }

    fn rows(&self, table: &str) -> impl Iterator<Item = &Value> {
        self.tables[table].as_array().unwrap().iter()
    }

    fn teams(&self) -> Vec<&str> {
        self.rows("teams").map(|row| text(row, "id")).collect()
    }

    fn teams_of(&self, person: &str) -> Vec<Team> {
        let rows = self.rows("members");
        let rows = rows.filter(|row| text(row, "person") == person);
        rows.map(|row| Team {
            id: text(row, "team").to_owned(),
            works: text(row, "role") != "guest",
        })
        .collect()
    }

    /// What somebody has a wish for goes by their role. `before`: how many admins and how many members came before.
    fn has(&self, person: &str, before: &mut [usize; 2]) -> Has {
        let rows = self.rows("members");
        let rows = rows.filter(|row| text(row, "person") == person);
        let roles: BTreeSet<_> = rows.map(|row| text(row, "role")).collect();
        // Every second admin and every eleventh member, so that they are from all teams.
        let (which, each, wish) = match roles.into_iter().collect::<Vec<_>>()[..] {
            ["admin"] => (0, 2, Has::Busy),
            ["member"] => (1, 11, Has::Paste),
            ["guest"] => return Has::Waiting,
            _ => return Has::Normal,
        };
        let number = before[which];
        before[which] += 1;
        let is_one = number.is_multiple_of(each) && number < each * OF_A_ROLE;
        if is_one { wish } else { Has::Normal }
    }

    fn tasks_of(&self, team: &str) -> Vec<&Value> {
        let rows = self.rows("tasks");
        rows.filter(|row| text(row, "team") == team).collect()
    }

    /// On this one the whole team works in the same round.
    fn hot(&self, team: &str) -> i64 {
        let tasks = self.tasks_of(team);
        let hot = tasks.iter().find(|row| text(row, "state") == "todo");
        hot.unwrap()["id"].as_i64().unwrap()
    }

    /// Here everybody adds tasks.
    fn project(&self, team: &str) -> i64 {
        let mut rows = self.rows("projects");
        let first = rows.find(|row| text(row, "team") == team).unwrap();
        first["id"].as_i64().unwrap()
    }
}

fn guest_file(name: &str) -> Value {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/team-app");
    serde_json::from_slice(&fs::read(app.join(name)).unwrap()).unwrap()
}

fn text<'a>(row: &'a Value, field: &str) -> &'a str {
    row[field].as_str().unwrap()
}

/// What a person must not find on any page: the tasks of the teams that they are not in.
#[derive(Clone)]
struct NotTheirs {
    own: BTreeSet<String>,
    tasks: Arc<Vec<(String, String)>>,
}

impl NotTheirs {
    fn on(&self, page: &str) -> Vec<String> {
        let typed = page.split_whitespace();
        let typed =
            typed.filter_map(|word| Some((word.strip_prefix(MARK)?.split('-').next()?, word)));
        let from_before = self.tasks.iter();
        let from_before = from_before.filter(|(_, title)| page.contains(title.as_str()));
        let from_before = from_before.map(|(team, title)| (team.as_str(), title.as_str()));
        let all = typed.chain(from_before);
        let others = all.filter(|(team, _)| !self.own.contains(*team));
        others.map(|(_, words)| words.to_owned()).collect()
    }
}

struct Somebody {
    id: &'static str,
    browser: Person,
    home: Page,
    has: Has,
    teams: Vec<Team>,
    not_theirs: NotTheirs,
    pages: usize,
    /// How often they saw "The app is starting" and waited, as a browser does by itself.
    waited: usize,
}

impl Somebody {
    /// Every page that anybody gets goes through here.
    fn looks_at(&mut self, page: Page) -> Page {
        self.pages += 1;
        let others = self.not_theirs.on(&page.text());
        assert!(others.is_empty(), "{} sees {others:?}", self.id);
        page
    }

    /// Only for a page that somebody reads. A save is never sent again.
    async fn opens(&mut self, path: &str) -> Page {
        loop {
            let page = self.browser.opens(&self.home, path).await;
            if !self.has_to_wait(&page).await {
                return self.looks_at(page);
            }
        }
    }

    /// The app in the frame of this page. The address of the frame works once, so a browser that waits loads the page
    /// again that it came to.
    async fn looks_into(&mut self, ours: &Page) -> Page {
        let mut page = self.browser.looks_into(ours).await;
        while self.has_to_wait(&page).await {
            page = self.browser.loads_again(&page).await;
        }
        self.looks_at(page)
    }

    /// That page looks again by itself (docs/KNOWN.md, "a first visit can get"). Here a second later.
    async fn has_to_wait(&mut self, page: &Page) -> bool {
        let is_starting = page.status == 503 && page.heading() == "The app is starting";
        if is_starting {
            self.waited += 1;
            assert!(self.waited < 120, "{}: the app never starts", self.id);
            sleep(Duration::from_secs(1)).await;
        }
        is_starting
    }

    /// When all are ready. The status of the page that comes after it, and how long that took.
    async fn presses(
        &mut self,
        form: &Page,
        button: &str,
        typed: &[(&str, &str)],
        all: &Together,
    ) -> (u16, Took) {
        all.ready.wait().await;
        let (at, since) = (SystemTime::now(), Instant::now());
        let page = self.browser.presses(form, button, typed).await;
        let took = Took::since(at, since);
        (self.looks_at(page).status, took)
    }

    async fn gets_their_wish(mut self, room: Arc<Semaphore>) -> Self {
        if self.has != Has::Normal {
            let _room = room.acquire().await.unwrap();
            let wish = guest_file(&format!("wishes/{}/wish.json", self.has.name()));
            let page = sends_the_wish(&mut self.browser, text(&wish, "wish"), &mut []).await;
            assert_eq!(page.heading(), READY, "{}: {}", self.id, page.text());
            let trial = self.browser.follows(&page, "Try it").await;
            let inside = self.looks_into(&trial).await;
            assert_eq!(inside.status, 200, "{}: {}", self.id, inside.text());
            let question = self.browser.follows(&trial, "Yes, keep it").await;
            let done = self.browser.presses(&question, "Keep it", &[]).await;
            assert_eq!(done.heading(), "This is your app now", "{}", done.text());
        }
        let ours = self.browser.opens_ours().await;
        self.home = self.looks_into(&ours).await;
        assert_eq!(self.home.status, 200, "{}", self.home.text());
        self
    }
}

/// What an answer says about a save. If somebody pressed twice, the last of these counts that one of the answers says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Told {
    /// Somebody else was faster, so nothing was saved.
    NotSaved,
    /// An error page promises nothing: after it the row can be there once or not at all.
    Nothing,
    Saved,
}

/// In milliseconds.
#[derive(Debug, Clone, Copy)]
struct Took {
    /// When they pressed, since 1970, as the log of Postgres has it.
    at: u128,
    /// From the press to the page that comes after it.
    ms: u128,
}

impl Took {
    fn since(at: SystemTime, since: Instant) -> Self {
        let at = at.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        Self {
            at: at.as_millis(),
            ms: since.elapsed().as_millis(),
        }
    }
}

/// One save of one person: what they typed, and what they were told.
#[derive(Debug, Clone)]
struct Save {
    round: usize,
    kind: &'static str,
    person: &'static str,
    app: &'static str,
    /// The rows that it makes, in the words of `rows_there`.
    rows: Vec<String>,
    status: u16,
    took: Took,
}

impl Save {
    fn told(&self) -> Told {
        match self.status {
            200 => Told::Saved,
            409 => Told::NotSaved,
            _ => Told::Nothing,
        }
    }
}

/// What everybody shares while they save.
struct Together {
    festival: Festival,
    /// So that all of them press at the same moment.
    ready: Barrier,
}

/// All saves of one person. In each round there are three moments at which everybody presses at once.
async fn saves(mut one: Somebody, all: Arc<Together>) -> (Somebody, Vec<Save>) {
    let mut done = Vec::new();
    for round in 0..ROUNDS {
        let team = one.teams[round % one.teams.len()].clone();
        done.extend(comments(&mut one, &team, round, &all).await);
        done.push(works(&mut one, &team, round, &all).await);
        done.extend(moves(&mut one, &team, round, &all).await);
    }
    (one, done)
}

/// Everybody on the same task of their team, and each of them presses twice at the same moment, in one browser.
async fn comments(one: &mut Somebody, team: &Team, round: usize, all: &Together) -> [Save; 2] {
    let task = all.festival.hot(&team.id);
    let form = one.opens(&format!("/task?id={task}")).await;
    let words = format!("{MARK}{}-r{round}-{}", team.id, one.id);
    let typed = [("text", &*words)];
    let mut second = one.browser.clone();
    all.ready.wait().await;
    let (at, since) = (SystemTime::now(), Instant::now());
    let press = async |browser: &mut Person| {
        let page = browser.presses(&form, "Send comment", &typed).await;
        (page, Took::since(at, since))
    };
    let pressed = tokio::join!(press(&mut one.browser), press(&mut second));
    // Both are the same save, so there is one row for the two of them.
    let row = format!("comment|{task}|{}|{words}", one.id);
    [pressed.0, pressed.1].map(|(page, took)| {
        let page = one.looks_at(page);
        Save {
            round,
            kind: "comment, pressed twice",
            person: one.id,
            app: one.has.name(),
            rows: vec![row.clone()],
            status: page.status,
            took,
        }
    })
}

/// A new task, a list of them, or a tick: what somebody does in the app that they have.
async fn works(one: &mut Somebody, team: &Team, round: usize, all: &Together) -> Save {
    let project = all.festival.project(&team.id);
    let mark = format!("{MARK}{}-r{round}-{}", team.id, one.id);
    let task = |title: &str| format!("task|{}|{project}|{}|{title}", team.id, one.id);
    let (path, button, field, typed, kind, rows) = match one.has {
        Has::Waiting => {
            let tasks = all.festival.tasks_of(&team.id);
            // Two guests of a team tick different tasks, and some that both of them tick.
            let first = usize::from(one.id > other_guest(&all.festival, one.id, &team.id));
            let id = tasks[(first + 2 * round) % 7]["id"].as_i64().unwrap();
            let row = format!("tick|{}|task-{id}|true", one.id);
            let path = format!("/task?id={id}");
            (
                path,
                "Save tick",
                "waiting",
                "1".to_owned(),
                "tick",
                vec![row],
            )
        }
        Has::Paste => {
            let lines: Vec<_> = (0..LINES).map(|line| format!("{mark}-{line}")).collect();
            let rows = lines.iter().map(|line| task(line)).collect();
            let path = format!("/board?project={project}");
            let kind = "list of 4 tasks";
            (
                path,
                "Add all tasks",
                "titles",
                lines.join("\n"),
                kind,
                rows,
            )
        }
        Has::Normal | Has::Busy => {
            let path = format!("/new-task?project={project}");
            let rows = vec![task(&mark)];
            (path, "Add task", "title", mark, "task", rows)
        }
    };
    let form = one.opens(&path).await;
    let typed = [
        (field, &*typed),
        ("details", ""),
        ("due", ""),
        ("assignee", "Nobody yet"),
        ("priority", "Normal"),
    ];
    let (status, took) = one.presses(&form, button, &typed, all).await;
    Save {
        round,
        kind,
        person: one.id,
        app: one.has.name(),
        rows,
        status,
        took,
    }
}

fn other_guest<'a>(festival: &'a Festival, person: &str, team: &str) -> &'a str {
    let mut rows = festival.rows("members").filter(|row| {
        text(row, "team") == team && text(row, "role") == "guest" && text(row, "person") != person
    });
    text(rows.next().unwrap(), "person")
}

/// Everybody who works in a team moves the same task from the same state. Only one of them can be the first.
async fn moves(one: &mut Somebody, team: &Team, round: usize, all: &Together) -> Option<Save> {
    if !team.works {
        all.ready.wait().await;
        return None;
    }
    let task = all.festival.hot(&team.id);
    let form = one.opens(&format!("/task?id={task}")).await;
    let (state, words) = STATES[(round + 1) % STATES.len()];
    let typed = [("state", words)];
    let (status, took) = one.presses(&form, "Save state", &typed, all).await;
    Some(Save {
        round,
        kind: "move of the same task",
        person: one.id,
        app: one.has.name(),
        rows: vec![format!("move|{task}|{}|{state}", one.id)],
        status,
        took,
    })
}

/// What is wrong with the rows, after everybody was told what became of their saves.
#[derive(Debug, Default, PartialEq, Eq)]
struct Wrong {
    /// They were told that it is saved, and it isn't.
    lost: Vec<String>,
    /// More of them than there should be.
    twice: Vec<String>,
    /// Nobody typed that.
    unknown: Vec<String>,
}

/// `told`: each row that somebody wanted, and what they were told about it.
fn wrong(told: &[(String, Told)], there: &[String]) -> Wrong {
    let mut wanted: BTreeMap<&str, usize> = BTreeMap::new();
    let mut promised: BTreeMap<&str, usize> = BTreeMap::new();
    for (row, told) in told {
        *wanted.entry(row).or_default() += usize::from(*told != Told::NotSaved);
        *promised.entry(row).or_default() += usize::from(*told == Told::Saved);
    }
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    for row in there {
        *found.entry(row).or_default() += 1;
    }
    let mut wrong = Wrong::default();
    for (row, promised) in promised {
        if found.get(row).copied().unwrap_or(0) < promised {
            wrong.lost.push(row.to_owned());
        }
    }
    for (row, found) in found {
        match wanted.get(row) {
            None => wrong.unknown.push(row.to_owned()),
            Some(wanted) if found > *wanted => wrong.twice.push(row.to_owned()),
            Some(_) => {}
        }
    }
    wrong
}

/// Each row that a save wanted, once. The two presses of a comment are one save, and one yes is enough.
fn wanted(saves: &[Save]) -> Vec<(String, Told)> {
    let mut rows: BTreeMap<(usize, &str), Told> = BTreeMap::new();
    for save in saves {
        for row in &save.rows {
            // A task comes back to the same state only in another round, and a tick of the same task is one record.
            let round = if row.starts_with("tick|") {
                0
            } else {
                save.round
            };
            let told = rows.entry((round, row)).or_insert(Told::NotSaved);
            *told = save.told().max(*told);
        }
    }
    let rows = rows.into_iter();
    rows.map(|((_, row), told)| (row.to_owned(), told))
        .collect()
}

/// Everything that was saved, one text for each row.
fn rows_there(server: &Server, before: &str) -> Vec<String> {
    let said = server.sql(&format!(
        "SELECT concat_ws('|', 'comment', task, author, text) FROM app.comments WHERE text LIKE '{MARK}%' \
         UNION ALL SELECT concat_ws('|', 'task', team, project, created_by, title) FROM app.tasks \
           WHERE title LIKE '{MARK}%' \
         UNION ALL SELECT concat_ws('|', 'move', task, person, \"to\") FROM app.activity \
           WHERE what = 'moved' AND id > {before} \
         UNION ALL SELECT concat_ws('|', 'tick', person, key, value->>'waiting') FROM extras"
    ));
    said.lines().map(str::to_owned).collect()
}

/// Everybody opens the pages of their teams in the app that they have, and what others typed is there too.
async fn finds_it_all(
    mut one: Somebody,
    all: Arc<Together>,
    there: Arc<Vec<String>>,
) -> [usize; 2] {
    let of = |kind: &str, field: usize, is: &str, words: usize| {
        let rows = there.iter().map(|row| row.split('|').collect::<Vec<_>>());
        let rows = rows.filter(|row| row[0] == kind && row[field] == is);
        let mut words: Vec<_> = rows.map(|row| row[words].to_owned()).collect();
        words.sort();
        words
    };
    let typed = |page: &Page, place: &str| {
        let mut words = page.texts(place);
        words.retain(|text| text.starts_with(MARK));
        words.sort();
        words
    };
    for team in all.festival.teams() {
        let (task, project) = (all.festival.hot(team), all.festival.project(team));
        let thread = one.opens(&format!("/task?id={task}")).await;
        let board = one.opens(&format!("/board?project={project}")).await;
        if !one.teams.iter().any(|own| own.id == team) {
            assert_eq!(
                (thread.status, board.status),
                (404, 404),
                "{} {team}",
                one.id
            );
            continue;
        }
        let comments = of("comment", 1, &task.to_string(), 3);
        assert_eq!(
            typed(&thread, "#comments li .prose"),
            comments,
            "{} {team}",
            one.id
        );
        let tasks = of("task", 1, team, 4);
        assert_eq!(typed(&board, ".card h3"), tasks, "{} {team}", one.id);
        let can_paste = board.text().contains("Add all tasks");
        assert_eq!(can_paste, one.has == Has::Paste, "{} {team}", one.id);
    }
    for path in ["/", "/my-tasks", "/projects", "/activity", "/calendar"] {
        // Guests have no tasks. Whoever is only a guest has the wish of the guests.
        let no_page = path == "/my-tasks" && one.has == Has::Waiting;
        let status = if no_page { 403 } else { 200 };
        assert_eq!(one.opens(path).await.status, status, "{} {path}", one.id);
    }
    let waits = one.opens("/waiting").await;
    if one.has == Has::Waiting {
        let titles = all.festival.rows("tasks");
        let titles: BTreeMap<_, _> = titles
            .map(|row| (format!("task-{}", row["id"]), text(row, "title").to_owned()))
            .collect();
        let ticked = of("tick", 1, one.id, 2).into_iter();
        let ticked: BTreeSet<_> = ticked.map(|key| titles[&key].clone()).collect();
        let listed = waits.texts(".row h3");
        assert_eq!(listed.len(), ticked.len(), "{}: {listed:?}", one.id);
        assert_eq!(BTreeSet::from_iter(listed), ticked, "{}", one.id);
    } else {
        assert_eq!(waits.status, 404, "{}", one.id);
    }
    [one.pages, one.waited]
}

/// The page of `busy-people` has the numbers of the database, with the tasks that were added a moment ago.
async fn counts_right(server: &Server, people: &mut [Somebody]) {
    for one in people.iter_mut() {
        let page = one.opens("/people").await;
        if one.has != Has::Busy {
            assert!(!page.text().contains(" open, "), "{}", one.id);
            continue;
        }
        let teams: Vec<_> = one
            .teams
            .iter()
            .map(|team| format!("'{}'", team.id))
            .collect();
        let teams = teams.join(",");
        let rows = server.sql(&format!(
            "SELECT p.name || '|' || count(t.id) || ' open, ' || count(t.id) FILTER (WHERE t.due < to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD')) \
             || ' late' FROM app.people p LEFT JOIN app.tasks t ON t.assignee = p.id AND t.state <> 'done' AND t.team IN ({teams}) \
             WHERE p.id IN (SELECT person FROM app.members WHERE team IN ({teams})) GROUP BY p.id, p.name"
        ));
        let cards = page.texts("ul.people li");
        assert_eq!(cards.len(), rows.lines().count(), "{}", one.id);
        for (name, counts) in rows.lines().map(|row| row.split_once('|').unwrap()) {
            let card = cards.iter().find(|card| card.contains(name)).unwrap();
            assert!(card.contains(&format!(" {counts} ")), "{counts}: {card}");
        }
    }
}

/// One line for each save, one with the rows that the database has, and one for the whole, in the file for the raw output.
/// The last one is printed too.
fn write_down(
    saves: &[Save],
    there: &[String],
    [pages, waited]: [usize; 2],
    [people, versions]: [usize; 2],
    together: usize,
) {
    let mut lines = Vec::new();
    let mut kinds: BTreeMap<&str, Vec<&Save>> = BTreeMap::new();
    for save in saves {
        kinds.entry(save.kind).or_default().push(save);
        lines.push(json!({"round": save.round + 1, "kind": save.kind, "person": save.person, "app": save.app,
            "rows": save.rows, "status": save.status, "at": save.took.at, "ms": save.took.ms}));
    }
    let kinds = kinds.into_iter().map(|(kind, saves)| {
        let mut times: Vec<_> = saves.iter().map(|save| save.took.ms).collect();
        times.sort_unstable();
        let mut answers: BTreeMap<String, usize> = BTreeMap::new();
        for save in &saves {
            *answers.entry(save.status.to_string()).or_default() += 1;
        }
        let summary = json!({"presses": saves.len(), "answers": answers, "ms_median": times[times.len() / 2],
            "ms_longest": times.last()});
        (kind.to_owned(), summary)
    });
    let kinds: serde_json::Map<_, _> = kinds.collect();
    let whole = json!({"people": people, "versions": versions, "rounds": ROUNDS, "most_saves_open_at_once": together, "pages_looked_at": pages, "app_is_starting": waited, "saves": kinds});
    println!("many people: {whole}");
    lines.push(json!({"rows_in_the_database": there}));
    lines.push(whole);
    let lines: Vec<_> = lines.iter().map(Value::to_string).collect();
    fs::write(setting("VX_WISH_RAW"), lines.join("\n") + "\n").unwrap();
}

async fn everybody_comes(festival: &Festival, open: &Open) -> Vec<Somebody> {
    let tasks = festival.rows("tasks");
    let tasks = tasks.map(|row| (text(row, "team").to_owned(), text(row, "title").to_owned()));
    let tasks = Arc::new(tasks.collect::<Vec<_>>());
    let (mut people, mut before) = (Vec::new(), [0; 2]);
    for row in festival.rows("people") {
        let id: &'static str = Box::leak(text(row, "id").to_owned().into_boxed_str());
        let teams = festival.teams_of(id);
        let mut browser = Person::signs_in(id, open.address).await;
        let home = browser.opens_the_app().await;
        let own = teams.iter().map(|team| team.id.clone()).collect();
        people.push(Somebody {
            id,
            browser,
            home,
            has: festival.has(id, &mut before),
            teams,
            not_theirs: NotTheirs {
                own,
                tasks: tasks.clone(),
            },
            pages: 0,
            waited: 0,
        });
    }
    people
}

/// All of them at once. If one of them fails, nobody waits for the others.
async fn together<T: Send + 'static>(
    all: impl Iterator<Item = impl Future<Output = T> + Send + 'static>,
) -> Vec<T> {
    let mut tasks: JoinSet<T> = all.collect();
    let mut done = Vec::new();
    while let Some(one) = tasks.join_next().await {
        done.push(one.unwrap_or_else(|failed| std::panic::resume_unwind(failed.into_panic())));
    }
    done
}

/// Until each of the 16 has said yes to their wish. The others have the normal app.
async fn get_their_wishes(
    people: Vec<Somebody>,
    server: &Server,
    open: &Open,
) -> (Vec<Somebody>, usize) {
    let since = Instant::now();
    let room = Arc::new(Semaphore::new(AT_ONCE));
    let wishes = people
        .into_iter()
        .map(|one| one.gets_their_wish(room.clone()));
    let people = together(wishes).await;
    let versions = open.ledger.versions().await.unwrap();
    assert!(versions.iter().all(|row| row.state == WishState::Accepted));
    let mut authors: Vec<_> = versions.iter().map(|row| row.author.as_str()).collect();
    let mut wanted: Vec<_> = people
        .iter()
        .filter(|one| one.has != Has::Normal)
        .map(|one| one.id)
        .collect();
    authors.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(authors, wanted);
    assert_eq!(not_on_the_main_app(server).lines().count(), wanted.len());
    let took = since.elapsed().as_secs();
    println!("{} versions after {took} s", versions.len());
    (people, versions.len())
}

/// Postgres logs each statement from now on, with the time in milliseconds, its process and the ID of the person. Only here,
/// where all people are invented: our own server never logs that (`infra/images/postgres/postgresql.conf`).
fn logs_statements(server: &Server) {
    for (name, value) in [
        ("log_line_prefix", "%n %p "),
        // Without it, the lines with the parameters are left out.
        ("log_error_verbosity", "default"),
        ("log_parameter_max_length", "64"),
        ("log_min_duration_statement", "0"),
    ] {
        server.sql(&format!("ALTER SYSTEM SET {name} = '{value}'"));
    }
    server.sql("SELECT pg_reload_conf()");
}

/// What Postgres logged while everybody saved. `evidence/team-app-many/waiting.py` reads it.
fn write_statements(server: &Server, file: &str) {
    server.sql("ALTER SYSTEM RESET ALL");
    server.sql("SELECT pg_reload_conf()");
    let name = {
        let all = server.virtax.databases.lock().unwrap();
        all.values().next().unwrap().name.clone()
    };
    let log = Command::new("docker").args(["logs", &name]).output();
    let log = log.unwrap().stderr;
    let said = String::from_utf8_lossy(&log);
    assert!(
        said.contains("pg_advisory_xact_lock"),
        "no save has asked for the lock"
    );
    fs::write(file, log).unwrap();
}

pub async fn save_at_once(server: Arc<Server>, open: Arc<Open>) {
    let festival = Festival::read();
    let mut people = everybody_comes(&festival, &open).await;
    assert_eq!(people.len(), 60);
    if std::env::var_os("VX_WISH_SHORT").is_some() {
        let mut seen = BTreeSet::new();
        people.retain(|one| one.has == Has::Normal || seen.insert(one.has));
    }
    let everybody = people.len();
    let (people, versions) = get_their_wishes(people, &server, &open).await;

    let before = server.sql("SELECT max(id) FROM app.activity");
    let all = Arc::new(Together {
        ready: Barrier::new(people.len()),
        festival,
    });
    let statements = std::env::var("VX_WISH_STATEMENTS").ok();
    if statements.is_some() {
        logs_statements(&server);
    }
    // What was saved before doesn't count.
    let _ = server.line.most_saves_at_once();
    let done = together(people.into_iter().map(|one| saves(one, all.clone()))).await;
    let open_together = server.line.most_saves_at_once();
    if let Some(file) = &statements {
        write_statements(&server, file);
    }
    let (mut people, done): (Vec<_>, Vec<_>) = done.into_iter().unzip();
    let done: Vec<Save> = done.into_iter().flatten().collect();

    let there = rows_there(&server, &before);
    let wrong = wrong(&wanted(&done), &there);
    counts_right(&server, &mut people).await;
    let there = Arc::new(there);
    let looks = people
        .into_iter()
        .map(|one| finds_it_all(one, all.clone(), there.clone()));
    let looked = together(looks).await;
    let looked = [0, 1].map(|which| looked.iter().map(|one| one[which]).sum());
    write_down(&done, &there, looked, [everybody, versions], open_together);
    assert_eq!(wrong, Wrong::default());
    only_the_first_moves_it(&done);
    let others: Vec<_> = done
        .iter()
        .filter(|save| save.status != 200 && save.status != 409)
        .collect();
    assert!(
        others.is_empty(),
        "{} presses got an error: {:?}",
        others.len(),
        others.first()
    );
    assert!(
        open_together >= OPEN_TOGETHER,
        "only {open_together} saves were open at the same time"
    );
}

fn only_the_first_moves_it(saves: &[Save]) {
    let mut first: BTreeMap<(usize, &str), usize> = BTreeMap::new();
    for save in saves.iter().filter(|save| save.kind.starts_with("move")) {
        let task = save.rows[0].split('|').nth(1).unwrap();
        *first.entry((save.round, task)).or_default() += usize::from(save.told() == Told::Saved);
    }
    assert_eq!(first.len(), ROUNDS * 4);
    assert!(first.values().all(|first| *first == 1), "{first:?}");
}

#[test]
fn a_lost_a_double_and_an_unknown_row_are_noticed() {
    let row = |name: &str| name.to_owned();
    let told = [
        (row("a"), Told::Saved),
        (row("b"), Told::Saved),
        (row("c"), Told::Nothing),
        (row("e"), Told::NotSaved),
    ];
    let is = |there: &[&str]| {
        wrong(
            &told,
            &there.iter().map(|name| row(name)).collect::<Vec<_>>(),
        )
    };
    assert_eq!(is(&["a", "b"]), Wrong::default());
    // Nobody was told that c is saved, and it may be there all the same. But only once.
    assert_eq!(is(&["a", "b", "c"]), Wrong::default());
    assert_eq!(is(&["b"]).lost, ["a"]);
    assert_eq!(is(&["a", "b", "b"]).twice, ["b"]);
    assert_eq!(is(&["a", "b", "c", "c"]).twice, ["c"]);
    assert_eq!(is(&["a", "b", "d"]).unknown, ["d"]);
    // They were told that somebody else was faster.
    assert_eq!(is(&["a", "b", "e"]).twice, ["e"]);
}

#[test]
fn a_row_of_another_team_on_a_page_is_noticed() {
    let tasks = [("site", "Hang the lamps"), ("press", "Print the map")];
    let tasks = tasks.map(|(team, title)| (team.to_owned(), title.to_owned()));
    let who = NotTheirs {
        own: BTreeSet::from(["site".to_owned()]),
        tasks: Arc::new(tasks.to_vec()),
    };
    assert_eq!(who.on("Board Hang the lamps vx-site-r0-ravi"), [""; 0]);
    assert_eq!(who.on("Print the map"), ["Print the map"]);
    assert_eq!(who.on("said: vx-press-r0-vera."), ["vx-press-r0-vera."]);
}

/// One person's page and the frame in it, as the router answers: the code works once, and then the app still starts once.
async fn starts_once(server: TcpListener) {
    let (mut code_is_used, mut has_started) = (false, false);
    let port = server.local_addr().unwrap().port();
    loop {
        let (mut browser, _) = server.accept().await.unwrap();
        let mut request = String::new();
        let mut part = [0; 4096];
        let is_whole = |request: &str| {
            let (head, body) = request.split_once("\r\n\r\n")?;
            let mut lines = head.lines();
            let long = lines.find_map(|line| line.strip_prefix("Content-Length: "))?;
            Some(body.len() >= long.parse().unwrap())
        };
        while is_whole(&request) != Some(true) {
            let read = browser.read(&mut part).await.unwrap();
            request.push_str(std::str::from_utf8(&part[..read]).unwrap());
        }
        let is_known = request.contains("view=known");
        let answer = if request.contains("Host: app.") {
            format!(
                "200 OK\r\n\r\n<form method=\"post\" action=\"/\"><button value=\"ravi\">Ravi</button></form>\
                 <iframe src=\"http://view.localhost:{port}/_enter?code=1\"></iframe>"
            )
        } else if request.starts_with("GET /_enter") && !code_is_used {
            code_is_used = true;
            "303 See Other\r\nLocation: /\r\nSet-Cookie: view=known\r\n\r\n".to_owned()
        } else if !request.starts_with("GET / ") || !is_known {
            "403 Forbidden\r\n\r\n<h1>This page is not open here</h1>".to_owned()
        } else if !has_started {
            has_started = true;
            "503 Service Unavailable\r\n\r\n<h1>The app is starting</h1>".to_owned()
        } else {
            "200 OK\r\n\r\n<h1>Good morning</h1>".to_owned()
        };
        let answer = format!("HTTP/1.1 {answer}");
        browser.write_all(answer.as_bytes()).await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_comes_while_the_app_starts_uses_the_code_of_the_frame_once() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    tokio::spawn(starts_once(server));
    let mut browser = Person::signs_in("ravi", address).await;
    let ours = browser.opens_ours().await;
    let mut ravi = Somebody {
        id: "ravi",
        home: ours.clone(),
        browser,
        has: Has::Normal,
        teams: Vec::new(),
        not_theirs: NotTheirs {
            own: BTreeSet::new(),
            tasks: Arc::default(),
        },
        pages: 0,
        waited: 0,
    };
    let app = ravi.looks_into(&ours).await;
    assert_eq!(
        (app.status, app.heading()),
        (200, "Good morning".to_owned())
    );
    assert_eq!((ravi.pages, ravi.waited), (1, 1));
}
