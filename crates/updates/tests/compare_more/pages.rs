//! Which item was changed, what both changed, and what else counts on a page.

use crate::support::Said::{Failed, Person, Same};
use crate::support::*;

const DIFFERENT: Said = Person(Look::LooksDifferent);
const WRONG: Said = Failed(Fault::Content);

/// The lines have a name, A, A+, B and B+.
fn check(table: &'static str, verdict: Said) {
    for [name, a, a_plus, b, b_plus] in rows(table) {
        let found = said(&mains(a, a_plus, b, b_plus));
        assert_eq!(found, verdict, "{name}");
    }
}

/// Of two equal items one is gone or new, and nobody can say which one. So nobody knows what is right beside it.
const EQUAL_ITEMS: &str = "
the second line is gone | <hr><hr> | <hr> | <hr><p>Poem</p><hr> | <hr><p>Poem</p>
or the first one | <hr><hr> | <hr> | <hr><p>Poem</p><hr> | <p>Poem</p><hr>
the same inside of an element | <div><hr><hr></div> | <div><hr></div> \
    | <div><hr><p>Poem</p><hr></div> | <div><hr><p>Poem</p></div>
something else comes with it | <hr><hr> | <hr><b>7a</b> | <hr><p>Poem</p><hr> | <hr><p>Poem</p><b>7a</b>
a new line where a text was, or at the end | <p>A</p><hr> | <p>A</p><b>Poem</b><hr> | <hr><hr> | <hr><b>Poem</b><hr>
the same with an empty line | <p></p><hr> | <p></p><b>Poem</b><hr> | <hr><hr> | <hr><b>Poem</b><hr>
a new line above the new task | <hr> | <hr><hr> | <p>Poem</p><hr> | <hr><p>Poem</p><hr>
two tasks with one title | <li>Map</li><li>Map</li> | <li>Map</li> \
    | <li>Map</li><li>Map, 7b</li> | <li>Map, 7b</li>
now there are two, and a line | <li>Map</li> | <li>Map, soon</li> \
    | <li>Map</li><li>Map</li><hr> | <li>Map, soon</li><li>Map</li><hr>
";

/// What has an ID is known by it.
const WITH_IDS: &str = "
two tasks with one title | <li id=a>Map</li><li id=b>Map</li> | <li id=b>Map</li> \
    | <li id=a>Map</li><li id=b>Map, 7b</li> | <li id=b>Map, 7b</li>
a new task in front of others that both change \
    | <li id=a><b>24 Dec</b></li><li id=b><b>29 Dec</b></li> \
    | <li id=a><b>tomorrow</b></li><li id=b><b>in 6 days</b></li> \
    | <li id=c>Poem</li><li id=a><b>24 Dec</b>7a</li><li id=b><b>29 Dec</b>7a</li> \
    | <li id=c>Poem</li><li id=a><b>tomorrow</b>7a</li><li id=b><b>in 6 days</b>7a</li>
";

#[test]
fn an_id_says_which_of_two_equal_items_was_changed() {
    check(EQUAL_ITEMS, DIFFERENT);
    check(WITH_IDS, Same);
}

/// A row of a list of tasks. As in `pages/submissions.php` of the class app, only its link says which task it is.
fn row(class: &str, task: &str, more: &str) -> String {
    format!("<li{class}><a href='/submissions?assignment={task}'>Class 7a · {task}</a>{more}</li>")
}

/// The wish says at one task that all have handed in. The release changes each row, and some releases sort them in
/// another way too. Then the place of a row doesn't say which one it was.
#[test]
fn a_mark_at_another_record_is_never_the_same() {
    let done = "<b>All handed in</b>";
    let list = |class: &str, tasks: &[&str], marked: &str| {
        let more = |task: &str| if task == marked { done } else { "" };
        let rows = tasks.iter().map(|task| row(class, task, more(task)));
        rows.collect::<String>()
    };
    let new = " class=row";
    for (old, now, marked, verdict) in [
        (&["Map", "Poem"][..], &["Map", "Poem"][..], "Map", Same),
        (&["Map", "Poem"], &["Map", "Poem"], "Poem", DIFFERENT),
        // They have changed places. Which one of the two has moved?
        (&["Map", "Poem"], &["Poem", "Map"], "Poem", DIFFERENT),
        (&["Map", "Poem"], &["Poem", "Map"], "Map", DIFFERENT),
        // Here it was the last one, and it is the first one now.
        (
            &["Map", "Poem", "Trip"],
            &["Trip", "Map", "Poem"],
            "Map",
            Same,
        ),
        (
            &["Map", "Poem", "Trip"],
            &["Trip", "Map", "Poem"],
            "Trip",
            DIFFERENT,
        ),
        (
            &["Map", "Poem", "Trip"],
            &["Trip", "Map", "Poem"],
            "Poem",
            DIFFERENT,
        ),
        // The new app doesn't show this task any more, or another one before it.
        (&["Map", "Poem"], &["Poem", "Essay"], "Poem", DIFFERENT),
        (&["Map", "Poem"], &["Essay", "Poem"], "Essay", DIFFERENT),
        (
            &["Map", "Poem"],
            &["Essay", "Map", "Poem"],
            "Essay",
            DIFFERENT,
        ),
        (&["Map", "Poem"], &["Essay", "Map", "Poem"], "Map", Same),
    ] {
        let (a, a_plus) = (list("", old, ""), list("", old, "Map"));
        let found = said(&mains(
            &a,
            &a_plus,
            &list(new, now, ""),
            &list(new, now, marked),
        ));
        assert_eq!(found, verdict, "{now:?}: {marked}");
    }
}

/// The same with other ways to change a record: `W` is what the wish adds, and nothing in the other worlds.
const ANOTHER_RECORD: &str = "
the text of each row is new | <li>MapW</li><li>Poem</li> | <li>7a: PoemW</li><li>7a: Map</li>
a line between them | <li>MapW</li><hr><li>Poem</li> | <li>7a PoemW</li><hr><li>7a Map</li>
a button | <li><a href='/task?id=1'>Map</a>W</li><li><a href='/task?id=2'>Poem</a></li> \
    | <li class=x><a href='/task?id=2'>Poem</a>W</li><li class=x><a href='/task?id=1'>Map</a></li>
