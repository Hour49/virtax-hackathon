//! Golden path 2 on the team app: its owner begins release 2, whose contract calls the `assignee` of a task `owner`.
//! One wish still works there and comes along. Another one reads the old name. With the stored answer of the AI to that it
//! is built again, and so is a third one, which adds many tasks at once. Without an answer the person stays on the old version,
//! which goes on in contract 1 on the new tables.
//! `whole-wish.sh package-update` starts both.

use crate::person::{Page, Person, words_of};
use crate::second_app::{
    AUTHOR, ELSEWHERE, OTHERS, PAGE, WISH, adds_for_emeka, has_on_their_page, is_fine, waits_for,
};
use crate::stage::{Open, Server};
use crate::{READY, asked, not_on_the_main_app, sends_the_wish};
use control::updates::Standing;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, process};
use tokio::time::sleep;
use yours_core::formats::Route;
use yours_core::ids::VersionId;
use yours_core::ports::kept_pages::{Differs, KeptPage, PagePair, SideBySide};
use yours_testkit::build::{person, release};
use yours_updates::run::{How, OwnerSays, Question};

/// The wish `busy-people` of `evidence/team-app-wishes`, by an admin of the same team.
const COUNTS: &str = "On the People page, show me next to each person how many open tasks they have and how many of \
                      those are late, like \"3 open, 1 late\". Whoever has the most open tasks comes first, and people \
                      with the same number go by name.";
const ADMIN: &str = "gustav-brandt-olsen";
/// The wish `paste-a-list`, by a member of the same team. Its code gives a new task no `assignee`, so release 2 needs
/// another one, and the AI has given that too. Only in the update where the AI answers.
const PASTES: &str = "On the board of a project, let me add many tasks at once: I paste a list, and every line becomes a \
                      task in To do.";
const MEMBER: &str = "joana-vidreiro";
/// Only release 2 has this page.
const NEW_PAGE: &str = "This week";
const OWNER: &str = "ilse-marrow";
const LONGEST: Duration = Duration::from_secs(900);
/// One person may make 50 tasks a day, and some come before and after.
const MOST_SAVES: usize = 40;

/// What becomes of `COUNTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    BuiltAgain,
    OnTheOldVersion,
}

/// All tasks as contract 1 calls their fields. `whose`: the name of the column now.
fn tasks(server: &Server, whose: &str) -> String {
    server.sql(&format!(
        "SELECT string_agg(concat_ws('|', id, team, project, title, details, state, priority, coalesce(\"{whose}\", '-'), \
         coalesce(due, '-'), created_by, created_at), E'\\n' ORDER BY id) FROM app.tasks"
    ))
}

async fn makes_it_theirs(person: &mut Person, words: &str) {
    is_fine(&person.opens_the_app().await);
    let page = sends_the_wish(person, words, &mut []).await;
    assert_eq!(page.heading(), READY, "{}", page.text());
    let trial = person.follows(&page, "Try it").await;
    let question = person.follows(&trial, "Yes, keep it").await;
    let done = person.presses(&question, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now", "{}", done.text());
}

/// A list with an empty line in it, as a browser sends it. Each line is there once, and nobody has it to do.
async fn pastes(server: &Server, member: &mut Person, whose: &str, lines: [&str; 3]) {
    let app = member.opens_the_app().await;
    let board = member.opens(&app, "/board?project=4").await;
    let [first, second, third] = lines;
    let list = format!("{first}\r\n{second}\r\n\r\n{third}\r\n");
    let board = member
        .presses(&board, "Add all tasks", &[("titles", &list)])
        .await;
    is_fine(&board);
    for line in lines {
        assert!(board.has_link(line), "{}", board.text());
        let rows = server.sql(&format!(
            "SELECT count(*), max(state), max(created_by), count(\"{whose}\") FROM app.tasks WHERE title = '{line}'"
        ));
        assert_eq!(rows, format!("1|todo|{MEMBER}|0"), "{line}");
    }
}

/// The version that each of them has, by the words of the wish.
async fn version_of(open: &Open, person: &str) -> VersionId {
    let rows = open.ledger.versions().await.unwrap();
    let mut theirs = rows.into_iter().filter(|row| row.author.as_str() == person);
    theirs.next().unwrap().id
}

/// "3 open, 1 late" beside this name on the page People.
async fn count_of(admin: &mut Person, app: &Page, name: &str) -> u32 {
    let page = admin.follows(app, "People").await;
    is_fine(&page);
    let text = page.text();
    let after = text.split_once(name).unwrap_or_else(|| panic!("{text}")).1;
    let open = after
        .split_once(" open, ")
        .unwrap_or_else(|| panic!("{text}"))
        .0;
    open.rsplit(' ').next().unwrap().parse().unwrap()
}

/// What the owner says about somebody's version, and what they saw when they said it.
struct Answer {
    whose: &'static str,
    is_fine: bool,
    /// All that differs in the words of the two pages: what the new one says, and what stood there before.
    differs: &'static [(&'static str, &'static str)],
    /// Nobody saw these, and the owner knows it.
    left_out: &'static [&'static str],
}

