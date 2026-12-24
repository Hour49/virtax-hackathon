//! How many people use what. It is a number, and never who.

use crate::room::{MapRoom, Says, says, wish_says, without_build};
use crate::stage::play;
use crate::wood::{branches, build_of, by_itself};
use yours_core::serves::AppVersion;
use yours_testkit::build::{built, wish};

async fn with(people: Says<Vec<(AppVersion, usize)>>) -> MapRoom {
    let room = MapRoom::new().await;
    for id in ["a", "b", "c"] {
        room.adds(&built(id)).await;
    }
    *room.script.people.lock().unwrap() = people;
    room
}

#[test]
fn a_branch_is_thicker_the_more_people_use_it() {
    play(async {
        let people = vec![(AppVersion::Main, 131), (wish("a"), 1), (wish("b"), 24)];
        let page = with(Says::This(people)).await.tree().await;
        let found = branches(&page);
        let numbers: Vec<_> = found
            .values()
            .map(|one| one.people.clone().unwrap())
            .collect();
        assert_eq!(numbers, ["1", "24", "0"]);
        assert!(found[&2].width > found[&1].width);
        assert!(
            found[&2].width < 24.0 * found[&1].width,
            "it covers the others"
        );
        assert_eq!(
            found[&3].width, found[&1].width,
            "nobody must not mean invisible"
        );
        assert!(says(&page, "#main-app").unwrap().contains("131 people"));
        assert!(wish_says(&page, 1).contains("1 person uses it."));
        assert!(wish_says(&page, 2).contains("24 people use it."));
        assert!(wish_says(&page, 3).contains("Nobody uses it now."));
    });
}

/// Right after a switch some rows can still name the old build.
#[test]
fn people_on_two_builds_of_a_wish_count_together() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&without_build(&built("a"))).await;
        room.adds(&build_of("a", "a-2", "release-2")).await;
        room.went_to(2, vec![("a", by_itself().row("a", "a-2"))])
            .await;
        room.is_live("release-2");
        let people = vec![(wish("a"), 2), (wish("a-2"), 3)];
        *room.script.people.lock().unwrap() = Says::This(people);
        let found = branches(&room.tree().await);
        assert_eq!(found[&1].people.as_deref(), Some("5"));
    });
}

#[test]
fn without_an_answer_it_says_so_and_the_tree_is_still_there() {
    play(async {
        for people in [Says::Fails, Says::Hangs] {
            let page = with(people).await.tree().await;
            let found = branches(&page);
            assert_eq!(found.len(), 3);
            for (number, branch) in &found {
                assert_eq!(branch.people, None);
                assert_eq!(branch.width, found[&1].width);
                let words = wish_says(&page, *number);
                assert!(
                    words.contains("We don't know how many people use it."),
                    "{words}"
                );
            }
            let main = says(&page, "#main-app").unwrap();
            assert!(
                main.contains("unknown") && !main.contains("0 people"),
                "{main}"
            );
        }
    });
}