a line below a task | <li>Map</li>W<li>Poem</li> | <li>7a Poem</li>W<li>7a Map</li>
below the last one | <li>Map</li><li>Poem</li>W | <li>7a Poem</li><li>7a Map</li>W
above the first one | W<li>Map</li><li>Poem</li> | W<li>7a Poem</li><li>7a Map</li>
below the last one, and nothing but the order is new | <li>Map</li><li>Poem</li>W | <li>Poem</li><li>Map</li>W
below one that is the first one now | <li>Map</li><li>Poem</li><li>Trip</li>W \
    | <li>7a Trip</li><li>7a Map</li><li>7a Poem</li>W
between two that stay, and another one stands there now | <li>Map</li><li>Poem</li>W<li>Trip</li> \
    | <li>Poem</li><li>7a Map</li>W<li>Trip</li>
the same, and it comes from below | <li>Trip</li>W<li>Poem</li><li>Map</li> \
    | <li>Trip</li>W<li>7a Map</li><li>Poem</li>
between two that stay, on the other side of it | <li>Map</li><li>Poem</li>W<li>Trip</li> \
    | <li>Poem</li>W<li>7a Map</li><li>Trip</li>
a pupil in a table | <table><tr><td>Ana<td>8<tr><td>Bo<td>5W<tr><td>Cy<td>9</table> \
    | <table><tr class=x><td>Cy<td>9<tr class=x><td>Ana<td>8W<tr class=x><td>Bo<td>5</table>
rows that have nothing in common with the old ones | <li>1W</li><li>2</li> | <li>OneW</li><li>Two</li>
rows that have as much in common with each of them | <li>Map 1W</li><li>Map 2</li> \
    | <li>Map AW</li><li>Map B</li>
one that another new one has more in common with | <li>Map 2W</li><hr><li>Map 1</li> \
    | <li>Map 1 AW</li><hr><li>Essay</li>
one that has more in common with another new one | <li>Map 1 2W</li><li>Map 1 3 4 5</li> \
    | <li>Poem 2W</li><li>Map 1 3 4 6</li>
one that is gone, and another one has its words now | <li>Map 1 2</li><li>Poem 3 4W</li> \
    | <li>Map 3 4W</li><li>Essay 5 6</li>
one that differs only in how often a word is there | <li>Star 1 2</li><li>Star Star 3 4W</li> \
    | <li>Star 3 4W</li><li>Star Star 5 6</li>
one whose own words are in two equal ones now | <li>Map 1 2</li><li>Poem 3 4W</li><li>Poem 5 6</li> \
    | <li>Map 3 4W</li><li>Poem 7 8</li><li>Poem 7 8</li><li>Map 9 10</li>
a number in the title is a day too | <li><b>Homework 6</b><i>Monday 6 January</i></li><li><b>Homework 7</b><i>Monday 6 January</i>W</li> \
    | <li><b>Homework 6</b><i>Tuesday 7 January</i>W</li><li><b>Homework 7</b><i>Tuesday 7 January</i></li>
the same with the third row, and one more element around both \
    | <li><p><b>Unit 6</b><i>6 May</i></p></li><li><p><b>Essay</b><i>6 May</i></p></li><li><p><b>Unit 7</b><i>6 May</i></p>W</li> \
    | <li><p><b>Unit 6</b><i>7 May</i></p>W</li><li><p><b>Essay</b><i>7 May</i></p></li><li><p><b>Unit 7</b><i>7 May</i></p></li>
the number is in a comment | <li><!-- task 6 -->6 May</li><li><!-- task 7 -->6 MayW</li> \
    | <li><!-- task 6 -->7 MayW</li><li><!-- task 7 -->7 May</li>
it is in an attribute of the element with the day | <li><b title='Unit 6'>6 May</b></li><li><b title='Unit 7'>6 May</b>W</li> \
    | <li><b title='Unit 6'>7 May</b>W</li><li><b title='Unit 7'>7 May</b></li>
one stands in a link in the heading, the other one in a link in the line below it \
    | <li><h2><a>Unit 6</a></h2><p><a>6 May</a></p></li><li><h2><a>Unit 7</a></h2><p><a>6 May</a></p>W</li> \
    | <li><h2><a>Unit 6</a></h2><p><a>7 May</a></p>W</li><li><h2><a>Unit 7</a></h2><p><a>7 May</a></p></li>
they are in attributes of two elements \
    | <li><b title='Unit 6'>Open</b><i title='6 May'>Day</i></li><li><b title='Unit 7'>Open</b><i title='6 May'>Day</i>W</li> \
    | <li><b title='Unit 6'>Open</b><i title='7 May'>Day</i>W</li><li><b title='Unit 7'>Open</b><i title='7 May'>Day</i></li>
the titles are in another element now | <li><b>Unit 6</b><i>6 May</i></li><li><b>Unit 7</b><i>6 May</i>W</li> \
    | <li><h3>Unit 6</h3><i>7 May</i>W</li><li><h3>Unit 7</h3><i>7 May</i></li>
titles and days are in other elements now, and nobody knows which is which \
    | <li><b>Unit 6</b><i>6 May</i><s>Open</s></li><li><b>Unit 7</b><i>6 May</i><s>Open</s>W</li> \
    | <li><em>7 May</em><u>Unit 6</u><s>Open</s>W</li><li><em>7 May</em><u>Unit 7</u><s>Open</s></li>
one element is gone and two are new, so nobody knows which one has the titles \
    | <li><b>Unit 6</b><i>6 May</i></li><li><b>Unit 7</b><i>6 May</i>W</li> \
    | <li><em>Next: Unit 7</em><h3>Unit 6</h3><i>7 May</i>W</li><li><em>Next: Unit 8</em><h3>Unit 7</h3><i>7 May</i></li>
the same, and only the day is as in another row | <li><b>Map</b><i>5 May</i></li><li><b>Poem</b><i>6 May</i>W</li> \
    | <li><em>7a</em><h3>Map</h3><i>6 May</i>W</li><li><em>7a</em><h3>Poem</h3><i>7 May</i></li>
