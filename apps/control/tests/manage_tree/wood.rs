//! Makes updates as the ledger keeps them, and reads the tree in the page.

use crate::browser::{Shown, selector};
use crate::room::MapRoom;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::ledger::Ledger;
use yours_core::version::{TestedVersion, UpdateRecord, UpdateState, VersionRecord};
use yours_testkit::build::{built, release, update, version};
use yours_updates::plan::new_update;

pub const TREE: &str = "/map/tree";

/// The build that `built(id)` has.
pub fn hash(id: &str) -> BuildHash {
    BuildHash(Hash::of(id.as_bytes()))
}

/// How a wish came through an update. The default came along by itself at the first try, and nobody asked
/// whether the old version is safe.
#[derive(Clone)]
pub struct Came {
    pub how: Option<&'static str>,
    pub tries: u8,
    /// The build of its parent that it was made on.
    pub on: Option<&'static str>,
    /// What the parts of the test said that did not pass.
    pub but: Vec<(&'static str, &'static str)>,
    pub records: &'static str,
    pub owner: Option<bool>,
    pub old_is_safe: Option<bool>,
}

impl Default for Came {
    fn default() -> Self {
        Self {
            how: Some("carried_over"),
            tries: 1,
            on: None,
            but: vec![],
            records: "passed",
            owner: None,
            old_is_safe: None,
        }
    }
}

pub fn by_itself() -> Came {
    Came::default()
}

pub fn by_the_ai(tries: u8) -> Came {
    Came {
        how: Some("rebuilt"),
        tries,
        ..Came::default()
    }
}

/// All three tries failed.
pub fn failed(old_is_safe: bool) -> Came {
    Came {
        but: vec![("own_check", "failed")],
        old_is_safe: Some(old_is_safe),
        ..by_the_ai(3)
    }
}

impl Came {
    /// As it stands in the ledger. In JSON, because these are the words of the stored row: a row that was
    /// written yesterday has to give the same tree tomorrow.
    pub fn row(&self, old: &str, new: &str) -> TestedVersion {
        let mut found = json!({
            "own_check": "passed", "owner_checks": "passed", "comparison": "passed",
        });
        if self.on.is_some() {
            found["parent_checks"] = json!("passed");
        }
        for (part, verdict) in &self.but {
            found[*part] = json!(verdict);
        }
        let mut built = json!({
            "version": new,
            "build": hash(new),
            "found": found,
            "records_of": { "pupil-1": self.records },
            "owner": self.owner.map(|is_fine| json!({ "by": "teacher-1", "is_fine": is_fine })),
        });
        if let Some(how) = self.how {
            built["how"] = json!(how);
        }
        self.with(old, json!({ "built": built }))
    }

    /// No version came out of the last try.
    pub fn row_without_a_build(&self, old: &str) -> TestedVersion {
        self.with(old, json!("not_usable"))
    }

    /// The last try has begun, and nothing came out of it yet.
    pub fn row_that_is_running(&self, old: &str) -> TestedVersion {
        self.with(old, json!("running"))
    }

    fn with(&self, old: &str, last: Value) -> TestedVersion {
        let old_version = self.old_is_safe.map(|is_safe| {
            json!({ "build": hash(old), "safety": if is_safe { "safe" } else { "unsafe" } })
        });
        let tries = json!({ "parent": self.on.map(hash), "number": self.tries, "last": last });
        serde_json::from_value(json!({ "tries": tries, "old_version": old_version })).unwrap()
    }
}

/// It was in no try, because what it is built on gave it nothing to stand on.
pub fn without_a_try(old: &str, old_is_safe: bool) -> TestedVersion {
    let safety = if old_is_safe { "safe" } else { "unsafe" };
    let old_version = json!({ "build": hash(old), "safety": safety });
    serde_json::from_value(json!({ "tries": null, "old_version": old_version })).unwrap()
}

/// `built(id)` for this release, and for the wish `of`.
pub fn build_of(of: &str, id: &str, for_release: &str) -> VersionRecord {
    let mut row = VersionRecord {
        family: built(of).family,
        ..built(id)
    };
    row.build.as_mut().unwrap().release = release(for_release);
    row
}

