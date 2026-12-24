//! Only the owner sees the map, and nobody can see on it who somebody is.

use crate::browser::{MANAGE, NASTY};
use crate::room::{MapRoom, OWNER, fork, wish_says};
use crate::stage::{ANA, play};
use control::manage::map::MAP;
use yours_core::machine::MachineState;
use yours_core::text::Text;
use yours_core::version::VersionRecord;
use yours_testkit::build::built;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

#[test]
fn for_everybody_else_there_is_no_such_page() {
    play(async {
        let room = MapRoom::new().await;
        assert_eq!(
            room.person(OWNER).await.open(MANAGE, MAP).await.status,
            200,
            "it is there for the owner"
        );
        let mut ana = room.person(ANA).await;
        let unknown = ana.open(MANAGE, "/map/of-nobody").await;
        assert_eq!(unknown.status, 404);
        // Nothing is read for her, so she can't tell it from an error either.
        room.ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        for path in ["/map", "/map?still", "/map?words"] {
            let page = ana.open(MANAGE, path).await;
            assert_eq!((page.status, page.text()), (404, unknown.text()), "{path}");
        }
        assert_eq!(room.ledger.faults.left(), 1);
    });
}

#[test]
fn without_the_setting_nobody_is_the_owner() {
    play(async {
        let room = MapRoom::with(&[]).await;
        let page = room.person(OWNER).await.open(MANAGE, MAP).await;
        assert_eq!(page.status, 404);
    });
}

#[test]
fn it_only_reads_so_nothing_can_be_sent_to_it() {
    play(async {
        let room = MapRoom::new().await;
        let mut owner = room.person(OWNER).await;
        assert!(
            owner
                .open(MANAGE, MAP)
                .await
                .all("form:not([action=\"/sign-out\"])", "action")
                .is_empty()
        );
        let sent = owner.post(MANAGE, MAP, &[("still", "yes")]);
        assert_eq!(owner.send(sent).await.status, 404);
        for path in ["/map/", "/mapx", "/map/1"] {
            assert_eq!(owner.open(MANAGE, path).await.status, 404, "{path}");
        }
    });
}

/// The map can hang on a wall. The fork belongs to Ana, and she made the wish.
#[test]
fn it_shows_nobodys_name_or_id() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("steps")).await;
        room.adds_machine(&fork("m-1", "steps", MachineState::Running))
            .await;
        for path in ["/map", "/map?words"] {
            let page = room.page_at(path).await;
            for secret in ["pupil-1", "Ana M"] {
                assert!(!page.html.contains(secret), "{secret} on {path}");
            }
        }
    });
}

/// A wish can name somebody, and other people may see the screen.
#[test]
fn the_words_of_a_wish_are_there_only_if_the_owner_asks() {
    play(async {
        let room = MapRoom::new().await;
        let words = format!("Show Dorian's marks {NASTY}");
        room.adds(&VersionRecord {
            words: Text::new(words.clone()).unwrap(),
            ..built("steps")
        })
        .await;
        for path in ["/map", "/map?still"] {
            let page = room.page_at(path).await;
            assert!(!page.html.contains("Dorian"), "{path}");
        }
        for path in ["/map?words", "/map?still&words"] {
            // `Browser` has checked that the words became no markup.
            let page = room.page_at(path).await;
            assert!(wish_says(&page, 1).contains(&words), "{path}");
        }
    });
}

#[test]
fn a_long_wish_is_cut_after_80_characters() {
    play(async {
        let room = MapRoom::new().await;
        let words = |length| Text::new("ă".repeat(length)).unwrap();
        for (id, length) in [("exact", 80), ("long", 81), ("longest", 2000)] {
            let words = words(length);
            room.adds(&VersionRecord { words, ..built(id) }).await;
        }
        let page = room.page_at("/map?words").await;
        let letters = |number| wish_says(&page, number).matches('ă').count();
        assert_eq!(letters(1), 80);
        for number in [2, 3] {
            assert!((70..=80).contains(&letters(number)), "wish {number}");
            assert!(wish_says(&page, number).contains('…'), "wish {number}");
        }
        assert!(!wish_says(&page, 1).contains('…'));
    });
}
