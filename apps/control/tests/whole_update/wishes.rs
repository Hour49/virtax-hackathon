//! Three wishes about the first page. Git can carry two of them over to release 2, and one of these asks the
//! owner. The third is about a line that release 2 changes too.

use crate::apps::source;
use control::wiring::live::Live;
use control::wiring::system::SystemClock;
use serde_json::json;
use yours_core::formats::change::{Block, FilePath, SourceFile};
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
pub const ALL: [&Wish; 3] = [&FITS, &FITS_NOT, &ASKS];

impl Wish {
    /// The part of `says` that a person reads.
    pub fn reads(&self) -> &'static str {
        self.says.split("</p>").next().unwrap()
    }
}

/// As the wish builder leaves them, and the person has said yes. `control` must not run meanwhile.
pub async fn puts_in(live: &Live) {
    let base = live.ledger.base(&release("release-1")).await;
    let base = base.unwrap().unwrap().point;
    let page = FilePath::new(PAGE).unwrap();
    let old = String::from_utf8(source("class-app")[&page].clone()).unwrap();
    for one in ALL {
        let content = old.replacen(one.in_place_of, one.says, 1);
        assert_ne!(content, old);
        let mut row = built(one.id);
        row.author = person(one.who);
        let build = row.build.as_mut().unwrap();
        build.files = [(page.clone(), Hash::of(content.as_bytes()))].into();
        build.change = Few::new(vec![Block::Edit {
            file: page.clone(),
            find: Text::new(one.in_place_of).unwrap(),
            replace: one.says.to_owned(),
        }])
        .unwrap();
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
            files: vec![SourceFile {
                path: page.clone(),
                content: content.into_bytes(),
            }],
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
