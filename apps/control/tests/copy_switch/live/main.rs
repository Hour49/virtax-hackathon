//! The copy, the switch and the way back on real virtax. `copy-switch-live.sh` starts it with the
//! profile and the secrets of a `control`, and takes the place of that `control` with it:
//!
//! - `bases NAME...`: the bases of later releases. Their app is the image in `VX_NEXT_APP`.
//! - `saves ADDRESS FILE [PAUSE]`: three people at a time save through the router, one save after the other,
//!   until the file `FILE.stop` is there. Others take over before anybody has sent too much. Each save
//!   is a line in FILE. PAUSE: so many ms between two saves of one person, but
//!   not while the file `FILE.quick` is there.
//! - `limits`: how many messages one person may send in a day, and how much text.
//! - `looks ADDRESS`: prints the page that a person sees now.
//! - `serves FILE`: people can use the app, and each line on the input is one thing to do (see `desk.rs`). FILE is
//!   the one of `saves`: during a switch the people save quickly.
//!
//! `control` has no way yet to start an update, so its real parts are put together here. After every
//! `kill -9`, the real `control` does the repair.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod desk;
mod savers;
mod stage;

use control::shell::settings::{Outside, Settings};
use std::time::Duration;
use yours_core::formats::class_app_v1::{MOST_SENT, MOST_SENT_TEXT};

#[tokio::main]
async fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    if let ["saves", address, file, ref pause @ ..] = arguments[..] {
        let mut group = savers::Group::everybody();
        if let [pause] = pause {
            group.pause = Duration::from_millis(pause.parse().unwrap());
        }
        return savers::save(address.parse().unwrap(), file, group).await;
    }
    if let ["limits"] = arguments[..] {
        return println!("{MOST_SENT} {MOST_SENT_TEXT}");
    }
    if let ["looks", address] = arguments[..] {
        return println!("{}", savers::look(address.parse().unwrap()).await);
    }
    let [profile, what @ ..] = &arguments[..] else {
        panic!("start this with copy-switch-live.sh")
    };
    let text = std::fs::read_to_string(profile).unwrap();
    let settings = Settings::read(&text, &|name| std::env::var_os(name)).unwrap();
    let Outside::Real(real) = &settings.outside else {
        panic!("only the live profile")
    };
    match what {
        ["bases", names @ ..] => stage::Stage::open(real).await.makes_bases(names).await,
        ["serves", saves] => desk::serve(&settings, real, saves).await,
        other => panic!("not {other:?}"),
    }
}
