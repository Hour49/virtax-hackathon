//! The same update while `demo/record/update-take.sh` films it, for a rehearsal without virtax: the owner's buttons are
//! pressed at their pages, by the pointer of the take. What the two tell each other is at the top of `take-hooks.sh`.

use crate::wishes::{ALL, ASKS};
use crate::{Open, VISITOR};
use control::updates::Standing;
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use yours_core::ids::UpdateId;
use yours_testkit::build::{person, release};
use yours_updates::run::{OwnerSays, Question};

/// Five browsers sign in, or the pointer loads four pages again and presses.
const LONGEST: Duration = Duration::from_secs(900);
const OWNER: &str = "teacher-1";

/// The owner's "Begin": their pointer in a filmed run, and otherwise the test.
pub async fn begins(film: Option<&Film>, open: &Open) -> UpdateId {
    let Some(film) = film else {
        let begun = open.update.begin(&release("release-2")).await;
        return begun.unwrap();
    };
    film.gets_ready(open).await;
    film.begins(open).await
}

/// The owner's yes, in the same way.
pub async fn says_yes(film: Option<&Film>, open: &Open, update: &UpdateId, question: &Question) {
    if let Some(film) = film {
        return film.says_yes(open, update).await;
    }
    let answer = OwnerSays {
        version: question.version.clone(),
        build: question.build.clone(),
        by: person(OWNER),
        is_fine: true,
    };
    open.update.owner_says(&answer).await.unwrap();
}

pub struct Film {
    facts: PathBuf,
}

impl Film {
    /// `None`: nobody films this run.
    pub fn of_this_run() -> Option<Self> {
        let facts = std::env::var_os("TAKE_FACTS").filter(|facts| !facts.is_empty())?;
        Some(Self {
            facts: facts.into(),
        })
    }

    fn tells(&self, name: &str, text: &str) {
        let new = self.facts.join(format!("{name}.tmp"));
        std::fs::write(&new, format!("{text}\n")).unwrap();
        std::fs::rename(new, self.facts.join(name)).unwrap();
    }

    fn hears(&self, name: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.facts.join(name)).ok()?;
        Some(text.trim().to_owned())
    }

    /// Until it is so. A take that has given up says why.
    async fn waits(&self, what: &str, is_so: impl Fn() -> bool) {
        let since = Instant::now();
        while !is_so() {
            let ended = self.hears("filmed");
            assert_eq!(ended, None, "the take has ended before {what}");
            assert!(since.elapsed() < LONGEST, "not in time: {what}");
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Everybody signs in, and the film begins.
    async fn gets_ready(&self, open: &Open) {
        let with_wish = ALL.iter().map(|wish| (wish.who, wish.reads()));
        let people = with_wish.chain([(VISITOR, "asked for nothing")]);
        let people = people.map(|(who, says)| json!({ "person": who, "name": who, "says": says }));
        let run = json!({
            "public": open.browser.address.to_string(),
            "owner": OWNER,
            "release": "release-2",
            "mark": "none",
            "work": "none",
            "stands_in": "REHEARSAL without virtax",
            "people": people.collect::<Vec<_>>(),
        });
        self.tells("run.json", &run.to_string());
        self.waits("it was ready", || self.hears("ready").is_some())
            .await;
    }

    async fn begins(&self, open: &Open) -> UpdateId {
        self.tells("begin", "");
        self.waits("the owner pressed \"Begin\"", || {
            open.update.standing() != Standing::Nothing
        })
        .await;
        let mut updates = open.ledger.updates().await.unwrap();
        assert_eq!(updates.len(), 1);
        updates.remove(0).id
    }

    /// The owner's yes to the only question, and the ledger has it from them.
    async fn says_yes(&self, open: &Open, update: &UpdateId) {
        self.tells("asks", ASKS.id);
        self.waits("the owner said yes", || {
            !matches!(open.update.standing(), Standing::WaitsForOwner { .. })
        })
        .await;
        let row = open.ledger.update(update).await.unwrap().unwrap();
        let row = serde_json::to_value(&row.versions).unwrap();
        let owner = &row[ASKS.id]["tries"]["last"]["built"]["owner"];
        assert_eq!(*owner, json!({ "by": OWNER, "is_fine": true }));
    }

    /// Everybody opens the app again, and the windows close.
    pub async fn is_over(&self) {
        self.tells("switched", "");
        let since = Instant::now();
        while self.hears("filmed").is_none() {
            assert!(since.elapsed() < LONGEST, "the film does not end");
            sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(self.hears("filmed").as_deref(), Some("complete"));
    }
}