/// An agent chose them after it had looked at the pages of run 4, and wrote them down with their reasons in
/// `evidence/team-app-update/README.md` before the run that gives them.
const ANSWERS: [Answer; 2] = [
    Answer {
        whose: AUTHOR,
        is_fine: true,
        differs: &[NEW_IN_THE_MENU],
        // Release 1 has no such page.
        left_out: &[
            "journey day-of-hugo-nightingale-roux, step 10, on /this-week",
            "journey day-of-ravi-menonte, step 10, on /this-week",
            "journey day-of-tamar-eliasvili, step 10, on /this-week",
        ],
    },
    // This version can do less than before: 20 lines at a time, not 200.
    Answer {
        whose: MEMBER,
        is_fine: true,
        differs: &[
            NEW_IN_THE_MENU,
            ("Paste a list of at most 20 lines.", "Paste a list."),
        ],
        left_out: &[
            "journey day-of-joana-vidreiro, step 10, on /board",
            "journey day-of-nadia-fenwick, step 3, on /board",
            "journey day-of-nadia-fenwick, step 10, on /board",
        ],
    },
];
const NEW_IN_THE_MENU: (&str, &str) = ("Home This week ", "Home ");

impl Answer {
    /// `Err`: these are other pages than those that the answer is about, so it doesn't count.
    fn is_about(&self, shown: &Differs) -> Result<(), String> {
        if shown.left_out != self.left_out {
            return Err(format!("left out: {:?}", shown.left_out));
        }
        for PagePair {
            place, old, new, ..
        } in &shown.pairs
        {
            let (old, mut new) = (words_of(&old.html), words_of(&new.html));
            for (now, before) in self.differs {
                if !new.contains(now) {
                    return Err(format!("{place}: no \"{now}\" in {new}"));
                }
                new = new.replacen(now, before, 1);
            }
            if new != old {
                return Err(format!("{place}:\n{old}\n\nand now\n\n{new}"));
            }
        }
        Ok(())
    }
}

fn kept_pages() -> PathBuf {
    let profile = env::var_os("VX_WISH_PROFILE").unwrap();
    Path::new(&profile).with_file_name("ledger.sqlite.pages")
}

/// The two pages of each question go into the folder that VX_WISH_PAGES names.
fn keeps_the_pages() {
    if let Some(folder) = env::var_os("VX_WISH_PAGES") {
        copies(&kept_pages(), Path::new(&folder));
    }
}

fn pages_of(version: &VersionId) -> Differs {
    let updates = fs::read_dir(kept_pages()).unwrap();
    let files = updates.map(|update| update.unwrap().path().join(format!("{version}.json")));
    let file = files.into_iter().find(|file| file.exists()).unwrap();
    let shown: SideBySide = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    shown.differs
}