the number of its title is gone, and there are as many as before, because it was a day too \
    | <li><b>Unit 4</b><i>Monday 5 May</i>W</li><li><b>Unit 6</b><i>Sunday 4 May</i></li> \
    | <li><b>Unit 4</b><i>Tuesday 6 May</i></li><li><b>Unit 6</b><i>Monday 5 May</i>W</li>
";

/// What stays in its place can change, and it is still known.
const THIS_RECORD: &str = "
by how often a word is there | <li>Marks 7 7 7W</li><li>Marks 7 8 9</li> \
    | <li class=x>Marks 7 7 7W</li><li class=x>Marks 7 8 9</li>
a word of one title is in the new label of all | <li>Map, deadline: 5W</li><li>Poem and song, deadline: 6</li> \
    | <li>Map, due date and time: 5W</li><li>Poem and song, due date and time: 6</li>
one of three is done now | <li>Map 1, openW</li><li>Poem 2, open</li><li>Trip 3, open</li> \
    | <li class=x>Map 1, doneW</li><li class=x>Poem 2, open</li><li class=x>Trip 3, open</li>
a line without words is nothing to belong to | <li>Map</li>W<hr><li>Poem</li><hr><li>Trip</li> \
    | <li>Trip</li><hr><li>Map</li>W<hr><li>Poem</li>
the text beside it is another one | <p>MapW</p> | <p>Map, 7aW</p>
another element has come for one, and nothing has moved | <p>Open</p>W<p>Open</p><div>7a</div> \
    | <p>Open</p>W<p>Open</p><ul>7a</ul>
a number in the title is a day too | <li><b>Homework 6</b><i>Monday 6 January</i></li><li><b>Homework 7</b><i>Monday 6 January</i>W</li> \
    | <li><b>Homework 6</b><i>Tuesday 7 January</i></li><li><b>Homework 7</b><i>Tuesday 7 January</i>W</li>
the same with the third row, and one more element around both \
    | <li><p><b>Unit 6</b><i>6 May</i></p></li><li><p><b>Essay</b><i>6 May</i></p></li><li><p><b>Unit 7</b><i>6 May</i></p>W</li> \
    | <li><p><b>Unit 6</b><i>7 May</i></p></li><li><p><b>Essay</b><i>7 May</i></p></li><li><p><b>Unit 7</b><i>7 May</i></p>W</li>
the number is in a comment | <li><!-- task 6 -->6 May</li><li><!-- task 7 -->6 MayW</li> \
    | <li><!-- task 6 -->7 May</li><li><!-- task 7 -->7 MayW</li>
one stands in a link in the heading, the other one in a link in the line below it \
    | <li><h2><a>Unit 6</a></h2><p><a>6 May</a></p></li><li><h2><a>Unit 7</a></h2><p><a>6 May</a></p>W</li> \
    | <li><h2><a>Unit 6</a></h2><p><a>7 May</a></p></li><li><h2><a>Unit 7</a></h2><p><a>7 May</a></p>W</li>
they are in attributes of two elements \
    | <li><b title='Unit 6'>Open</b><i title='6 May'>Day</i></li><li><b title='Unit 7'>Open</b><i title='6 May'>Day</i>W</li> \
    | <li><b title='Unit 6'>Open</b><i title='7 May'>Day</i></li><li><b title='Unit 7'>Open</b><i title='7 May'>Day</i>W</li>
the titles are in another element now | <li><b>Unit 6</b><i>6 May</i></li><li><b>Unit 7</b><i>6 May</i>W</li> \
    | <li><h3>Unit 6</h3><i>7 May</i></li><li><h3>Unit 7</h3><i>7 May</i>W</li>
only the text of the link is in another one | <li><a href=/map>Map</a><i>6 May</i></li><li><a href=/map>Poem</a><i>6 May</i>W</li> \
    | <li><a href=/map><u>Map</u></a><i>7 May</i></li><li><a href=/map><u>Poem</u></a><i>7 May</i>W</li>
";

#[test]
fn a_place_does_not_say_which_record_it_is() {
    for (table, verdict) in [(ANOTHER_RECORD, DIFFERENT), (THIS_RECORD, Same)] {
        for [name, wish, version] in rows(table) {
            for added in [
                "<b>Soon</b>",
                "<form method=post><button>Hide</button></form>",
            ] {
                let [a, a_plus] = ["", added].map(|added| wish.replace('W', added));
                let [b, b_plus] = ["", added].map(|added| version.replace('W', added));
                assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict, "{name}");
            }
        }
    }
}

/// The release moves every day by one, so the first row now has the day of the second one. The wish marks Poem.
#[test]
fn a_mark_does_not_go_to_the_row_that_took_over_the_words_of_its_own() {
    let list = |rows: [[&str; 3]; 2]| {
        let row = |[title, day, mark]: [&str; 3]| {
            format!("<tr><td>{title}</td><td>{day}</td>{mark}</tr>")
        };
        format!("<table><tbody>{}</tbody></table>", rows.map(row).concat())
    };
    let late = "<td>late</td>";
    let old = |mark| {
        list([
            ["Map", "Monday 5 January", ""],
            ["Poem", "Tuesday 6 January", mark],
        ])
    };
    let new = |map, poem| {
        list([
            ["Map", "Tuesday 6 January", map],
            ["Poem", "Wednesday 7 January", poem],
        ])
    };
    let found = said(&mains(&old(""), &old(late), &new("", ""), &new(late, "")));
    assert_eq!(found, DIFFERENT);
}

/// To know which row is which, we count for each word how many rows have it. Pages come from machines that nobody
/// trusts, so there is a limit. Above it nobody knows, and it is never the same.
#[test]
fn rows_with_too_much_in_common_are_for_a_person() {
    let list = |class: &str, rows: usize, more: &str| -> String {
        let row = |at: usize| {
            let more = if at == 0 { more } else { "" };
            let words: String = (0..90).map(|word| format!("w{word} ")).collect();
            format!("<li{class}>{words}n{at}{more}</li>")
        };
        (0..rows).map(row).collect()
    };
    for (rows, verdict) in [(200, Same), (220, DIFFERENT)] {
        let [a, a_plus] = ["", "<b>Soon</b>"].map(|more| list("", rows, more));
        let [b, b_plus] = ["", "<b>Soon</b>"].map(|more| list(" class=x", rows, more));
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict, "{rows}");
    }
}

