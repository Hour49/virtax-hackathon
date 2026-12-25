//! Three wishes about the first page. Git can carry two of them over to release 2, and one of these asks the
//! owner. The third is about a line that release 2 changes too. And a wish that is built on another wish.

use crate::apps::source;
use control::wiring::live::Live;
use control::wiring::system::SystemClock;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use yours_checks::run::Runner;
use yours_core::files::changed_by;
use yours_core::formats::change::{Block, Change, FilePath, SourceFile};
use yours_core::formats::check::SavedCheck;
use yours_core::ids::{BuildHash, Hash, MachineId, PointId, TestWorldId};
use yours_core::ports::fleet::{Fleet, NewBuild, TestWorld};
use yours_core::ports::guest::Page;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::ports::versions::{Checks, Observation};
use yours_core::serves::World;
use yours_core::text::{Few, Text};
use yours_core::version::{BuiltOn, VersionRecord};
use yours_testkit::answers::FakeApp;
use yours_testkit::build::{built, family, person, release, version, wish};
use yours_wishes::change::{apply, parse};

/// `ALL` and `ASKS_TOO` change it.
const PAGE: &str = "pages/home.php";

pub struct Wish {
    pub id: &'static str,
    pub who: &'static str,
    /// What the page of the app says, and what it says with the wish.
    pub in_place_of: &'static str,
    pub says: &'static str,
}

pub const FITS: Wish = Wish {
    id: "heading",
    who: "pupil-1",
    in_place_of: "Everything in one place.",
    says: "One step at a time.",
};
pub const FITS_NOT: Wish = Wish {
    id: "order",
    who: "pupil-2",
    in_place_of: "in deadline order.",
    says: "in deadline order, so the next one comes first.",
};

/// Nobody has recorded what its script does, so the owner decides.
pub const ASKS: Wish = Wish {
    id: "title",
    who: "pupil-4",
    in_place_of: "YOUR NEXT STEP</p>'",
    says: "START HERE</p><script>document.title = \"Start here\";</script>'",
};
/// Only in a filmed run: a second question, because after the first yes the update asks nobody for a moment.
pub const ASKS_TOO: Wish = Wish {
    id: "clock",
    who: "pupil-5",
    in_place_of: "School time: '",
    says: "The time at school</p><script>document.title = \"Clock\";</script><p class=\"muted\">'",
};
/// Built on `BELOW`, and not in a filmed run. It changes a file that `BELOW` leaves alone. If both changed one file, that
/// file would bring the lines of `BELOW` along, and nobody would see that the rest of `BELOW` is missing. Only on the
/// first page: with a line on a page that is new in release 2, the comparison could ask the owner a second question.
pub const ON_TOP: Wish = Wish {
    id: "last-line",
    who: "pupil-6",
    in_place_of: "$content . '</main>'",
    says: "$content . ($current === 'home' ? '<p>One thing after the other.</p>' : '') . '</main>'",
};
const PAGE_OF_ON_TOP: &str = "lib/html.php";
/// The AI wrote it (`evidence/fourth-wish`), and git can carry it over. Nobody uses it without `ON_TOP`.
const BELOW: &str = "handed-in";
/// Only on the first page of a pupil.
pub const BELOW_SAYS: &str = "Tasks handed in";
pub const ALL: [&Wish; 3] = [&FITS, &FITS_NOT, &ASKS];
const FILMED: [&Wish; 4] = [&FITS, &FITS_NOT, &ASKS, &ASKS_TOO];

impl Wish {
    /// The part of `says` that a person reads.
    pub fn reads(&self) -> &'static str {
        let first = self.says.split("</p>").next().unwrap();
        first.rsplit('>').next().unwrap()
    }

    /// The change as the wish builder would store it, and the page that it makes. A block finds whole lines.
    fn made(&self, page: &SourceFile) -> (Change, SourceFile) {
        let old = str::from_utf8(&page.content).unwrap();
        let mut lines = old.split_inclusive('\n');
        let line = lines.find(|line| line.contains(self.in_place_of)).unwrap();
        let with_wish = line.replacen(self.in_place_of, self.says, 1);
        let made = SourceFile {
            path: page.path.clone(),
            content: old.replacen(line, &with_wish, 1).into_bytes(),
        };
        let block = Block::Edit {
            file: page.path.clone(),
            find: Text::new(line).unwrap(),
            replace: with_wish,
        };
        (Few::new(vec![block]).unwrap(), made)
    }

    /// Its words are on the first page.
    fn check(&self) -> SavedCheck {
        serde_json::from_value(json!({
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-6", "steps": [
                { "open": "/" },
                { "expect_status": 200 },
                { "expect_text": { "target": { "page": true }, "contains": self.reads() } },
            ] }],
        }))
        .unwrap()
    }
}

/// The check runner of the product, on this answer of the app in place of a machine. The checks here open no other page.
pub async fn check_passes(one: &Wish, answer: &str) -> bool {
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let body = body.as_bytes().to_vec();
    let app = FakeApp::new(move |_| {
        Ok(Observation {
            page: Page {
                status,
                headers: vec![(
                    "content-type".to_owned(),
                    "text/html; charset=utf-8".to_owned(),
                )],
                body: body.clone(),
            },
            operations: Vec::new(),
            form_id: None,
        })
    });
    let world = TestWorld {
        id: TestWorldId::new("release-1").unwrap(),
        app: MachineId::new("app").unwrap(),
        database: MachineId::new("database").unwrap(),
        beside: None,
    };
    let (check, family) = (one.check(), family(one.id));
    let runner = Runner::new(Arc::new(app)).unwrap();
    let run = runner.run(check.to_run(), Some(&family), &world).await;
    run.unwrap().passed(check.to_run())
}

