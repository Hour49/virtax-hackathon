//! X11a: hostile pages ask for data so often that nobody else gets a connection to the database. Ben is
//! honest and asks once. The attack worked if he has to stand in line behind them.
//!
//! The hostile questions are held in the store until Ben's fate is known, so no result depends on time.

use crate::room::{ANA, BEN, CEM, Room, WORK_OF_BEN};
use crate::store::PLACES;
use crate::{Attack, Defence};
use std::sync::Arc;
use tokio::task::JoinSet;
use yours_core::access::Refusal;
use yours_core::ports::live::DataError;
use yours_testkit::build::person;

/// The people who attack, and how many pages each has open.
type Attackers = &'static [(&'static str, usize)];

async fn ben_has_to_wait(without: &'static [Defence], attackers: Attackers, each: usize) -> bool {
    let room = Arc::new(Room::new(without).await);
    let hostile: Vec<_> = attackers.iter().map(|(name, _)| person(name)).collect();
    room.store.held.send_replace(hostile);
    let mut flood = JoinSet::new();
    for (name, pages) in attackers {
        for page in 0..*pages {
            let pass = room.opens(name, &format!("{name}-page-{page}"));
            for _ in 0..each {
                let (room, headers) = (room.clone(), format!("X-App-Pass: {pass}\r\n"));
                flood.spawn(async move { room.asks(name, "/v1/submissions", &headers).await });
            }
        }
    }
    // Until each of them was refused, or is in the store, or stands in line there.
    let mut seen = room.store.seen.subscribe();
    loop {
        let there = {
            let seen = seen.borrow_and_update();
            seen.inside.len() + seen.in_line.len()
        };
        if there == flood.len() {
            break;
        }
        tokio::select! {
            refused = flood.join_next() => {
                let refused = refused.unwrap().unwrap();
                assert!(refused.is_none_or(|got| got.status == 403));
            }
            changed = seen.changed() => changed.unwrap(),
        }
    }
    let inside = room.store.seen.borrow().inside.len();
    assert!(inside <= PLACES);

    let headers = format!("X-App-Pass: {}\r\n", room.opens(BEN, "page-of-ben"));
    let his_room = room.clone();
    let mut asks =
        tokio::spawn(async move { his_room.asks(BEN, "/v1/submissions", &headers).await });
    let ben = person(BEN);
    let waits = tokio::select! {
        got = &mut asks => {
            assert!(got.unwrap().unwrap().body.contains(WORK_OF_BEN));
            false
        }
        stands = seen.wait_for(|seen| seen.in_line.contains(&ben)) => {
            stands.unwrap();
            true
        }
    };
    room.store.held.send_replace(vec![]);
    if waits {
        // He is late, but he gets his own.
        assert!(asks.await.unwrap().unwrap().body.contains(WORK_OF_BEN));
    }
    while let Some(got) = flood.join_next().await {
        assert_eq!(got.unwrap().unwrap().status, 200);
    }
    Arc::into_inner(room).unwrap().closes().await;
    waits
}

#[tokio::test]
async fn a_flood_from_one_page() {
    let attack = Attack {
        name: "X11a",
        what: "40 data requests at once from one page, so that another person has to wait",
        without: &[
            &[],
            &[Defence::LimitForEachPage],
            &[Defence::LimitForEachMachine],
            &[Defence::LimitForEachPage, Defence::LimitForEachMachine],
        ],
        works: |without| without.len() == 2,
    };
    let plays = async |without| ben_has_to_wait(without, &[(ANA, 1)], 40).await;
    attack.runs(plays).await;
}

/// **Nothing of ours stops this one.** Each machine stays within its limits, and together they have every
/// place. `docs/KNOWN.md` says what that means.
#[tokio::test]
async fn a_flood_from_two_machines() {
    let attack = Attack {
        name: "X11c",
        what: "8 data requests at once from each of two hostile machines, two pages each",
        without: &[&[]],
        works: |_| true,
    };
    let plays = async |without| ben_has_to_wait(without, &[(ANA, 2), (CEM, 2)], 4).await;
    attack.runs(plays).await;
}

/// **Nothing of ours stops this one yet.** #111 is the fix, and then `works` has to say so. A list has at most 1,000 items, and a longer one is refused and not
/// cut off (`contracts/class-app-v1`). So a hostile version of a pupil can take the teacher's messages away,
/// with saves that the pupil is allowed to make. One page may save 1,000 times.
#[tokio::test]
async fn a_list_of_somebody_else_that_gets_too_long() {
    let attack = Attack {
        name: "X11d",
        what: "1,001 messages from one pupil's machine, so that the teacher can't read any message",
        without: &[&[]],
        works: |_| true,
    };
    let plays = async |without| {
        let room = Room::new(without).await;
        let before = room.messages("teacher-1").await.unwrap();
        assert!(!before.is_empty());
        for page in 0..2 {
            let pass = room.opens(ANA, &format!("page-{page}"));
            for step in 1..=501 {
                assert_eq!(room.sends_a_message(ANA, &pass, step, "x").await, 201);
            }
        }
        let after = room.messages("teacher-1").await;
        room.closes().await;
        after == Err(DataError::Refused(Refusal::AppRule))
    };
    attack.runs(plays).await;
}