/// Elements can stand inside each other 256 times, and each one has all the words of those in it. So only the first 200
/// words of a row say which one it is.
#[test]
fn a_long_row_is_known_by_its_beginning() {
    let words: String = (0..250).map(|word| format!("w{word} ")).collect();
    let list = |class: &str, own_first: bool, more: &str| -> String {
        let row = |own: &str, more: &str| {
            let text = if own_first {
                [own, " ", &words]
            } else {
                [&words, " ", own]
            };
            format!("<li{class}>{}{more}</li>", text.concat())
        };
        row("Map", more) + &row("Poem", "")
    };
    for (own_first, verdict) in [(true, Same), (false, DIFFERENT)] {
        let [a, a_plus] = ["", "<b>Soon</b>"].map(|more| list("", own_first, more));
        let [b, b_plus] = ["", "<b>Soon</b>"].map(|more| list(" class=x", own_first, more));
        assert_eq!(
            said(&mains(&a, &a_plus, &b, &b_plus)),
            verdict,
            "{own_first}"
        );
    }
}

/// Release 2 has the title of a task in a `header`, which is compared on its own. The ID stands around it.
#[test]
fn the_id_around_a_shared_part_says_whose_it_is() {
    let task = |id: &str, name: &str, more: &str| {
        format!("<article id='{id}'><header><h1>{name}</h1>{more}</header><p>Do it.</p></article>")
    };
    let done = "<b>All handed in</b>";
    let (a, a_plus) = (task("task-1", "Map", ""), task("task-1", "Map", done));
    for (id, name, verdict) in [("task-1", "Map, 7a", Same), ("task-2", "Poem", DIFFERENT)] {
        let (b, b_plus) = (task(id, name, ""), task(id, name, done));
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict, "{name}");
        // The same if it is the only header of the page.
        assert_eq!(said(&worlds(&a, &a_plus, &b, &b_plus)), verdict, "{name}");
    }
}

/// If no ID stood around it before, a new one says nothing.
#[test]
fn a_release_can_put_the_only_menu_somewhere_else() {
    let link = |html: &str| swap(html, "Messages</a>", "Messages</a><a href='/week'>Week</a>");
    let a = page("A");
    let b = swap(
        &swap(&a, "<nav", "<div id=side><nav"),
        "</nav>",
        "</nav></div>",
    );
    assert_eq!(said(&worlds(&a, &link(&a), &b, &link(&b))), Same);
    assert_eq!(said(&worlds(&a, &link(&a), &b, &b)), DIFFERENT);
}

/// If the new app does by itself what the wish did, nobody knows what is left for the wish. The README leaves
/// open what is right if the wish takes something away that the release changes. Then a person decides too.
const BOTH_CHANGE_IT: &str = "
the same is new, once | <p>A</p> | <p>A</p><b>Print</b> | <p>A</p><b>Print</b> | <p>A</p><b>Print</b>
and twice | <p>A</p> | <p>A</p><b>Print</b> | <p>A</p><b>Print</b> | <p>A</p><b>Print</b><b>Print</b>
the release adds something else with it | <p>A</p> | <p>A</p><b>Print</b> \
    | <p>A</p><i>7a</i><b>Print</b> | <p>A</p><i>7a</i><b>Print</b><b>Print</b>
the release adds it at another place | <p>A</p> | <p>A</p><b>Print</b> \
    | <b>Print</b><p>A</p> | <b>Print</b><p>A</p><b>Print</b>
the release changes another one into it | <b>All</b> | <b>All</b><b>Print</b> | <b>Print</b> \
    | <b>Print</b><b>Print</b>
the wish does, and the release adds it | <b>All</b> | <b>Print</b> | <b>All</b><b>Print</b> \
    | <b>Print</b><b>Print</b>
the same is gone | <p>A</p><b>Print</b> | <p>A</p> | <p>A</p> | <p>A</p>
each takes away another one of two, and none is left | <hr><p>A</p><hr> | <p>A</p><hr> | <hr><p>A</p> | <p>A</p>
the same attribute | <a href='/a'>A</a> | <a href='/a' class=late>A</a> \
    | <a href='/b' class=late>A</a> | <a href='/b' class=late>A</a>
the wish takes it away | <p>A</p><b>Print</b> | <p>A</p> | <p>A</p><b>Print all</b> | <p>A</p>
and it is back | <p>A</p><b>Print</b> | <p>A</p> | <p>A</p><b>Print all</b> | <p>A</p><b>Print all</b>
the release takes it away | <p>A</p><b>Print</b> | <p>A</p><b>Print all</b> | <p>A</p> | <p>A</p>
the wish makes another element of it, and only the wish's is there \
    | <p>Map</p> | <b>Map</b> | <p class=x>Map</p> | <b>Map</b>
only the release's is there | <p>Map</p> | <b>Map</b> | <p class=x>Map</p> | <p class=x>Map</p>
";

#[test]
fn what_both_change_is_for_a_person() {
    check(BOTH_CHANGE_IT, DIFFERENT);
}

const SIDE_BY_SIDE: &str = "
the wish takes away what stands between two that the release changes \
    | <p>One</p><hr><p>Two</p> | <p>One</p><p>Two</p> \
    | <p>One, 7a</p><hr><p>Two, 7a</p> | <p>One, 7a</p><p>Two, 7a</p>
one goes and one comes, and the one that stays is the changed one | <p>1</p><p>2</p> | <p>2</p><p>3</p> \
    | <p>1</p><p class=x>2</p> | <p class=x>2</p><p>3</p>
two new columns at two places | <table><tr><td>Ana<td>8<tr><td>Bo<td>5</table> \
    | <table><tr><td>Ana<td>8<td>late<tr><td>Bo<td>5<td></table> | <table><tr><td>Ana<td>7a<td>8<tr><td>Bo<td>7b<td>5</table> \
    | <table><tr><td>Ana<td>7a<td>8<td>late<tr><td>Bo<td>7b<td>5<td></table>
