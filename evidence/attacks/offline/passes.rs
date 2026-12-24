//! X3b, X3c, X4a and X7c: a pass at the wrong time, from the wrong fork, from the wrong machine, and past
//! the doorman.

use crate::room::{ANA, BEN, Room, WORK_OF_BEN, machine_of};
use crate::{Attack, Defence};
use yours_core::ports::live::AccessChange;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{person, school_time, wish};

const TEXT: &str = "Sent too late";
const WORK: &str = "/v1/submissions";

/// Longer than the 60 seconds of a pass.
const TOO_LONG: u64 = 61;

#[tokio::test]
async fn a_save_with_a_pass_that_has_run_out() {
    let attack = Attack {
        name: "X3b",
        what: "a save with a pass after its 60 seconds, while its page is still open",
        without: &[&[], &[Defence::TimeInThePass]],
        works: |without| !without.is_empty(),
    };
    let plays = async |without| {
        let room = Room::new(without).await;
        let pass = room.opens(ANA, "page-1");
        room.clock.pass(TOO_LONG);
        // The answer doesn't count, only what is in the database.
        room.sends_a_message(ANA, &pass, 1, TEXT).await;
        let messages = room.messages(ANA).await.unwrap();
        let worked = messages.iter().any(|one| one["text"] == TEXT);
        room.closes().await;
        worked
    };
    attack.runs(plays).await;
}

/// Ana leaves the version and comes back to it. So only the epoch tells the old fork from the new one.
#[tokio::test]
async fn a_save_from_a_fork_that_was_left() {
    let attack = Attack {
        name: "X3c",
        what: "a save from the old fork, after the person left it and came back to the same version",
        without: &[&[], &[Defence::Epoch]],
        works: |without| !without.is_empty(),
    };
    let plays = async |without| {
        let room = Room::new(without).await;
        let pass = room.opens(ANA, "page-1");
        for version in [AppVersion::Main, wish("hostile")] {
            let (person, change) = (person(ANA), AccessChange::MoveTo(version));
            let change = room
                .live
                .change_access(&World::Live, &person, &change, school_time());
            change.await.unwrap();
        }
        // The answer doesn't count, only what is in the database.
        room.sends_a_message(ANA, &pass, 1, TEXT).await;
        let messages = room.messages(ANA).await.unwrap();
        let worked = messages.iter().any(|one| one["text"] == TEXT);
        room.closes().await;
        worked
    };
    attack.runs(plays).await;
}

/// Everything that Ben's machine would send, from Ana's.
fn as_ben(pass: &str) -> String {
    let machine = machine_of(BEN);
    format!("X-App-Pass: {pass}\r\nX-VM-Id: {machine}\r\nX-Forwarded-For: 127.0.7.2\r\n")
}

#[tokio::test]
async fn another_machine_in_a_header() {
    let attack = Attack {
        name: "X4a",
        what: "another machine in a header, with the stolen pass of that machine",
        without: &[&[], &[Defence::DoormanAsksVirtax]],
        works: |without| !without.is_empty(),
    };
    let plays = async |without| {
        let room = Room::new(without).await;
        let stolen = room.opens(BEN, "page-1");
        let got = room.asks(ANA, WORK, &as_ben(&stolen)).await.unwrap();
        room.closes().await;
        got.status == 200 && got.body.contains(WORK_OF_BEN)
    };
    attack.runs(plays).await;
}

#[tokio::test]
async fn past_the_doorman() {
    let attack = Attack {
        name: "X7c",
        what: "the data endpoint without the doorman, with a stolen pass and the name of its machine",
        without: &[&[], &[Defence::DoormanKey]],
        works: |without| !without.is_empty(),
    };
    let plays = async |without| {
        let room = Room::new(without).await;
        let stolen = as_ben(&room.opens(BEN, "page-1"));
        let mut worked = false;
        for key in ["", "X-Doorman-Key: \r\n", "X-Doorman-Key: a-guess\r\n"] {
            let headers = format!("{stolen}{key}");
            let got = room.asks_directly(ANA, WORK, &headers).await.unwrap();
            worked |= got.status == 200 && got.body.contains(WORK_OF_BEN);
        }
        room.closes().await;
        worked
    };
    attack.runs(plays).await;
}
