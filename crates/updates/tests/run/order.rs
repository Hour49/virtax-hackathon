//! Which version comes when, what each test is about, and what a try gets.

use crate::calls::Calls;
use crate::stage::{
    BREAKS_APP, BREAKS_PARENT, BROKEN, DIFFERS, DISTURBED, GOOD, HIDES, LOSES, NOT_USABLE, Now,
    Stage, TESTER, UNANSWERED, Wish, a_wish, another_page, id,
};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::files::MadeOf;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::updates::TryOrder;
use yours_core::ports::versions::LastFailure;
use yours_core::serves::AppVersion;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{BuiltOn, UpdateState};
use yours_testkit::build::{looks_for, person, release, renamed, wish};
use yours_testkit::run;

const fn child(tries: &'static [&'static str]) -> Wish {
    Wish {
        parent: "top",
        ..a_wish("child", &["pupil-1"], tries, Some(Safe))
    }
}

const fn top(tries: &'static [&'static str]) -> Wish {
    a_wish("top", &["pupil-2"], tries, Some(Unsafe))
}

fn orders(stage: &Stage) -> Vec<(String, u8)> {
    let orders = stage.builds.orders().into_iter();
    orders
        .map(|order| (order.old.id.to_string(), order.number))
        .collect()
}

#[test]
fn the_parent_comes_first_and_its_child_is_built_on_the_new_one() {
    let stage = Stage::new(&[top(&[BROKEN, GOOD]), child(&[GOOD])]);
    let program = stage.updates();
    assert!(stage.check(&program));
    let expected = [("top", 1), ("top", 2), ("child", 1)];
    assert_eq!(
        orders(&stage),
        expected.map(|(id, number)| (id.to_owned(), number))
    );
    let orders = stage.builds.orders();
    let base = run(stage.ledger.base(&release("release-2"))).unwrap();
    let base = base.unwrap();
    for order in &orders[..2] {
        assert_eq!(order.parent.version, AppVersion::Main);
        assert_eq!(order.parent.on, BuiltOn::Release(release("release-2")));
        assert_eq!(order.parent.point, base.point);
    }
    let new = stage.candidate("top").unwrap();
    let parent = &orders[2].parent;
    assert_eq!(parent.version, wish(new.version.as_str()));
    assert_eq!(parent.on, BuiltOn::Version(new.build));
    let point = stage.version(new.version.as_str()).build.unwrap();
    assert_eq!(parent.point, point.clean_point);
    let versions: BTreeSet<_> = orders.iter().map(|order| &order.version).collect();
    assert_eq!(versions.len(), 3, "each try makes a version of its own");
}

type People = &'static [&'static str];

/// Whose wishes stand on each other: those of one person, on the one of somebody else, and of three. It changes
/// nothing.
const AUTHORS: [[People; 3]; 3] = [
    [&["pupil-1"], &["pupil-1"], &["pupil-1"]],
    [&["pupil-2"], &["pupil-1"], &["pupil-1"]],
    [&["pupil-3"], &["pupil-2"], &["pupil-1"]],
];

/// Nobody asks the machine of a wish for its files, so the order has all that they are made of. The build of the
/// version itself is in its row.
#[test]
fn both_sides_are_the_main_app_and_each_build_on_the_way() {
    const IDS: [&str; 3] = ["first", "second", "third"];
    for people in AUTHORS {
        let parents = ["main", IDS[0], IDS[1]];
        let wishes = [0, 1, 2].map(|place| Wish {
            parent: parents[place],
            ..a_wish(IDS[place], people[place], &[GOOD], Some(Safe))
        });
        let stage = Stage::new(&wishes);
        let main = |id: &str| {
            let base = run(stage.ledger.base(&release(id)));
            base.unwrap().unwrap().point
        };
        // The switch removes the old main app.
        let old_main = main("release-1");
        let before = IDS.map(|id| stage.version(id).build.unwrap());
        let program = stage.updates();
        assert!(stage.check(&program));
        let after = IDS.map(|id| {
            let new = stage.candidate(id).unwrap().version;
            stage.version(new.as_str()).build.unwrap()
        });
        let orders = stage.builds.orders();
        assert_eq!(orders.len(), 3);
        for (place, order) in orders.iter().enumerate() {
            let old = MadeOf {
                main: old_main.clone(),
                builds: before[..place].to_vec(),
            };
            let new = MadeOf {
                main: main("release-2"),
                builds: after[..place].to_vec(),
            };
            assert_eq!(order.old_parent, Some(old), "{people:?}: {}", IDS[place]);
            assert_eq!(order.parent.made_of, new, "{people:?}: {}", IDS[place]);
        }
    }
}