";

#[test]
fn changes_that_only_touch_are_no_question() {
    check(SIDE_BY_SIDE, Same);
}

/// One side adds something, and what stood beside it is gone on the other side or stands somewhere else. Nobody knows then
/// if the new thing belonged to it. It doesn't help that every task has an ID.
const ITS_NEIGHBOR_IS_GONE: &str = "
the release moves the task, and the step stays behind, now above another task \
    | <li id=a>Map</li><li id=b>Poem</li><li id=c>Trip</li> \
    | <li id=a>Map</li><li>Step 1</li><li id=b>Poem</li><li id=c>Trip</li> \
    | <li id=b>Poem</li><li id=c>Trip</li><li id=a>Map</li> \
    | <li>Step 1</li><li id=b>Poem</li><li id=c>Trip</li><li id=a>Map</li>
the release takes the task away, and its step stays \
    | <li id=a>Map</li><li id=b>Poem</li> | <li id=a>Map</li><li>Step 1</li><li id=b>Poem</li> \
    | <li id=b>Poem</li> | <li>Step 1</li><li id=b>Poem</li>
a word beside a task that became another one \
    | <b id=a>Map</b><b id=b>Poem</b> | <b id=a>Map</b> urgent <b id=b>Poem</b> \
    | <b id=c>Trip</b><b id=b>Poem</b> | <b id=c>Trip</b> urgent <b id=b>Poem</b>
the wish hides a task, and the release adds a line below each \
    | <li id=a>Map</li><li id=b>Poem</li> | <li id=b>Poem</li> \
    | <li id=a>Map</li><li>Room 3</li><li id=b>Poem</li><li>Room 5</li> \
    | <li>Room 3</li><li id=b>Poem</li><li>Room 5</li>
";

#[test]
fn something_new_does_not_stay_without_what_stood_beside_it() {
    check(ITS_NEIGHBOR_IS_GONE, DIFFERENT);
}

/// The page, what the wish adds at the `+`, and what the release adds there. If that is a new record, the mark of the wish
/// can stand at that one now.
const A_MARK_AT_A_NEW_RECORD: &str = "
below a task | <li>Map</li>+<li>Poem</li> | <p>Late</p> | <li>Essay</li>
below the last one | <li>Map</li>+ | <p>Late</p> | <li>Essay</li>
above a task | +<li>Map</li> | <h2>Late</h2> | <li>Essay</li>
each task has an ID | <li id=a>Map</li>+<li id=b>Poem</li> | <p>Late</p> | <li id=c>Essay</li>
a word beside a task | <b>Map</b>+<b>Poem</b> | late | <b>Essay</b>
a button | <li>Map</li>+<li>Poem</li> | <form method=post><button>Hide</button></form> | <li>Essay</li>
the new task has such a line too | <li>Map</li>+<li>Poem</li> | <p>Late</p> | <li>Essay</li><p>Open</p>
or it has one above it | <li>Map</li>+<li>Poem</li> | <p>Late</p> | <p>Open</p><li>Essay</li>
each has a field with the same name | <li>Map</li>+<li>Poem</li> | <p>Late <input name=a></p> | <li>Essay <input name=a></li>
a part like those that all pages share | <p>Map</p>+<p>Poem</p> | <nav>Late</nav> | <p>Essay</p>
with a style | <li>Map</li>+<li>Poem</li> | <p>Late</p><style>p { color: red }</style> | <li>Essay</li>
with a style in it | <li>Map</li>+<li>Poem</li> | <div><style>p { color: red }</style><p>Late</p></div> | <li>Essay</li>
the new task has a style | <li>Map</li>+<li>Poem</li> | <p>Late</p> | <li>Essay</li><style>li { color: red }</style>
a red line | <li>Map</li>+<li>Poem</li> | <hr class=late> | <li>Essay</li>
a star | <li>Map</li>+<li>Poem</li> | <b>★</b> | <li>Essay</li>
a sign beside a task | <b>Map</b>+<b>Poem</b> | ! | <b>Essay</b>
a star of the release beside such a part | <p>Map</p>+<p>Poem</p> | <nav>Late</nav> | ★
each adds a line and a task | <li>Map</li>+<li>Poem</li> | <p>Late</p><li>Trip</li> | <p>Open</p><li>Essay</li>
";

/// Here it means nothing which one comes first.
const TWO_OF_A_KIND: &str = "
two links | <a href='/'>Home</a>+ | <a href='/week'>Week</a> | <a href='/marks'>Marks</a>
two tasks with an ID | <li id=a>Map</li>+<li id=b>Poem</li> | <li id=c>Trip</li> | <li id=d>Essay</li>
an empty line says nothing | <li>Map</li>+<li>Poem</li> | <hr> | <li>Essay</li>
also not if the new task has a line below it | <li>Map</li>+<li>Poem</li> | <hr> | <li>Essay</li><p>Open</p>
a dot between two links | <a href='/'>Home</a>+ | · <a href='/week'>Week</a> | · <a href='/marks'>Marks</a>
";

#[test]
fn a_mark_at_a_new_record_is_for_a_person() {
    for (table, verdict) in [(A_MARK_AT_A_NEW_RECORD, DIFFERENT), (TWO_OF_A_KIND, Same)] {
        for [name, page, wish, release] in rows(table) {
            let of = |new: &[&str]| page.replace('+', &new.concat());
            let (a, a_plus, b) = (of(&[]), of(&[wish]), of(&[release]));
            for both in [[wish, release], [release, wish]].map(|both| of(&both)) {
                // The second time without a menu around it, so that a `nav` of the wish is a shared part.
                for input in [mains, worlds].map(|input| input(&a, &a_plus, &b, &both)) {
                    assert_eq!(said(&input), verdict, "{name}: {both}");
                }
            }
        }
    }
}

