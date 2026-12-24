//! Writes the tree as the browser gets it. The page is always the real one.
//!
//! `cargo run -p control --example tree-show -- FOLDER` takes invented wishes: for people, and for the
//! measurement in `evidence/browser/tree.js`. The ledger and the live database are fakes.
//!
//! `cargo run -p control --example tree-show -- FOLDER LEDGER PEOPLE RELEASE` takes what a real run has kept
//! (`stored.rs`), and writes `stored.html`, `stored-words.html`, `stored-grow.html` and the picture `stored.svg`.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod alone;
#[path = "../../frame/browser.rs"]
mod browser;
mod life;
#[path = "../../manage_map/room.rs"]
mod room;
#[path = "../../router/stage.rs"]
mod stage;
mod stored;
#[path = "../../router/watch.rs"]
mod watch;
#[path = "../wood.rs"]
mod wood;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use life::{Life, film, long_words, many, twelve};
use room::MapRoom;
use std::path::Path;
use std::process::ExitCode;

/// The name of the file, the wishes, the release that is live, how each wish stands in the update that is going
/// on, and how many use the normal app.
type Case = (&'static str, Vec<Life>, u8, Option<String>, usize);

fn cases() -> Vec<Case> {
    let before = || {
        film()
            .into_iter()
            .map(Life::before_any_update)
            .collect::<Vec<_>>()
    };
    let again = |ways: &str, wishes| Some(ways.chars().cycle().take(wishes).collect());
    vec![
        ("0", vec![], 1, None, 9),
        ("1-before", before().split_off(2), 1, None, 9),
        ("1-during", before().split_off(2), 1, again("t", 1), 9),
        ("1", film().split_off(2), 2, None, 9),
        ("3-before", before(), 1, None, 6),
        ("3-during", before(), 1, again("1ts", 3), 6),
        ("3", film(), 2, None, 6),
        ("12-before", twelve(), 5, None, 131),
        ("12-during", twelve(), 5, again("s1t.sps2ouud", 12), 131),
        ("12-long", long_words(), 5, again("dpoudpoudpou", 12), 131),
        ("40", many(40, 4), 4, None, 300),
        ("40-during", many(40, 4), 4, again("s1ss2sot.sd", 40), 300),
        ("200", many(200, 6), 6, None, 912),
        (
            "200-during",
            many(200, 6),
            6,
            again("s1ss2sot.sd", 200),
            912,
        ),
        ("200-old", many(200, 14), 14, None, 912),
    ]
}

/// The page, the same with the words of the wishes, and how it grew.
async fn write(room: &MapRoom, folder: &Path, name: &str) {
    for (more, query) in [("", ""), ("-words", "?words"), ("-grow", "?grow&words")] {
        let page = room.page_at(&format!("/map/tree{query}")).await;
        let file = folder.join(format!("{name}{more}.html"));
        std::fs::write(file, &page.html).unwrap();
    }
    println!("{name}");
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let given: Vec<_> = std::env::args().skip(1).collect();
    let given: Vec<_> = given.iter().map(String::as_str).collect();
    match given[..] {
        [folder] => {
            for (name, wishes, live, next, people) in cases() {
                let room = life::room(&wishes, live, next.as_deref(), people).await;
                write(&room, Path::new(folder), name).await;
            }
        }
        [folder, ledger, people, live] => {
            match stored::room(Path::new(ledger), Path::new(people), live).await {
                Ok(room) => {
                    let folder = Path::new(folder);
                    write(&room, folder, "stored").await;
                    let page = room.page_at("/map/tree?grow&words").await;
                    let picture = alone::picture(&page.html).unwrap();
                    std::fs::write(folder.join("stored.svg"), picture).unwrap();
                }
                Err(why) => {
                    eprintln!("{why}");
                    return ExitCode::FAILURE;
                }
            }
        }
        _ => {
            eprintln!("usage: tree-show FOLDER [LEDGER PEOPLE RELEASE]");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