/// The tries know which build of the parent has passed. If its row has another one, the child would say that it is built on
/// the one and stand on the other. So it waits, and that costs no go.
#[test]
fn nothing_is_built_on_another_build_than_the_one_that_passed() {
    let stage = Stage::new(&[top(&[GOOD]), child(&[GOOD])]);
    let program = stage.program();
    stage.begins(&program);
    while stage.times_asked("records of pupil-2 in top") == 0 {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    let new = stage.candidate("top").unwrap();
    let has = |hash: BuildHash| {
        let id = new.version.as_str();
        stage.change_version(id, |row| row.build.as_mut().unwrap().hash = hash);
    };
    has(BuildHash(Hash::of(b"another build")));
    for _ in 0..3 {
        assert!(!program.why_not_now().is_empty());
        assert_eq!(orders(&stage), [("top".to_owned(), 1)]);
        assert_eq!(stage.goes("child"), 0, "it is given back");
    }
    has(new.build.clone());
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "child, new");
}

/// The first worlds of a version come after the last ones of the version before are gone.
#[test]
fn one_version_is_tested_at_a_time() {
    let stage = Stage::new(&[
        top(&[GOOD]),
        child(&[GOOD]),
        a_wish("other", &["pupil-3"], &[GOOD], None),
    ]);
    stage.updates();
    let versions = stage.asked().into_iter().filter_map(|asked| {
        let on = asked.split(" on ").nth(1);
        on.map(ToOwned::to_owned)
    });
    let mut order: Vec<_> = versions.collect();
    order.dedup();
    let first = order.remove(0);
    assert_eq!(first, "main");
    let all: BTreeSet<_> = order.iter().collect();
    assert_eq!(all.len(), order.len(), "they are mixed: {order:?}");
    assert_eq!(all.len(), 3);
    let place = |id: &str| order.iter().position(|one| one == id);
    assert!(place("top") < place("child"));
}

#[test]
fn a_child_waits_when_its_parent_does_not_make_it() {
    let stage = Stage::new(&[top(&[BROKEN; 3]), child(&[GOOD])]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert!(orders(&stage).iter().all(|(id, _)| id == "top"));
    assert_eq!(stage.uses("pupil-1"), "child, old");
    assert_eq!(stage.uses("pupil-2"), "main");
}

/// Its own check, that of its parent and the owner's one. The parent has no such parent. And its own check once
/// more, in the app that it is built on, where the wish is missing.
#[test]
fn a_new_version_has_to_pass_every_test() {
    let stage = Stage::new(&[top(&[GOOD]), child(&[GOOD])]);
    stage.updates();
    let asked: BTreeSet<_> = stage.asked().into_iter().collect();
    let expected = [
        "the owner's check on main",
        "the new app with itself",
        "check of top on top",
        "the owner's check on top",
        "check of top without it, in main",
        "comparison of top with main",
        "records of pupil-2 in top",
        "check of child on child",
        "check of top on child",
        "the owner's check on child",
        "check of child without it, in top",
        "comparison of child with top",
        "records of pupil-1 in child",
    ];
    assert_eq!(asked, expected.map(ToOwned::to_owned).into());
    assert_eq!(stage.asked().len(), expected.len(), "nothing twice");
}

#[test]
fn each_test_alone_can_make_a_try_fail() {
    for fault in [
        BROKEN,
        BREAKS_PARENT,
        BREAKS_APP,
        DIFFERS,
        LOSES,
        NOT_USABLE,
    ] {
        let tries: &'static [&'static str] = vec![fault; 3].leak();
        let stage = Stage::new(&[top(&[GOOD]), child(tries)]);
        let program = stage.updates();
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "child, old", "it {fault}");
        assert_eq!(stage.uses("pupil-2"), "top, new");
        assert_eq!(orders(&stage).len(), 4, "it {fault}");
    }
}

