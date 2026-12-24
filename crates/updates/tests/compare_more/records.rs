//! A mark of the wish belongs to one record, in whatever shape a page shows them. The tests of `pages` have rows that
//! hold all of a record. Here a part of it stands somewhere else.

use crate::support::Said::{Failed, Same};
use crate::support::*;

/// How a page shows one task. `NAME` is its name, `MARK` is what one side adds at one of them, and `NEW` is what the
/// other side changes in each.
const SHARED_PARTS: &str = "
the name in a header | <article NEW><header>NAME</header><p>Do it.</p>MARK</article>
the mark in a header | <article NEW><header>Task MARK</header><p>NAME</p></article>
only headers | <header NEW>NAME</header>MARK
a menu in each row | <div NEW><nav><a href='/task?of=NAME'>Open</a></nav>MARK</div>
";

/// The tasks in the old app and in the new one.
const ORDERS: [[&[&str]; 2]; 7] = [
    [&["Map", "Poem"], &["Map", "Poem"]],
    [&["Map", "Poem"], &["Poem", "Map"]],
    [&["Map", "Poem"], &["Poem", "Essay"]],
    [&["Map", "Poem"], &["Essay", "Map", "Poem"]],
    [&["Map", "Poem", "Trip"], &["Trip", "Map", "Poem"]],
    [&["Map", "Poem", "Trip"], &["Poem", "Trip", "Map"]],
    [&["Map", "Poem", "Trip"], &["Trip", "Poem", "Map"]],
];

fn list(shape: &str, tasks: &[&str], marked: &str, new: &str) -> String {
    let task = |task: &&str| {
        let mark = if *task == marked { "<b>Soon</b>" } else { "" };
        let shown = shape.replace("NAME", task).replace("MARK", mark);
        shown.replace("NEW", new)
    };
    tasks.iter().map(task).collect()
}

/// The wish marks Map, and the release sorts the tasks or changes each. Then the other way round.
fn check(shapes: &'static str) {
    let changes = ORDERS
        .iter()
        .flat_map(|orders| [(orders, ""), (orders, "class=new")]);
    for [name, shape] in rows(shapes) {
        for ([old, now], new) in changes.clone() {
            let marks = list(shape, old, "Map", "");
            let (a, sorts) = (list(shape, old, "", ""), list(shape, now, "", new));
            let sides = [(&marks, &sorts), (&sorts, &marks)];
            for (marked, (wish, release)) in
                now.iter().flat_map(|task| sides.map(|sides| (task, sides)))
            {
                if a == sorts {
                    continue;
                }
                let found = said(&mains(&a, wish, release, &list(shape, now, marked, new)));
                let is_right = match (*marked, old == now) {
                    ("Map", true) => found == Same,
                    // It is right, but often nobody can know that.
                    ("Map", false) => !matches!(found, Failed(_)),
                    _ => found != Same,
                };
                assert!(
                    is_right,
                    "{name}, {now:?} {new}, the mark at {marked}: {found:?}"
                );
            }
        }
    }
}

#[test]
fn a_mark_stays_with_its_record_if_a_shared_part_is_in_it() {
    check(SHARED_PARTS);
}

/// The list of shared parts can find an element in two ways. Its first line counts, also if that one finds several.
#[test]
fn a_part_that_two_selectors_find_is_not_lost() {
    let row = |name: &str, more: &str| {
        format!("<article><header>{name}</header><p>Do it.</p>{more}</article>")
    };
    let mark = "<b>Soon</b>";
    let (a, a_plus) = (
        row("Map", "") + &row("Poem", ""),
        row("Map", mark) + &row("Poem", ""),
    );
    let (b, b_plus) = (
        row("Poem", "") + &row("Map", ""),
        row("Poem", mark) + &row("Map", ""),
    );
    let mut input = mains(&a, &a_plus, &b, &b_plus);
    input.shared_parts.push("article > :first-child".into());
    assert_ne!(said(&input), Same);
}
