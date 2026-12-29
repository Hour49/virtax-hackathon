//! `tree-show` draws a run that is over from the files that it kept (`show/stored.rs`).

use crate::alone::picture;
use crate::life::{room, twelve};
use crate::room::{MapRoom, Says};
use crate::stage::play;
use crate::stored;
use std::path::{Path, PathBuf};
use yours_adapter_sqlite::SqliteLedger;
use yours_core::ports::ledger::Ledger;

/// A ledger and a file with the people, for one test.
struct Kept {
    folder: PathBuf,
    ledger: PathBuf,
    people: PathBuf,
}

impl Kept {
    fn new(name: &str) -> Self {
        let name = format!("tree-kept-{name}-{}", std::process::id());
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir(&folder).unwrap();
        Self {
            ledger: folder.join("live.ledger"),
            people: folder.join("people"),
            folder,
        }
    }

    async fn of(name: &str, run: &MapRoom) -> Self {
        let kept = Self::new(name);
        let ledger = SqliteLedger::open(&kept.ledger).await.unwrap();
        for one in run.ledger.versions().await.unwrap() {
            ledger.save_version(&one).await.unwrap();
        }
        for one in run.ledger.machines().await.unwrap() {
            ledger.save_machine(&one).await.unwrap();
        }
        for one in run.ledger.updates().await.unwrap() {
            ledger.save_update(&one).await.unwrap();
        }
        let Says::This(uses) = run.script.people.lock().unwrap().clone() else {
            panic!("the run knows who uses what")
        };
        let lines = uses.iter().map(|(what, count)| format!("{what}|{count}\n"));
        std::fs::write(&kept.people, lines.collect::<String>()).unwrap();
        kept
    }

    async fn why_not(&self, live: &str) -> String {
        let room = stored::room(&self.ledger, &self.people, live).await;
        room.err().unwrap()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        for file in [&self.ledger, &self.people] {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_dir(&self.folder);
    }
}

#[test]
fn a_kept_run_gives_the_same_page_as_the_run_itself() {
    play(async {
        let run = room(&twelve(), 5, None, 131).await;
        let kept = Kept::of("same", &run).await;
        let before = std::fs::read(&kept.ledger).unwrap();
        let again = stored::room(&kept.ledger, &kept.people, "release-5").await;
        let again = again.unwrap();
        for path in ["/map/tree?words", "/map/tree?grow&words"] {
            assert_eq!(again.page_at(path).await.html, run.page_at(path).await.html);
        }
        let after = std::fs::read(&kept.ledger).unwrap();
        assert!(before == after, "evidence was changed by looking at it");
    });
}

/// The runs up to 25 December are in format 1. `control` refuses such a ledger, and looking at it must still work.
#[test]
fn a_kept_run_of_an_older_program_gives_the_same_page_and_stays_as_it_is() {
    play(async {
        let run = room(&twelve(), 5, None, 131).await;
        let kept = Kept::of("older", &run).await;
        let older = rusqlite::Connection::open(&kept.ledger).unwrap();
        older
            .execute_batch("DROP TABLE shared_wishes; PRAGMA user_version = 1")
            .unwrap();
        older.close().unwrap();
        let before = std::fs::read(&kept.ledger).unwrap();
        let again = stored::room(&kept.ledger, &kept.people, "release-5").await;
        let page = again.unwrap().page_at("/map/tree?words").await;
        assert_eq!(page.html, run.page_at("/map/tree?words").await.html);
        let after = std::fs::read(&kept.ledger).unwrap();
        assert!(before == after, "evidence was changed by looking at it");
    });
}

/// Drawn from a copy: SQLite puts files beside a ledger that it opens.
#[test]
fn the_picture_in_the_readme_is_what_the_page_draws_from_the_ledger() {
    play(async {
        let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evidence/golden-2/tree");
        let kept = Kept::new("readme");
        std::fs::copy(stored.join("live.ledger"), &kept.ledger).unwrap();
        std::fs::copy(stored.join("people"), &kept.people).unwrap();
        let room = stored::room(&kept.ledger, &kept.people, "release-2").await;
        let page = room.unwrap().page_at("/map/tree?grow&words").await;
        let is = std::fs::read_to_string(stored.join("tree.svg")).unwrap();
        assert!(
            picture(&page.html).unwrap() == is,
            "the page draws another tree: run evidence/golden-2/tree/draw and look at it"
        );
    });
}

/// Nobody kept what the tests said so far, and that is not the same as "not tested yet".
#[test]
fn how_an_update_stood_that_was_not_over_is_unknown() {
    play(async {
        let next = Some("s1t.sps2ouud");
        let run = room(&twelve(), 5, next, 131).await;
        let kept = Kept::of("during", &run).await;
        let again = stored::room(&kept.ledger, &kept.people, "release-5").await;
        let again = again.unwrap().page_at("/map/tree").await;
        *run.script.results.lock().unwrap() = Says::Fails;
        assert_eq!(again.html, run.page_at("/map/tree").await.html);
        assert!(again.text().contains("We can't read the results now"));
    });
}

#[test]
fn files_that_do_not_belong_together_are_not_drawn() {
    play(async {
        let run = room(&twelve(), 5, None, 131).await;
        let kept = Kept::of("other", &run).await;
        let why = kept.why_not("release-6").await;
        assert!(why.starts_with("release-6: the ledger knows only"), "{why}");
        for (people, says) in [
            (
                "main|3\nof-another-run|1\n",
                "of-another-run: somebody uses it",
            ),
            ("main|3\nmain 3\n", "\"main 3\" is not"),
            ("main|\n", "\"main|\" is not"),
            // What a query that failed leaves behind.
            ("", "nobody uses anything"),
        ] {
            std::fs::write(&kept.people, people).unwrap();
            let why = kept.why_not("release-5").await;
            assert!(why.starts_with(says), "{why}");
        }
    });
}

#[test]
fn a_ledger_that_is_not_there_is_not_made() {
    play(async {
        let kept = Kept::new("none");
        std::fs::write(&kept.people, "main|3\n").unwrap();
        let why = kept.why_not("release-1").await;
        assert!(why.ends_with("there is no such ledger"), "{why}");
        assert!(!kept.ledger.exists());
    });
}