/// A wish that puts a message away is a good one, although the owner's check looks for that message, and the
/// check of its parent too. So no check of a wish shares its world with another check. Here a wish stands on
/// two others, because the checks of these two can disturb each other as well.
#[test]
fn a_check_leaves_nothing_behind_for_the_next_one() {
    let on = |id, parent, people, tries| Wish {
        parent,
        ..a_wish(id, people, tries, Some(Unsafe))
    };
    for tries in [&[HIDES; 3], &[DISTURBED; 3]] {
        let stage = Stage::new(&[
            on("first", "main", &["pupil-1"], tries),
            on("second", "first", &["pupil-2"], tries),
            on("third", "second", &["pupil-3"], tries),
        ]);
        let program = stage.updates();
        assert!(stage.check(&program));
        for (name, id) in [
            ("pupil-1", "first"),
            ("pupil-2", "second"),
            ("pupil-3", "third"),
        ] {
            assert_eq!(stage.uses(name), format!("{id}, new"), "it {}", tries[0]);
        }
        assert_eq!(orders(&stage).len(), 3, "one try for each");
    }
}

/// The people of the version, and nobody else. Each in a copy of their own.
#[test]
fn the_records_of_everybody_who_uses_it_are_looked_for() {
    let people = &["pupil-1", "pupil-2", "pupil-3"];
    let stage = Stage::new(&[a_wish("steps", people, &[GOOD], None)]);
    stage.updates();
    for name in people {
        let what = format!("records of {name} in steps");
        assert_eq!(stage.times_asked(&what), 1);
        assert_eq!(stage.uses(name), "steps, new");
    }
}

/// The check is about somebody else, so it can pass although the version works for nobody but them.
#[test]
fn whoever_made_the_wish_uses_it_in_the_comparison() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-3", "pupil-1"], &[GOOD], None)]);
    stage.updates();
    assert_eq!(stage.uses("pupil-3"), "steps, new");
    let players = [person("pupil-3"), person(TESTER)];
    assert_eq!(stage.four_way.players(), [players]);
}

/// What the ledger keeps is what the next try gets. The reason names no page text and no expectation.
#[test]
fn the_next_try_gets_the_reason() {
    let reason = |fault: &'static str| -> TryOrder {
        let tries: &'static [&'static str] = vec![fault, GOOD].leak();
        let stage = Stage::new(&[top(&[GOOD]), child(tries)]);
        stage.updates();
        assert_eq!(stage.uses("pupil-1"), "child, new", "it {fault}");
        let mut orders = stage.builds.orders();
        assert_eq!(orders[1].last_failure, None);
        orders.remove(2)
    };
    for fault in [
        BROKEN,
        BREAKS_PARENT,
        BREAKS_APP,
        DIFFERS,
        LOSES,
        NOT_USABLE,
    ] {
        let order = reason(fault);
        assert_eq!((order.old.id, order.number), (id("child"), 2));
        let why = order.last_failure.unwrap();
        match fault {
            BROKEN => assert!(matches!(why, LastFailure::CheckFailed(_)), "{why:?}"),
            DIFFERS => assert_eq!(why, another_page()),
            NOT_USABLE => assert!(matches!(why, LastFailure::NotUsable { .. }), "{why:?}"),
            _ => {
                let LastFailure::OtherTest { why } = why else {
                    panic!("it {fault}: {why:?}");
                };
                assert!(!why.is_empty());
                // A page, or the name of a real person.
                assert!(!why.contains("What the page showed"), "{why}");
                assert!(!why.contains("pupil-1"), "{why}");
            }
        }
    }
}

/// What each of these tries hears of the ones before. The last one passes.
fn heard(tries: &'static [&'static str]) -> Vec<Option<LastFailure>> {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, None)]);
    stage.updates();
    assert_eq!(stage.uses("pupil-1"), "steps, new", "{tries:?}");
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), tries.len(), "{tries:?}: each one counts once");
    orders.into_iter().map(|order| order.last_failure).collect()
}

/// That there was no answer is nothing that the AI can repair, so the next question names what this one has named.
#[test]
fn after_a_try_without_an_answer_the_next_one_hears_what_went_wrong_before() {
    for fault in [BROKEN, DIFFERS, NOT_USABLE] {
        let heard = heard(vec![fault, UNANSWERED, GOOD].leak());
        assert!(heard[1].is_some(), "it {fault}");
        assert_eq!(heard[2], heard[1], "it {fault}");
    }
}

/// Nothing has gone wrong with the change so far. What does go wrong later is heard as always.
#[test]
fn a_question_without_an_answer_is_no_failure_of_the_change() {
    assert_eq!(heard(&[UNANSWERED, UNANSWERED, GOOD]), [None, None, None]);
    let heard = heard(&[UNANSWERED, BROKEN, GOOD]);
    assert_eq!(heard[1], None);
    let is_check = matches!(heard[2], Some(LastFailure::CheckFailed(_)));
    assert!(is_check, "{heard:?}");
}