/// No update can carry over a wish with words where no check looks, and its user would just get the main app.
#[tokio::test]
async fn a_check_does_not_see_the_foot_of_a_page() {
    let page = |main: &str, foot: &str| {
        format!("HTTP/1.1 200 OK\r\n\r\n<main>{main}</main><footer>{foot}</footer>")
    };
    let says = ON_TOP.reads();
    assert!(check_passes(&ON_TOP, &page(says, "")).await);
    assert!(!check_passes(&ON_TOP, &page("", says)).await);
}

/// A file of release 1.
fn page_of_the_app(path: &str) -> SourceFile {
    let path = FilePath::new(path).unwrap();
    let content = source("class-app").remove(&path).unwrap();
    SourceFile { path, content }
}

/// An update makes each page again from the change that is stored, and asks no machine of a wish. So a change that does
/// not make its page would leave the wish behind.
#[test]
fn each_change_makes_its_page() {
    let of_the_first_page = FILMED.map(|one| (one, PAGE));
    for (one, page) in of_the_first_page
        .into_iter()
        .chain([(&ON_TOP, PAGE_OF_ON_TOP)])
    {
        let page = page_of_the_app(page);
        let (change, with_wish) = one.made(&page);
        assert_ne!(with_wish, page, "{}", one.id);
        let built = [(page.path.clone(), Hash::of(&with_wish.content))].into();
        let again = changed_by(std::slice::from_ref(&page), &change, &built);
        assert_eq!(again, Ok(vec![with_wish]), "{}", one.id);
    }
}

/// All that somebody uses in this run. `control` must not run meanwhile.
pub async fn puts_all_in(live: &Live, is_filmed: bool) -> Vec<&'static Wish> {
    if is_filmed {
        puts_in(live, &FILMED).await;
        return FILMED.to_vec();
    }
    puts_in(live, &ALL).await;
    puts_one_on_another(live).await;
    ALL.into_iter().chain([&ON_TOP]).collect()
}

/// As the wish builder leaves them, and the person has said yes.
async fn puts_in(live: &Live, wishes: &[&Wish]) {
    let base = live.ledger.base(&release("release-1")).await;
    let base = base.unwrap().unwrap().point;
    let page = page_of_the_app(PAGE);
    for one in wishes {
        let (change, with_wish) = one.made(&page);
        let mut row = built(one.id);
        row.author = person(one.who);
        let build = row.build.as_mut().unwrap();
        build.files = [(page.path.clone(), Hash::of(&with_wish.content))].into();
        build.change = change;
        build.check = one.check();
        let new = NewBuild {
            version: version(one.id),
            parent: base.clone(),
            files: vec![with_wish],
        };
        build.clean_point = live.fleet.publish(&new).await.unwrap();
        live.ledger.save_version(&row).await.unwrap();
        uses(live, one).await;
    }
}

async fn uses(live: &Live, one: &Wish) {
    let (who, change) = (person(one.who), AccessChange::MoveTo(wish(one.id)));
    let now = SystemClock.now();
    let moved = live.store.change_access(&World::Live, &who, &change, now);
    moved.await.unwrap();
}

/// `BELOW`, and `ON_TOP` built on it, in the same way.
async fn puts_one_on_another(live: &Live) {
    let base = live.ledger.base(&release("release-1")).await;
    let base = base.unwrap().unwrap().point;
    let folder = "../../evidence/fourth-wish/run/wish-11/build-1";
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let read = |name| std::fs::read_to_string(folder.join(name)).unwrap();

    let app = source("class-app").into_iter();
    let app: Vec<_> = app
        .map(|(path, content)| SourceFile { path, content })
        .collect();
    let change = parse(&read("change.txt")).unwrap();
    let mut files = apply(&app, change.as_slice()).unwrap();
    let check = serde_json::from_str(&read("check.json")).unwrap();
    let on = BuiltOn::Release(release("release-1"));
    let mut below = built(BELOW);
    let on = is_built(&mut below, &on, (change, &files, check));
    publishes(live, below, (&base, files.clone())).await;

    let (change, with_wish) = ON_TOP.made(&page_of_the_app(PAGE_OF_ON_TOP));
    let its = std::slice::from_ref(&with_wish);
    let mut on_top = built(ON_TOP.id);
    on_top.parent = wish(BELOW);
    is_built(&mut on_top, &on, (change, its, ON_TOP.check()));
    // Its row has only its own file, and its machine has those of both.
    files.push(with_wish);
    publishes(live, on_top, (&base, files)).await;
    uses(live, &ON_TOP).await;
}

/// The answer is what a wish on top of this one is built on. An update compares these hashes.
fn is_built(
    row: &mut VersionRecord,
    on: &BuiltOn,
    (change, files, check): (Change, &[SourceFile], SavedCheck),
) -> BuiltOn {
    let build = row.build.as_mut().unwrap();
    let files = files.iter();
    build.files = files
        .map(|file| (file.path.clone(), Hash::of(&file.content)))
        .collect();
    build.hash = BuildHash::of(on, &build.files, &check).unwrap();
    (build.change, build.check) = (change, check);
    BuiltOn::Version(build.hash.clone())
}

async fn publishes(
    live: &Live,
    mut row: VersionRecord,
    (base, files): (&PointId, Vec<SourceFile>),
) {
    row.author = person(ON_TOP.who);
    let new = NewBuild {
        version: row.id.clone(),
        parent: base.clone(),
        files,
    };
    let point = live.fleet.publish(&new).await.unwrap();
    row.build.as_mut().unwrap().clean_point = point;
    live.ledger.save_version(&row).await.unwrap();
}
