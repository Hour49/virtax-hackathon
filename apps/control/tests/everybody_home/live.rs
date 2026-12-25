//! What `evidence/everybody-home/live.sh` needs beside `golden-2-live`:
//!
//! - `times`: after how many seconds without a visit a person's machine sleeps, and how many seconds lie between two
//!   looks of the program that puts it to sleep.
//! - `visits ADDRESS PERSON there|away TEXT SECONDS`: this person opens their app and looks for their wish and for this
//!   message. As long as our page "Starting" comes, they load it again, for so many seconds.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../copy_switch/live/savers.rs"]
mod savers;
mod visits;

use control::wiring::tidying::Tidying;
use std::time::Duration;
use visits::{Save, visit};
use yours_fleet::machines::Settings;

#[tokio::main]
async fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["times"] => {
            // Each of the four sleeps for the first time.
            let sleeps = Settings::default().costs.times(0).sleep_after;
            println!("{} {}", sleeps.as_secs(), Tidying::EVERY.as_secs());
        }
        [
            "visits",
            address,
            name,
            save @ ("there" | "away"),
            text,
            seconds,
        ] => {
            let save = if save == "there" {
                Save::There(text)
            } else {
                Save::Away(text)
            };
            let limit = Duration::from_secs(seconds.parse().unwrap());
            println!(
                "{}",
                visit(address.parse().unwrap(), name, save, limit).await
            );
        }
        _ => panic!("start this with evidence/everybody-home/live.sh"),
    }
}