/// The rows of a table, and what the wish and the release add in each of them at the `+`.
const NEW_COLUMNS: &str = "
two columns | <th>Pupil+<tr><td>Ana+<tr><td>Ben+ | <th>Late; <td>yes; <td>no | <th>Class; <td>7a; <td>8b
no row has a text in both of its new cells | <th>Pupil+<tr><td>Ana+<tr><td>Ben+ | <th>Late; <td>; <td> | <th>; <td>7a; <td>8b
the table has no titles | <td>Ana+<tr><td>Ben+ | <td>yes; <td>no | <td>7a; <td>8b
the release only adds a title that was missing | <th>Pupil+<tr><td>Ana<td>7a+<tr><td>Ben<td>8b+ | <th>Late; <td>yes; <td>no | <th>Class;;
";

/// Only its place says to which column a cell belongs, and each row could have the two in another order. Then a mark stands
/// below the wrong title. So a person decides, also if all rows have the same order and the table is right.
#[test]
fn a_new_column_on_both_sides_is_for_a_person() {
    for [name, page, wish, release] in rows(NEW_COLUMNS) {
        let new = wish.split(';').zip(release.split(';'));
        let new: Vec<_> = new.map(|(w, r)| [w.trim(), r.trim()]).collect();
        let table = |cells: &dyn Fn(usize, [&str; 2]) -> String| {
            let mut rows = page.to_owned();
            for (row, new) in new.iter().enumerate() {
                rows = rows.replacen('+', &cells(row, *new), 1);
            }
            format!("<table><tr>{rows}</table>")
        };
        let a = table(&|_, _| String::new());
        let a_plus = table(&|_, [wish, _]| wish.to_owned());
        let b = table(&|_, [_, release]| release.to_owned());
        for orders in 0..1 << new.len() {
            let b_plus = table(&|row, mut both| {
                if orders >> row & 1 == 1 {
                    both.reverse();
                }
                both.concat()
            });
            let found = said(&mains(&a, &a_plus, &b, &b_plus));
            assert_eq!(found, DIFFERENT, "{name}: {b_plus}");
        }
    }
}

/// The wish changes what stands before a text, and the release what stands after it. The text stays.
#[test]
fn a_text_between_two_changes_counts() {
    let of = |wish: &str, text: &str, release: &str| format!("<i>{wish}</i>{text}<b>{release}</b>");
    let (a, a_plus, b) = (
        of("1", "Map", "1"),
        of("2", "Map", "1"),
        of("1", "Map", "2"),
    );
    for (text, verdict) in [("Map", Same), ("Poem", DIFFERENT), ("", DIFFERENT)] {
        let found = said(&mains(&a, &a_plus, &b, &of("2", text, "2")));
        assert_eq!(found, verdict, "{text}");
        // The same if nobody sees it.
        let hidden = [&a, &a_plus, &b, &of("2", text, "2")];
        let [a, a_plus, b, b_plus] = hidden.map(|html| html.replace("Map", "<!--Map-->"));
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict, "{text}");
    }
}

/// A page can have 256 elements inside each other, and the comparison calls itself for each of them.
#[test]
fn what_both_change_is_found_at_the_deepest_place() {
    let of = |text: &str, class: &str| {
        let (open, close) = ("<div>".repeat(240), "</div>".repeat(240));
        format!("{open}<p{class}>{text}</p>{close}")
    };
    let (a, a_plus, b) = (of("A", ""), of("B", ""), of("A", " class=x"));
    for (b_plus, verdict) in [
        (of("B", " class=x"), Same),
        (of("A", " class=x"), DIFFERENT),
        (of("B", ""), DIFFERENT),
    ] {
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict);
    }
}

/// One list of 4,000 is compared. But a page can have any number of them, also inside each other, so all of them together have a
/// limit too. Above it a person decides, also if the version is right.
#[test]
fn a_page_with_too_many_long_lists_is_for_a_person() {
    // Both add something at the start and at the end, so nobody can leave out what is equal there.
    let of = |is_twice: bool, w: &str, r: &str| {
        let line = format!("{w}a<br>{r}");
        let list = format!("<p>{line}{}{line}</p>", "a<br>".repeat(1_997));
        let html = page(&list);
        if is_twice {
            // The other one stands in a part that is compared on its own.
            swap(&html, "<footer>", &format!("<footer>{list}"))
        } else {
            html
        }
    };
    for (is_twice, verdict) in [(false, Same), (true, DIFFERENT)] {
        let (w, r) = ("<b>W</b>", "<i>7a</i>");
        let four = [("", ""), (w, ""), ("", r), (w, r)].map(|(w, r)| of(is_twice, w, r));
        let [a, a_plus, b, b_plus] = &four;
        assert_eq!(said(&worlds(a, a_plus, b, b_plus)), verdict, "{is_twice}");
    }
}

/// A style or a script of the release could undo any text of the wish that stands before it.
#[test]
fn one_style_is_enough_for_the_wish_to_come_last() {
    let text = "<b>Steps</b>";
    let styles = [
        "<link rel=stylesheet href='/new.css'>",
        "<style>b {}</style>",
        "<div><style>b {}</style></div>",
    ];
    let both_ways = styles.map(|style| [(style, text), (text, style)]);
    let one_kind = "<b>Late</b><style>b {}</style>";
    let more = [
        // With a script of the wish, a page is never the same.
        (text, "<script>1</script>"),
        (one_kind, text),
        (text, one_kind),
        // A style alone is no mark, whatever the release adds.
        ("<style>b {}</style>", "<b>Steps</b><p>7a</p>"),
    ];
    for (wish, release) in both_ways.into_iter().flatten().chain(more) {
        let of = |new: &[&str]| format!("<p>A</p>{}", new.concat());
        let (a, a_plus, b) = (of(&[]), of(&[wish]), of(&[release]));
        for (end, verdict) in [([release, wish], Same), ([wish, release], DIFFERENT)] {
            let found = said(&mains(&a, &a_plus, &b, &of(&end)));
            assert_eq!(found, verdict, "{end:?}");
        }
    }
}

