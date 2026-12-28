//! Golden path 2 on real virtax. `golden-2-live.sh` starts it with the profile and the secrets of a
//! `control`, and takes the place of that `control` with it:
//!
//! - `saves ADDRESS FILE PAUSE FROM TO AT_ONCE PERSON...`: these people save through the router, until the
//!   file `FILE.stop` is there. Each save is a line in FILE, and what they got instead of a page is one in `got`
//!   beside it.
//! - `limits`: how many messages one person may send in a day, and how much text.
//! - `watches ADDRESS FILE`: the five people of this run open their app, one after the other, again and
//!   again. What each of them saw is a line in FILE.
//! - `puts-away ADDRESS FILE TEXT`: the parent with the wish about messages puts the one with this text away.
//!   Beside FILE, `looks` has a line for this and for each page with messages that anybody here had.
//! - `still-away ADDRESS TEXT`: whether that message is still away for them, and others are not.
//! - `shows ADDRESS FOLDER WHEN`: keeps the page and the style sheet of each of the five in FOLDER.
//! - `PROFILE wishes EVIDENCE`: before `control` starts, four people get a version with code and a check from
//!   `evidence/`, and use it from then on.
//! - `owner-begins ADDRESS PERSON RELEASE`, `owner-answers ADDRESS PERSON WISH...`: the owner at their real pages.
//!   They say no to these wishes, and yes to all others.
//! - `owner-looks ADDRESS PERSON`: the same as `owner-answers`, but it presses nothing.
//! - `PROFILE serves STEPS`: `control`, and each line on the input is one question about the update (see
//!   `desk.rs`). Every change of a version in the update is a line in the file STEPS.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod desk;
mod owner;
mod planted;
#[allow(dead_code)]
#[path = "../../copy_switch/live/savers.rs"]
mod savers;
mod seen;
#[allow(dead_code)]
#[path = "../../copy_switch/live/stage.rs"]
mod stage;
mod wishes;

use control::shell::settings::{Outside, Settings};
use control::wiring::alone::Alone;
use owner::Presses;
use std::path::Path;
use std::time::Duration;
use yours_core::formats::class_app_v1::{MOST_SENT, MOST_SENT_TEXT};

#[tokio::main]
async fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        [
            "saves",
            address,
            file,
            pause,
            from,
            to,
            at_once,
            ref people @ ..,
        ] => {
            let group = savers::Group {
                people: people.iter().map(|&name| name.to_owned()).collect(),
                at_once: at_once.parse().unwrap(),
                from: from.parse().unwrap(),
                to: to.parse().unwrap(),
                pause: Duration::from_millis(pause.parse().unwrap()),
                ..savers::Group::everybody()
            };
            savers::save(address.parse().unwrap(), file, group).await;
        }
        ["limits"] => println!("{MOST_SENT} {MOST_SENT_TEXT}"),
        ["watches", address, file] => seen::watch(address.parse().unwrap(), file).await,
        ["owner-begins", address, name, release] => {
            said(owner::begins(address.parse().unwrap(), name, release).await);
        }
        ["owner-answers", address, name, ref mistaken @ ..] => {
            answers(address, name, mistaken, Presses::Program).await;
        }
        ["owner-looks", address, name] => answers(address, name, &[], Presses::Pointer).await,
        ["puts-away", address, file, text] => {
            let answer = seen::put_away(address.parse().unwrap(), file, text).await;
            println!("{answer}");
        }
        ["still-away", address, text] => {
            println!("{}", seen::is_away(address.parse().unwrap(), text).await);
        }
        ["shows", address, folder, when] => {
            let kept = seen::shows(address.parse().unwrap(), Path::new(folder), when).await;
            println!("{}", kept.join("\n"));
        }
        [profile, what @ ("wishes" | "serves"), file] => {
            let text = std::fs::read_to_string(profile).unwrap();
            let settings = Settings::read(&text, &|name| std::env::var_os(name)).unwrap();
            let Outside::Real(real) = &settings.outside else {
                panic!("only the live profile")
            };
            // Until the program ends: nobody else may have this ledger.
            std::mem::forget(desk::or_end(Alone::with(&real.ledger_file)));
            if what == "wishes" {
                let stage = stage::Stage::open(real).await;
                wishes::put_in(&stage, Path::new(file)).await;
            } else {
                desk::serve(&settings, file.into()).await;
            }
        }
        _ => panic!("start this with golden-2-live.sh"),
    }
}

async fn answers(address: &str, name: &str, mistaken: &[&str], presses: Presses) {
    let lines = owner::answers(address.parse().unwrap(), name, mistaken, presses).await;
    said(lines.map(|lines| lines.join("\n")));
}

/// What the owner read, or why it did not work. Then the script stops.
fn said(answer: Result<String, String>) {
    match answer {
        Ok(text) => println!("{text}"),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}