/// An update before this one left the version on its old release, and then that release went away. So
/// nobody has the app without the wish any more.
#[test]
fn a_version_from_before_the_last_release_has_no_old_parent() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.change_version("steps", |record| {
        record.build.as_mut().unwrap().release = release("release-0");
    });
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.builds.orders()[0].old_parent, None);

    let stage = Stage::new(&[top(&[GOOD]), child(&[GOOD])]);
    let base = run(stage.ledger.base(&release("release-1"))).unwrap();
    let main = base.unwrap().point;
    let parent = stage.version("top").build.unwrap();
    stage.updates();
    let sides = stage.builds.orders().into_iter();
    let sides: Vec<_> = sides.map(|order| order.old_parent.unwrap()).collect();
    let made_of = |builds| MadeOf {
        main: main.clone(),
        builds,
    };
    assert_eq!(sides, [made_of(vec![]), made_of(vec![parent])]);
}

/// The other wish still has its clean point. But the main app under it is gone, and its machine could say anything. The
/// update goes on, and the AI is asked in the first try.
#[test]
fn a_wish_on_a_wish_from_before_the_last_release_has_none_either() {
    // Both were left behind. The second case can't happen, and it must not give a shorter chain.
    for left_behind in [&["top", "child"][..], &["top"][..]] {
        let stage = Stage::new(&[top(&[GOOD]), child(&[GOOD])]);
        for id in left_behind {
            stage.change_version(id, |record| {
                record.build.as_mut().unwrap().release = release("release-0");
            });
        }
        let program = stage.updates();
        assert!(stage.check(&program));
        let orders = stage.builds.orders();
        let has_none = |order: &TryOrder| (order.old.id.to_string(), order.old_parent.is_none());
        let expected = [("top".to_owned(), true), ("child".to_owned(), true)];
        assert_eq!(
            orders.iter().map(has_none).collect::<Vec<_>>(),
            expected,
            "{left_behind:?}"
        );
    }
}

/// Each call of the ledger fails once, up to the order for the child. Whoever takes that for something that is gone
/// pays for a question that nobody needs.
#[test]
fn a_ledger_that_fails_is_no_old_side_that_is_gone() {
    for fails in 1.. {
        let stage = Stage::new(&[top(&[GOOD]), child(&[GOOD])]);
        let program = stage.program();
        stage.begins(&program);
        while stage.record().state != UpdateState::Migrated {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        let ledger = Arc::new(Calls::new(stage.ledger.open_again(), fails));
        let program = stage.start_on(Arc::default(), ledger.clone(), None);
        for _ in 0..100 {
            if stage.builds.orders().len() == 2 {
                break;
            }
            run(program.updates.go_on());
        }
        let orders = stage.builds.orders();
        assert_eq!(orders.len(), 2, "call {fails}");
        let has_all = orders.iter().all(|order| order.old_parent.is_some());
        assert!(has_all, "call {fails}: {orders:?}");
        if !ledger.has_failed() {
            return;
        }
    }
}

/// What an update before this one has put into the check stays in it. No update uses the list of its own release yet.
#[test]
fn a_try_gets_the_check_of_the_old_build_with_its_new_labels() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.change_version("steps", |record| {
        let build = record.build.as_mut().unwrap();
        build.check = renamed(&looks_for(&build.check, "Colour"), "Colour", "Shade");
    });
    let old = stage.version("steps").build.unwrap();
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.builds.orders()[0].check, old.check);
}

/// The AI is busy. That is no try, and the same one comes again, however often.
#[test]
fn a_try_that_cannot_begin_now_costs_nothing() {
    use yours_testkit::updates::Makes;
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.builds.plan(&id("steps"), 1, Makes::Ours);
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..4 {
        assert!(!program.why_not_now().is_empty());
    }
    stage.builds.plan(&id("steps"), 1, Makes::CarriedOver);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 5);
    assert!(orders.iter().all(|order| *order == orders[0]));
}

/// A person who starts to use a version during the tests goes on with it. What they saved is newer than
/// the copy, as everything is that anybody saves from then on.
#[test]
fn somebody_who_joins_during_the_tests_is_tested_too() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    while stage.candidate("steps").is_none() {
        run(program.updates.go_on());
    }
    let who = yours_testkit::build::person("pupil-2");
    stage.joined_later.lock().unwrap().insert(who);
    stage.moves("pupil-2", "steps");
    assert!(stage.saves("pupil-2", "steps", "kept"));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.times_asked("records of pupil-2 in steps"), 1);
    assert_eq!(stage.uses("pupil-2"), "steps, new");
}
