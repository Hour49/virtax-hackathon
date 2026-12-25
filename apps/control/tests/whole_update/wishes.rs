//! Three wishes about the first page. Git can carry two of them over to release 2, and one of these asks the
//! owner. The third is about a line that release 2 changes too.

use crate::apps::source;
use control::wiring::live::Live;
use control::wiring::system::SystemClock;
use serde_json::json;
use yours_core::files::changed_by;
use yours_core::formats::change::{Block, Change, FilePath, SourceFile};
use yours_core::ids::Hash;
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_core::text::{Few, Text};
use yours_testkit::build::{built, person, release, version, wish};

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
pub const ALL: [&Wish; 3] = [&FITS, &FITS_NOT, &ASKS];
const FILMED: [&Wish; 4] = [&FITS, &FITS_NOT, &ASKS, &ASKS_TOO];

pub fn of_a_run(is_filmed: bool) -> &'static [&'static Wish] {
    if is_filmed { &FILMED } else { &ALL }
}

impl Wish {
    /// The part of `says` that a person reads.
    pub fn reads(&self) -> &'static str {
        self.says.split("</p>").next().unwrap()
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
}

/// The page of the app that all of them change.
fn first_page() -> SourceFile {
    let path = FilePath::new(PAGE).unwrap();
    let content = source("class-app").remove(&path).unwrap();
    SourceFile { path, content }
}

/// An update makes each page again from the change that is stored, and asks no machine of a wish. So a change that does
/// not make its page would leave the wish behind.
#[test]
fn each_change_makes_its_page() {
    let page = first_page();
    for one in FILMED {
        let (change, with_wish) = one.made(&page);
        assert_ne!(with_wish, page, "{}", one.id);
        let built = [(page.path.clone(), Hash::of(&with_wish.content))].into();
        let again = changed_by(std::slice::from_ref(&page), &change, &built);
        assert_eq!(again, Ok(vec![with_wish]), "{}", one.id);
    }
}

/// As the wish builder leaves them, and the person has said yes. `control` must not run meanwhile.
pub async fn puts_in(live: &Live, wishes: &[&Wish]) {
    let base = live.ledger.base(&release("release-1")).await;
    let base = base.unwrap().unwrap().point;
    let page = first_page();
    for one in wishes {
        let (change, with_wish) = one.made(&page);
        let mut row = built(one.id);
        row.author = person(one.who);
        let build = row.build.as_mut().unwrap();
        build.files = [(page.path.clone(), Hash::of(&with_wish.content))].into();
        build.change = change;
        build.check = serde_json::from_value(json!({
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-6", "steps": [
                { "open": "/" },
                { "expect_status": 200 },
                { "expect_text": { "target": { "page": true }, "contains": one.reads() } },
            ] }],
        }))
        .unwrap();
        let new = NewBuild {
            version: version(one.id),
            parent: base.clone(),
            files: vec![with_wish],
        };
        build.clean_point = live.fleet.publish(&new).await.unwrap();
        live.ledger.save_version(&row).await.unwrap();
        let uses = AccessChange::MoveTo(wish(one.id));
        let now = SystemClock.now();
        let who = person(one.who);
        let moved = live.store.change_access(&World::Live, &who, &uses, now);
        moved.await.unwrap();
    }
}