/// The parser leaves these out, and only says how often. The mark at the start isn't even in its number.
#[test]
fn what_the_parser_leaves_out_adds_up() {
    let both = "both | <p>A</p> | <p>A</p><b>W</b></x> | <p>R</p></y> | <p>R</p></y><b>W</b></x>";
    let one = "one | <p>A</p> | <p>A</p><b>W</b></x> | <p>R</p></y> | <p>R</p><b>W</b></x>";
    check(both, Same);
    check(one, DIFFERENT);
    let (right, marked) = (page("A"), format!("\u{feff}{}", page("A")));
    assert_eq!(said(&worlds(&right, &right, &right, &marked)), WRONG);
    assert_eq!(said(&worlds(&right, &marked, &right, &marked)), Same);
}

/// The two pages of a line differ in something that is easy to lose.
const STILL_COUNTS: &str = "
a space next to a comment | <p>Ana<!-- A --> Mara</p> | <p>Ana<!-- A -->Mara</p>
beside a hidden block | <div>Mark: 1 <p hidden>x</p>0</div> | <div>Mark: 1<p hidden>x</p>0</div>
behind a hidden block | <div>Mark: 1<p hidden>x</p> 0</div> | <div>Mark: 1<p hidden>x</p>0</div>
beside a hidden form | <div>Mark: 1 <form hidden>x</form>0</div> | <div>Mark: 1<form hidden>x</form>0</div>
beside a popover | <div>Mark: 1 <div popover>x</div>0</div> | <div>Mark: 1<div popover>x</div>0</div>
beside a closed dialog | <div>Mark: 1 <dialog>x</dialog>0</div> | <div>Mark: 1<dialog>x</dialog>0</div>
beside an open dialog | <div>Mark: 1 <dialog open>x</dialog>0</div> \
    | <div>Mark: 1<dialog open>x</dialog>0</div>
beside a table at the side | <div>Mark: 1 <table align=left></table>0</div> \
    | <div>Mark: 1<table align=left></table>0</div>
spaces in an element of a pre | <pre><b>a  b</b></pre> | <pre><b>a b</b></pre>
spaces in a listing | <listing>a  b</listing> | <listing>a b</listing>
spaces in a drawing | <svg><text>a  b</text></svg> | <svg><text>a b</text></svg>
spaces in a frame | <iframe>a  b</iframe> | <iframe>a b</iframe>
spaces for a browser without frames | <noframes>a  b</noframes> | <noframes>a b</noframes>
spaces for one without scripts | <noscript>a  b</noscript> | <noscript>a b</noscript>
spaces in noembed | <noembed>a  b</noembed> | <noembed>a b</noembed>
spaces in xmp | <xmp>a  b</xmp> | <xmp>a b</xmp>
an address in a drawing | <svg><a href='/a'>A</a></svg> | <svg><a xlink:href='/a'>A</a></svg>
a form ID of a button | <button type=hidden name=_form_id value=0123456789abcdef0123456789abcdef>A</button> \
    | <button type=hidden name=_form_id value=fedcba9876543210fedcba9876543210>A</button>
";

#[test]
fn what_is_easy_to_lose_counts_too() {
    for [name, one, other] in rows(STILL_COUNTS) {
        let found = said(&mains(one, one, one, other));
        assert_eq!(found, WRONG, "{name}");
    }
    // Two parts that are compared on their own have changed places.
    let [one, other] = [
        "<nav>More</nav><footer>End</footer>",
        "<footer>End</footer><nav>More</nav>",
    ];
    assert_eq!(said(&worlds(one, one, one, other)), WRONG);
    let right = page("A");
    let spaces = right
        .replace("<head>", "<head>\n  ")
        .replace("<link", "\n  <link");
    assert_eq!(said(&worlds(&right, &right, &right, &spaces)), Same);
}

/// The wish has a `header` of its own on the page, and the release changes the one that all pages share.
#[test]
fn a_wish_can_add_a_part_like_the_shared_ones() {
    let own = |html: &str| swap(html, "<p>A</p>", "<header>Steps</header><p>A</p>");
    let new = |html: &str| swap(html, "<span>Pupil", "<span>Pupil, 7a");
    let a = page("<p>A</p>");
    let of = |b_plus: &str| said(&worlds(&a, &own(&a), &new(&a), b_plus));
    assert_eq!(of(&own(&new(&a))), Same);
    assert_eq!(of(&own(&a)), WRONG);
    assert_eq!(of(&new(&a)), DIFFERENT);
    assert_eq!(of(&swap(&own(&new(&a)), "Steps", "Bob")), DIFFERENT);
}

/// Release 2 of the class app puts the title of a task into a `header`. The old pages have none there, so nobody can
/// say that the wish doesn't change it.
#[test]
fn a_part_that_only_the_new_app_has_is_like_the_page_around_it() {
    let (old, wish) = ("<h1>Map</h1><p>29 Dec</p>", "<h1>Map</h1><p>in 6 days</p>");
    let new = |date: &str| format!("<header><h1>Map</h1><p>{date}</p></header>");
    let (b, b_plus) = (new("29 Dec"), new("in 6 days"));
    assert_eq!(said(&mains(old, wish, &b, &b_plus)), DIFFERENT);
    assert_eq!(said(&worlds(old, wish, &b, &b_plus)), DIFFERENT);
    // On a page that the wish leaves alone, there is no such doubt.
    assert_eq!(said(&mains(old, old, &b, &b_plus)), WRONG);
    // Both bring a part of their own, and the version has both at their places.
    let (own, other) = (
        "<header>Steps</header><p>A</p>",
        "<p>A</p><footer>7a</footer><header>7a</header>",
    );
    let both = "<header>Steps</header><p>A</p><footer>7a</footer><header>7a</header>";
    assert_eq!(said(&mains("<p>A</p>", own, other, both)), Same);
}