#[test]
fn an_answer_is_only_about_the_pages_that_somebody_saw() {
    let page = |words: &str| KeptPage {
        address: Route::new("/waiting").unwrap(),
        html: format!("<p>{words}</p>"),
        styles: BTreeMap::new(),
    };
    let [answer, _] = ANSWERS;
    let shown = |old, new, left_out: &[&str]| Differs {
        pairs: vec![PagePair {
            place: "journey check, step 10".to_owned(),
            old: page(old),
            new: page(new),
            in_pieces: false,
        }],
        left_out: left_out.iter().map(|&one| one.to_owned()).collect(),
        in_pieces: false,
    };
    let (old, new) = ("Home Projects", "Home This week Projects");
    assert_eq!(answer.is_about(&shown(old, new, answer.left_out)), Ok(()));
    for (new, left_out) in [
        (old, answer.left_out),
        ("Home This week Project", answer.left_out),
        (new, &answer.left_out[1..]),
    ] {
        assert!(
            answer.is_about(&shown(old, new, left_out)).is_err(),
            "{new}"
        );
    }
}

/// With all folders in it.
fn copies(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copies(&from, &to);
        } else {
            fs::copy(from, to).unwrap();
        }
    }
}

/// A run ended because this copied only files, and each update has a folder of its own.
#[test]
fn the_pages_of_an_update_are_copied_with_their_folder() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pages-{}", process::id()));
    let (from, to) = (place.join("from"), place.join("to"));
    fs::create_dir_all(from.join("update-1")).unwrap();
    fs::write(from.join("update-1/version-1.json"), "both").unwrap();
    copies(&from, &to);
    assert_eq!(
        fs::read(to.join("update-1/version-1.json")).unwrap(),
        b"both"
    );
    fs::remove_dir_all(place).unwrap();
}

async fn says_what_is_written_down(open: &Open, crew: &Crew, question: &Question) {
    keeps_the_pages();
    let mut all = crew.before.iter();
    let whose = all.find(|(_, version)| **version == question.version);
    let (whose, _) = whose.unwrap_or_else(|| panic!("nobody has it: {question:?}"));
    let answer = ANSWERS.iter().find(|answer| answer.whose == *whose);
    let counts = answer
        .ok_or_else(|| "no answer is written down".to_owned())
        .and_then(|answer| {
            let is_about = answer.is_about(&pages_of(&question.version));
            is_about.map(|()| answer)
        });
    let Answer {
        is_fine, left_out, ..
    } = match counts {
        Ok(answer) => answer,
        Err(why) => {
            says_what_became_of_them(open).await;
            panic!("the owner has no answer about the version of {whose}: {why}");
        }
    };
    println!("the owner is asked about the version of {whose}, and says {is_fine}");
    let says = OwnerSays {
        version: question.version.clone(),
        build: question.build.clone(),
        by: person(OWNER),
        is_fine: *is_fine,
        // As on the page: where something was left out, there is no other yes.
        also_unseen: *is_fine && !left_out.is_empty(),
    };
    open.update
        .as_ref()
        .unwrap()
        .owner_says(&says)
        .await
        .unwrap();
}

/// Until the update is over. Emeka adds a task now and then, and each one that the app took has to be there at the end.
async fn goes_on(open: &Open, crew: &mut Crew) -> Vec<String> {
    let (since, mut last, mut saved) = (Instant::now(), None, Vec::new());
    loop {
        let standing = open.update.as_ref().unwrap().standing();
        if last.as_ref() != Some(&standing) {
            println!("{:>6} ms  {standing:?}", since.elapsed().as_millis());
        }
        match &standing {
            Standing::Over { how, .. } => {
                assert_eq!(*how, How::Switched);
                return saved;
            }
            Standing::WaitsForOwner { questions } => {
                for question in questions {
                    says_what_is_written_down(open, crew, question).await;
                }
            }
            Standing::Nothing | Standing::Works | Standing::TriesAgain { .. } => {}
        }
        assert!(since.elapsed() < LONGEST, "not over in time: {standing:?}");
        last = Some(standing);
        if saved.len() < MOST_SAVES {
            let title = format!("Lamp {} of the update", saved.len());
            adds_for_emeka(&mut crew.emeka, &title).await;
            saved.push(title);
        }
        sleep(Duration::from_secs(2)).await;
    }
}

