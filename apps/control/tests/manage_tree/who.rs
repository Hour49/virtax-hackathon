//! The same rules as for the map: who sees it, and what it never shows.

use crate::browser::{MANAGE, NASTY};
use crate::room::{MapRoom, OWNER, fork, says, wish_says};
use crate::stage::{ANA, play};
use crate::wood::{TREE, by_itself};
use yours_core::machine::MachineState;
use yours_core::text::Text;
use yours_core::version::VersionRecord;
use yours_testkit::build::{built, version};
use yours_testkit::ledger::{LedgerCall, LedgerFault};

#[test]
fn for_everybody_else_there_is_no_such_page() {
    play(async {
        let room = MapRoom::new().await;
        let mut owner = room.person(OWNER).await;
        assert_eq!(owner.open(MANAGE, TREE).await.status, 200);
        let mut ana = room.person(ANA).await;
        let unknown = ana.open(MANAGE, "/map/of-nobody").await;
        room.ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        for path in [TREE, "/map/tree?still", "/map/tree?words", "/map/tree?grow"] {
            let page = ana.open(MANAGE, path).await;
            assert_eq!((page.status, page.text()), (404, unknown.text()), "{path}");
        }
        assert_eq!(room.ledger.faults.left(), 1, "something was read for her");
    });
}

#[test]
fn it_only_reads_so_nothing_can_be_sent_to_it() {
    play(async {
        let room = MapRoom::new().await;
        let mut owner = room.person(OWNER).await;
        let page = owner.open(MANAGE, TREE).await;
        assert_eq!(page.status, 200);
        assert!(
            page.all("form:not([action=\"/sign-out\"])", "action")
                .is_empty()
        );
        let sent = owner.post(MANAGE, TREE, &[("still", "yes")]);
        assert_eq!(owner.send(sent).await.status, 404);
        for path in ["/map/tree/", "/map/trees", "/map/tree/1"] {
            assert_eq!(owner.open(MANAGE, path).await.status, 404, "{path}");
        }
    });
}

#[test]
fn if_the_ledger_fails_there_is_a_page_that_says_so() {
    play(async {
        let room = MapRoom::new().await;
        let mut owner = room.person(OWNER).await;
        room.ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        let page = owner.open(MANAGE, TREE).await;
        assert_eq!(page.status, 502);
        assert!(page.all("svg", "data-tree").is_empty());
    });
}

#[test]
fn it_shows_no_names_no_ids_and_no_words_unless_the_owner_asks() {
    play(async {
        let room = MapRoom::new().await;
        let words = format!("Show Dorian's marks {NASTY}");
        let row = VersionRecord {
            id: version("id-of-version"),
            words: Text::new(words.clone()).unwrap(),
            ..built("a")
        };
        room.adds(&row).await;
        room.adds_machine(&fork(
            "id-of-machine",
            "id-of-version",
            MachineState::Running,
        ))
        .await;
        let went = by_itself().row("id-of-version", "id-of-next");
        room.went_to(2, vec![("id-of-version", went)]).await;
        for path in [TREE, "/map/tree?still", "/map/tree?grow", "/map/tree?words"] {
            // `Browser` has checked that the words became no markup.
            let page = room.page_at(path).await;
            for secret in ["pupil-1", "Ana M", "id-of-"] {
                assert!(!page.html.contains(secret), "{secret} on {path}");
            }
            let asked = path.contains("words");
            assert_eq!(page.html.contains("Dorian"), asked, "{path}");
            assert_eq!(wish_says(&page, 1).contains(&words), asked, "{path}");
        }
    });
}

#[test]
fn the_map_and_the_tree_lead_to_each_other_and_keep_the_words() {
    play(async {
        let room = MapRoom::new().await;
        for (path, link) in [
            ("/map", TREE),
            ("/map?words", "/map/tree?words"),
            (TREE, "/map"),
            ("/map/tree?words", "/map?words"),
            (TREE, "/map/tree?still"),
            (TREE, "/map/tree?words"),
            (TREE, "/map/tree?grow"),
            ("/map/tree?words", "/map/tree?grow&words"),
            ("/map/tree?grow", TREE),
        ] {
            let links = room.page_at(path).await.all("a", "href");
            assert!(links.contains(&link.to_owned()), "{link} on {path}");
        }
    });
}