impl MapRoom {
    /// The update from release `to - 1` to release `to`, with a row for each old version.
    pub async fn went(
        &self,
        to: u8,
        state: UpdateState,
        cleared_up: bool,
        rows: Vec<(&str, TestedVersion)>,
    ) {
        let (from, release_to) = (format!("release-{}", to - 1), format!("release-{to}"));
        let id = update(&format!("update-{to}"));
        let versions = rows.into_iter().map(|(old, row)| (version(old), row));
        let record = UpdateRecord {
            state,
            cleared_up,
            versions: versions.collect(),
            ..new_update(id, release(&from), release(&release_to))
        };
        self.ledger.save_update(&record).await.unwrap();
    }

    /// It is done and cleared up.
    pub async fn went_to(&self, to: u8, rows: Vec<(&str, TestedVersion)>) {
        self.went(to, UpdateState::Done, true, rows).await;
    }

    pub async fn tree(&self) -> Shown {
        self.page_at(TREE).await
    }
}

/// The sign of a branch on one level.
#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    pub at: String,
    pub way: String,
    pub tries: String,
    pub shape: String,
    pub is_new: bool,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub parent: String,
    pub people: Option<String>,
    pub width: f64,
    /// The oldest level first.
    pub signs: Vec<Sign>,
    pub machines: Vec<String>,
}

impl Branch {
    /// "release-1 made, release-2 ai 2".
    pub fn past(&self) -> String {
        let signs = self.signs.iter().map(|sign| {
            let words = [&sign.at, &sign.way, &sign.tries];
            let words = words.map(String::as_str);
            words.join(" ").trim().to_owned()
        });
        signs.collect::<Vec<_>>().join(", ")
    }
}

/// The branches of one drawing by their number. One that is there twice fails here.
pub fn branches_in(page: &Shown, tree: &str) -> BTreeMap<u32, Branch> {
    let html = page.parsed();
    let mut found = BTreeMap::new();
    let all = selector(&format!("svg[data-tree=\"{tree}\"] g[data-branch]"));
    for one in html.select(&all) {
        let word = |name: &str| one.attr(name).unwrap_or_default().to_owned();
        let signs = selector("g[data-at]");
        let signs = one.select(&signs).map(|sign| {
            let word = |name: &str| sign.attr(name).unwrap_or_default().to_owned();
            let place = word("transform");
            let place = place
                .strip_prefix("translate(")
                .and_then(|rest| rest.strip_suffix(')'));
            let (x, y) = place.unwrap().split_once([' ', ',']).unwrap();
            let path = sign.select(&selector("path")).next();
            Sign {
                at: word("data-at"),
                way: word("data-way"),
                tries: word("data-try"),
                shape: path
                    .and_then(|path| path.attr("d"))
                    .unwrap_or_default()
                    .to_owned(),
                is_new: sign.attr("data-new").is_some(),
                x: x.trim().parse().unwrap(),
                y: y.trim().parse().unwrap(),
                size: word("data-size").parse().unwrap(),
            }
        });
        let machines = selector("[data-machine]");
        let machines = one.select(&machines);
        let mut machines: Vec<_> = machines
            .map(|one| one.attr("data-machine").unwrap().to_owned())
            .collect();
        machines.sort();
        let branch = Branch {
            parent: word("data-parent"),
            people: one.attr("data-people").map(str::to_owned),
            width: word("data-width").parse().unwrap(),
            signs: signs.collect(),
            machines,
        };
        let number = word("data-branch").parse().unwrap();
        assert!(
            found.insert(number, branch).is_none(),
            "wish {number} is there twice"
        );
    }
    found
}

pub fn branches(page: &Shown) -> BTreeMap<u32, Branch> {
    branches_in(page, "wide")
}

/// Each level with its state: "release-1 past".
pub fn levels(page: &Shown) -> Vec<String> {
    let what = "svg[data-tree=\"wide\"] [data-level]";
    let names = page.all(what, "data-level");
    let states = page.all(what, "data-state");
    let both = names.iter().zip(&states);
    both.map(|(name, state)| format!("{name} {state}"))
        .collect()
}