/// Also on the old version, which asks in contract 1, on tables that have contract 2 now.
async fn the_numbers_go_on(
    server: &Server,
    admin: &mut Person,
    other: &mut Person,
    (ends, many): (Ends, u32),
) {
    let theirs = admin.opens_the_app().await;
    let is_new = theirs.has_link(NEW_PAGE);
    assert_eq!(is_new, ends == Ends::BuiltAgain, "{}", theirs.text());
    assert_eq!(count_of(admin, &theirs, "Emeka Strand").await, many);
    // Both contracts are about the same rows: what an old version saves is there for everybody.
    adds_for_emeka(admin, "Take the lamps down").await;
    let whose = server.sql("SELECT owner FROM app.tasks WHERE title = 'Take the lamps down'");
    assert_eq!(whose, ELSEWHERE);
    let home = other.opens_the_app().await;
    let board = other.opens(&home, "/board?project=4").await;
    assert!(board.has_link("Take the lamps down"), "{}", board.text());
    assert_eq!(count_of(admin, &theirs, "Emeka Strand").await, many + 1);
}

/// What the ledger says about each wish, for whoever reads a red run.
async fn says_what_became_of_them(open: &Open) {
    for row in open.ledger.updates().await.unwrap() {
        println!("the update: {:?}, {:?}", row.state, row.why_stopped);
        for (wish, tested) in &row.versions {
            println!("{wish}: {}", serde_json::to_string(tested).unwrap());
        }
    }
}

pub async fn builds_a_wish_again(server: Arc<Server>, open: Arc<Open>) {
    carries_a_wish_over(&server, &open, Ends::BuiltAgain).await;
}

pub async fn keeps_an_old_version(server: Arc<Server>, open: Arc<Open>) {
    carries_a_wish_over(&server, &open, Ends::OnTheOldVersion).await;
}

/// Everybody of this run, and the versions that they had before the update.
struct Crew {
    author: Person,
    admin: Person,
    /// Only where the AI answers.
    member: Option<Person>,
    emeka: Person,
    other: Person,
    before: BTreeMap<&'static str, VersionId>,
}

impl Crew {
    async fn with_their_wishes(server: &Server, open: &Open, ends: Ends) -> Self {
        let mut crew = Self {
            author: Person::signs_in(AUTHOR, open.address).await,
            admin: Person::signs_in(ADMIN, open.address).await,
            member: match ends {
                Ends::BuiltAgain => Some(Person::signs_in(MEMBER, open.address).await),
                Ends::OnTheOldVersion => None,
            },
            emeka: Person::signs_in(ELSEWHERE, open.address).await,
            other: Person::signs_in(OTHERS[1], open.address).await,
            before: BTreeMap::new(),
        };
        makes_it_theirs(&mut crew.author, WISH).await;
        makes_it_theirs(&mut crew.admin, COUNTS).await;
        let mut have_one = vec![AUTHOR, ADMIN];
        if let Some(member) = &mut crew.member {
            makes_it_theirs(member, PASTES).await;
            let lines = ["Coil the ropes", "Paint the bollards", "Sweep the quay"];
            pastes(server, member, "assignee", lines).await;
            have_one.push(MEMBER);
        }
        for who in have_one {
            crew.before.insert(who, version_of(open, who).await);
        }
        crew
    }