/// The release puts another `nav` in front of the menu, or takes one away there and has a new one at the end. So the
/// parts have other numbers now, and a line of the wish could stand in the wrong one.
#[test]
fn a_shared_part_is_not_known_by_its_number_alone() {
    let nav = |name: &str| format!("<nav><b>{name}</b>\n</nav>");
    let around = |before: &str, after: &str| {
        let shell = "<div class=\"shell\">";
        let html = swap(&page("A"), shell, &format!("{before}{shell}"));
        swap(&html, "<footer>", &format!("{after}<footer>"))
    };
    let line = "<a href=\"/week\">This week</a>\n";
    let behind = |html: &str, item: &str| swap(html, item, &format!("{item}{line}"));
    let menu = "Messages</a>\n";
    for (a, b, other) in [
        (around("", ""), around(&nav("New"), ""), "New"),
        (around(&nav("Old"), ""), around("", &nav("New")), "New"),
    ] {
        let wrong = behind(&b, &format!("<b>{other}</b>\n"));
        for (b_plus, verdict) in [(wrong, DIFFERENT), (behind(&b, menu), Same)] {
            let found = said(&worlds(&a, &behind(&a, menu), &b, &b_plus));
            assert_eq!(found, verdict, "{b_plus}");
        }
    }
}

/// The release prints the same menu once more, for phones, and its style shows only one of the two. Which one is the old
/// one?
#[test]
fn a_shared_part_that_is_there_twice_now_is_for_a_person() {
    let menu = |more: &str| format!("<nav><a href='/'>Home</a>{more}</nav>");
    let line = "<a href='/week'>This week</a>";
    let (a, a_plus) = (menu(""), menu(line));
    let b = menu("").repeat(2);
    for b_plus in [[line, ""], ["", line], [line, line], ["", ""]] {
        let b_plus = b_plus.map(menu).concat();
        assert_eq!(
            said(&mains(&a, &a_plus, &b, &b_plus)),
            DIFFERENT,
            "{b_plus}"
        );
    }
    // The new one can also stand somewhere else.
    let phone = |top: &str, menu: &str, main: &str| {
        let top = if top.is_empty() {
            String::new()
        } else {
            format!("<div id=phone>{top}</div>")
        };
        format!("{top}<main>{menu}<p>{main}</p></main>")
    };
    let (a, a_plus) = (phone("", &menu(""), "A"), phone("", &menu(line), "A"));
    let b = phone(&menu(""), &menu(""), "A");
    for [top, old] in [[line, ""], ["", line], [line, line], ["", ""]] {
        let b_plus = phone(&menu(top), &menu(old), "A");
        assert_eq!(
            said(&worlds(&a, &a_plus, &b, &b_plus)),
            DIFFERENT,
            "{b_plus}"
        );
    }
    // The wish leaves the menu alone.
    let [a_plus, b_plus] = [phone("", &menu(""), "B"), phone(&menu(""), &menu(""), "B")];
    assert_eq!(said(&worlds(&a, &a_plus, &b, &b_plus)), Same);
    // The old app had it twice too, or the new one is another menu. Then it is clear.
    let other = "<nav>More</nav>";
    for (old, new) in [(menu(""), menu("")), (String::new(), other.to_owned())] {
        let [a, a_plus] = ["", line].map(|line| menu(line) + &old + "<p>A</p>");
        let [b, b_plus] = ["", line].map(|line| menu(line) + &new + "<p>B</p>");
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), Same, "{new}");
    }
}

/// PHP takes the last one of two fields with the same name. Both add one here at the same place. In two forms they don't
/// meet, and the router's field is in every form.
#[test]
fn of_two_fields_with_one_name_the_wishs_comes_last() {
    let field = |name: &str| format!("<p><input type=hidden name={name} value=1></p>");
    let id = "<input type=hidden name=_form_id value=0123456789abcdef0123456789abcdef>";
    let one_form = |fields: &[&str]| format!("<form>{id}{}</form>", fields.concat());
    let own_forms =
        |fields: &[&str]| -> String { fields.iter().map(|field| one_form(&[field])).collect() };
    let (class, sort) = (field("class"), field("sort"));
    let wish = &*class.replace("value=1", "value=2");
    type Around<'a> = &'a dyn Fn(&[&str]) -> String;
    for (around, release, wish_first) in [
        (&one_form as Around, &*class, DIFFERENT),
        (&one_form, &sort, Same),
        (&own_forms, &class, Same),
    ] {
        let [a, a_plus, b] = [&[][..], &[wish], &[release]].map(around);
        for (both, verdict) in [([release, wish], Same), ([wish, release], wish_first)] {
            let found = said(&mains(&a, &a_plus, &b, &around(&both)));
            assert_eq!(found, verdict, "{both:?}");
        }
    }
}

/// A version can send millions of empty lines. We look for its changes only in lists of up to 100,000 lines, and
/// only if the release changed the file too. The new app has three lines here, and the last one is empty.
#[test]
fn a_style_file_with_too_many_lines_is_for_a_person() {
    let old = "p {}\n";
    for (more, new, verdict) in [
        (99_997, "b {}\np {}\n", Same),
        (99_998, "b {}\np {}\n", DIFFERENT),
        (200_000, old, Same),
    ] {
        let empty = "\n".repeat(more);
        let of = [
            old.to_owned(),
            old.to_owned() + &empty,
            new.to_owned(),
            new.to_owned() + &empty,
        ];
        let input = set(untouched(), of, |step, css| {
            step.styles.insert("/app.css".into(), css.into());
        });
        assert_eq!(said(&input), verdict, "{more} more, {new}");
    }
}

/// The same line twice does no harm, but the new app has it by itself now. So a person looks if anything is left
/// for the wish.
#[test]
fn a_line_that_both_add_to_a_style_file_is_for_a_person() {
    let line = "b {}\n";
    for times in [1, 2] {
        let now = CSS.to_owned() + &line.repeat(times);
        let of = [
            CSS.to_owned(),
            CSS.to_owned() + line,
            CSS.to_owned() + line,
            now,
        ];
        let input = set(untouched(), of, |step, css| {
            step.styles.insert("/app.css".into(), css.into());
        });
        assert_eq!(said(&input), DIFFERENT, "{times}");
    }
}

/// The wish takes a style file away, and the release adds a line to it. Then the file is there again, with
/// nothing but that line.
#[test]
fn a_style_file_that_the_wish_took_away_does_not_come_back() {
    let of = [Some("p {}"), None, Some("p {}\nb {}"), Some("b {}")];
    let input = set(untouched(), of, |step, css| {
        let file = css.map(|css| ("/reading.css".to_owned(), css.into()));
        step.styles.extend(file);
    });
    assert_eq!(said(&input), DIFFERENT);
}
