//! A mark of the wish belongs to one record, in whatever shape a page shows them. The tests of `pages` have rows that
//! hold all of a record. Here a part of it stands somewhere else.

use crate::support::Said::{Failed, Same};
use crate::support::*;

/// How a page shows one task. `NAME` is its name, `MARK` is what one side adds at one of them, `LINE` and `EMPTY` are
/// lines that it takes away there, and `NEW` is what the other side changes in each.
const SHARED_PARTS: &str = "
the name in a header | <article NEW><header>NAME</header><p>Do it.</p>MARK</article>
the mark in a header | <article NEW><header>Task MARK</header><p>NAME</p></article>
only headers | <header NEW>NAME</header>MARK
a menu in each row | <div NEW><nav><a href='/task?of=NAME'>Open</a></nav>MARK</div>
";

/// The name doesn't stand around the rest of the task here. So all but the name is as at the other tasks.
const FLAT: &str = "
below a line | <h2 NEW>NAME</h2><p>Open</p>MARK
between two lines | <h2 NEW>NAME</h2><p>Open</p>MARK<p>7a</p>
in the first of two lines | <h2 NEW>NAME</h2><p>Open MARK</p><p>7a</p>
the first of two lines is gone | <h2 NEW>NAME</h2>LINE<p>7a</p>
in a line that is empty at the others | <h2 NEW>NAME</h2><p>MARK</p><p>7a</p>
an empty line is gone | <h2 NEW>NAME</h2>EMPTY<p>7a</p>
above the name | <hr>MARK<h2 NEW>NAME</h2><p>Open</p>
the name comes last | <p>Open</p>MARK<p>7a</p><h2 NEW>NAME</h2>
a picture and no name | <img src='/NAME.png' NEW><p>Open</p>MARK<p>7a</p>
a header, and two lines below it | <header NEW>NAME</header><p>Open</p>MARK<p>7a</p>
a word before two others | NAME: <i NEW>open</i>MARK, <i>7a</i><br>
a link and a button | <a href='/task?of=NAME' NEW>Open</a><button>Hide</button>MARK<hr>
";

/// The tasks in the old app and in the new one.
const ORDERS: [[&[&str]; 2]; 8] = [
    [&["Map", "Poem"], &["Map", "Poem"]],
    [&["Map", "Poem"], &["Poem", "Map"]],
    [&["Map", "Poem"], &["Poem"]],
    [&["Map", "Poem"], &["Poem", "Essay"]],
    [&["Map", "Poem"], &["Essay", "Map", "Poem"]],
    [&["Map", "Poem", "Trip"], &["Trip", "Map", "Poem"]],
    [&["Map", "Poem", "Trip"], &["Poem", "Trip", "Map"]],
    [&["Map", "Poem", "Trip"], &["Trip", "Poem", "Map"]],
];

fn list(shape: &str, tasks: &[&str], marked: &str, new: &str) -> String {
    let task = |task: &&str| {
        let mark = if *task == marked { "<b>Soon</b>" } else { "" };
        let line = |line| if *task == marked { "" } else { line };
        let shown = shape.replace("NAME", task).replace("MARK", mark);
        let shown = shown.replace("LINE", line("<p>Open</p>"));
        shown.replace("EMPTY", line("<p></p>")).replace("NEW", new)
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

#[test]
fn a_mark_stays_with_its_record_in_a_flat_list() {
    check(FLAT);
}

/// If the tasks are sorted and the lines change too, one line can be there several times before or after. A, A+, B, and a
/// version with the mark at another task.
const ONE_OF_SEVERAL: &str = "
only in the old app | <h2>Map</h2><p>Open</p><p>7a</p><p>1</p><p>2</p><p>3</p><h2>Poem</h2><p>Open</p><p>7a</p> \
    | <h2>Map</h2><p>Open</p><b>Soon</b><p>7a</p><p>1</p><p>2</p><p>3</p><h2>Poem</h2><p>Open</p><p>7a</p> \
    | <h2>Poem</h2><p>Open</p><p>7a</p><h2>A map</h2><p>Done</p><p>7b</p><p>1</p><p>2</p><p>3</p> \
    | <h2>Poem</h2><p>Open</p><b>Soon</b><p>7a</p><h2>A map</h2><p>Done</p><p>7b</p><p>1</p><p>2</p><p>3</p>
only in the new one | <h2>Map</h2><p>Open</p><h2>Poem</h2><p>Done</p> \
    | <h2>Map</h2><p>Open</p><b>Soon</b><h2>Poem</h2><p>Done</p> \
    | <h2>Trip</h2><p>Open</p><h2>Poem</h2><p>Done</p><h2>Map</h2><p>Open</p> \
    | <h2>Trip</h2><p>Open</p><b>Soon</b><h2>Poem</h2><p>Done</p><h2>Map</h2><p>Open</p>
";

#[test]
fn a_line_that_is_there_several_times_says_nothing_about_its_task() {
    for [name, a, a_plus, b, b_plus] in rows(ONE_OF_SEVERAL) {
        assert_ne!(said(&mains(a, a_plus, b, b_plus)), Same, "{name}");
        assert_ne!(said(&mains(a, b, a_plus, b_plus)), Same, "{name}");
    }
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