    /// How many open tasks Emeka has then, as the admin's version counts them.
    async fn work_on_release_1(&mut self) -> u32 {
        let theirs = self.author.opens_the_app().await;
        waits_for(
            &mut self.author,
            &theirs,
            &mut self.emeka,
            "Count the lamps",
        )
        .await;
        let all = [
            &mut self.author,
            &mut self.admin,
            &mut self.emeka,
            &mut self.other,
        ];
        for who in all.into_iter().chain(&mut self.member) {
            let home = who.opens_the_app().await;
            is_fine(&home);
            assert!(!home.has_link(NEW_PAGE), "{}", home.text());
        }
        let theirs = self.admin.opens_the_app().await;
        count_of(&mut self.admin, &theirs, "Emeka Strand").await
    }

    /// `many`: as `work_on_release_1`, with what was saved since.
    async fn work_on_release_2(&mut self, server: &Server, ends: Ends, many: u32) {
        // Whoever asked for nothing has release 2.
        for who in [&mut self.emeka, &mut self.other] {
            let home = who.opens_the_app().await;
            is_fine(&who.follows(&home, NEW_PAGE).await);
            assert!(!home.has_link(PAGE), "{}", home.text());
        }
        // The tick came along, on release 2, with what was ticked before.
        let theirs = self.author.opens_the_app().await;
        is_fine(&self.author.follows(&theirs, NEW_PAGE).await);
        has_on_their_page(&mut self.author, &theirs, "Count the lamps").await;
        waits_for(&mut self.author, &theirs, &mut self.emeka, "Hang the lamps").await;
        the_numbers_go_on(server, &mut self.admin, &mut self.other, (ends, many + 1)).await;
        if let Some(member) = &mut self.member {
            let theirs = member.opens_the_app().await;
            is_fine(&member.follows(&theirs, NEW_PAGE).await);
            let lines = ["Fold the flags", "Count the cones", "Lock the gate"];
            pastes(server, member, "owner", lines).await;
        }
    }

    /// Everybody with a wish has a version, and nobody else. Only the admin can still have the one from before.
    fn have_their_versions(&self, server: &Server, ends: Ends) {
        let rows = not_on_the_main_app(server);
        let rows = rows.lines().map(|row| row.split(' ').collect::<Vec<_>>());
        let rows: BTreeMap<_, _> = rows.map(|row| (row[0], (row[1], row[2]))).collect();
        assert!(rows.keys().eq(self.before.keys()), "{rows:?}");
        for (who, (version, trial)) in rows {
            assert_eq!(trial, "-", "{who}");
            let is_old = version == self.before[who].as_str();
            let stays = who == ADMIN && ends == Ends::OnTheOldVersion;
            assert_eq!(is_old, stays, "{who}");
        }
    }
}

/// Every row from before is as it was, and every save of these minutes is there once.
fn nothing_is_lost(server: &Server, before: &str, saved: &[String]) {
    assert_eq!(server.sql("SELECT release FROM release"), "release-2");
    let now = tasks(server, "owner");
    let new = now
        .strip_prefix(before)
        .unwrap_or_else(|| panic!("{before}\n\nand now\n\n{now}"));
    let column = |number| {
        let rows = new.lines();
        rows.filter_map(move |row| row.split('|').nth(number))
    };
    assert_eq!(column(3).collect::<Vec<_>>(), saved);
    // Under the old name and under the new one, a task is of the person who was chosen.
    assert!(column(7).all(|whose| whose == ELSEWHERE), "{new}");
}

async fn carries_a_wish_over(server: &Server, open: &Open, ends: Ends) {
    let mut crew = Crew::with_their_wishes(server, open, ends).await;
    let many = crew.work_on_release_1().await;
    let rows = tasks(server, "assignee");

    let update = open.update.as_ref().unwrap();
    update.begin(&release("release-2")).await.unwrap();
    let saved = goes_on(open, &mut crew).await;
    says_what_became_of_them(open).await;
    println!("{} tasks were added while it ran", saved.len());
    println!("the stored answers were asked: {:?}", asked(server));

    nothing_is_lost(server, &rows, &saved);
    let saved = u32::try_from(saved.len()).unwrap();
    crew.work_on_release_2(server, ends, many + saved).await;
    crew.have_their_versions(server, ends);
}
