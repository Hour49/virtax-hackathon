//! What counts on a page, and when the wish makes the same difference as before.

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;

const DIFFERENT: Said = Person(Look::LooksDifferent);
const WRONG: Said = Failed(Fault::Content);

/// The wish touches nothing here, so the version has to show the page of the new app.
fn untouched_page(b: &str, b_plus: &str) -> Said {
    said(&worlds(b, b, b, b_plus))
}

const SAME_PAGE: &str = "
order of attributes      | <a class='x' href='/a'>A</a>  | <a href='/a' class='x'>A</a>
capitals, no quotes      | <p class='x'>A</p>            | <P CLASS=x>A</P>
spaces between blocks    | <ul><li>A</li><li>B</li></ul> | <ul> <li>A</li> <li> B </li> </ul>
more spaces in a text    | <p>Ana has work</p>           | <p>Ana   has  work</p>
a letter as a code       | <p>Dorian O'Vale</p>          | <p>Dorian O&#39;Vale</p>
end tags left out        | <ul><li>A</li><li>B</li></ul> | <ul><li>A<li>B</ul>
";

#[test]
fn the_same_page_can_be_written_in_other_ways() {
    for [name, one, other] in rows(SAME_PAGE) {
        assert_eq!(untouched_page(&page(one), &page(other)), Same, "{name}");
        let other = other.replace(' ', "\n\t");
        assert_eq!(untouched_page(&page(one), &page(&other)), Same, "{name}");
    }
}

/// What a comparison likes to lose when it tidies up a page. The codes are characters that nobody can tell
/// apart: a Cyrillic A, an accent that stands alone, and one without width.
const EVERYTHING_ELSE: &str = "
a capital letter         | <p>ana</p>                    | <p>Ana</p>
a space before a tag     | <p>Ana <b>Mara</b></p>        | <p>Ana<b>Mara</b></p>
a space between tags     | <p><b>Ana</b> <b>M</b></p>    | <p><b>Ana</b><b>M</b></p>
spaces in pre            | <pre>a  b</pre>               | <pre>a b</pre>
a line in a text field   | <textarea>a&#10;b</textarea>  | <textarea>a b</textarea>
a space in a field       | <input value=' a'>            | <input value='a'>
an unbreakable space     | <p>Ana Mara</p>               | <p>Ana&nbsp;Mara</p>
a Cyrillic letter        | <p>Ana</p>                    | <p>&#x410;na</p>
an accent that is apart  | <p>&#xc9;lia</p>              | <p>E&#x301;lia</p>
nothing you can see      | <p>Ana</p>                    | <p>An&#x200b;a</p>
a tick                   | <input type=checkbox checked> | <input type=checkbox>
where a link leads       | <a href='/week?of=5'>A</a>    | <a href='/week?of=6'>A</a>
a template               | <p>A</p>                      | <p>A</p><template>Bob: 2</template>
a script                 | <p>A</p>                      | <p>A</p><script>'Bob: 2'</script>
a style                  | <p>A</p>                      | <p>A</p><style>p { top: 0 }</style>
a hidden element         | <p>A</p>                      | <p>A</p><p hidden>Bob: 2</p>
";

#[test]
fn everything_else_counts() {
    for [name, one, other] in rows(EVERYTHING_ELSE) {
        assert_eq!(untouched_page(&page(one), &page(other)), WRONG, "{name}");
    }
}

const FOOTER: &str = "<footer>Classroom <span>One place for schoolwork.</span></footer>";

/// No part of a page is left out, whatever we call a shared part.
#[test]
fn a_change_is_found_everywhere() {
    let right = page("<p>A</p>");
    for (name, from, to) in [
        ("the doctype", "<!doctype html>", ""),
        ("the language", "lang=\"en\"", "lang=\"de\""),
        ("the title", "Assignments ·", "Homework ·"),
        ("the way past the menu", "href=\"#main\"", "href=\"#x\""),
        ("the header", "<span>Pupil", "<span>Teacher"),
        ("the menu", ">Messages<", ">Letters<"),
        ("a second menu", "</main>", "</main><nav>Bob</nav>"),
        ("the footer", "schoolwork", "homework"),
        ("no footer", FOOTER, ""),
        ("after the footer", "</body>", "<script>1</script></body>"),
    ] {
        let wrong = swap(&right, from, to);
        for shared in [&SHARED[..], &[], &["main"], &["body", "nav"], &["#no"]] {
            let mut input = worlds(&right, &right, &right, &wrong);
            input.shared_parts = shared.iter().map(|part| (*part).into()).collect();
            assert_eq!(said(&input), WRONG, "{name}, {shared:?}");
        }
    }
    let mut input = untouched();
    input.shared_parts.push("nav[".into());
    assert_eq!(said(&input), Unsure(Gap::BadSelector));
}

/// The parser throws these away, so they are in no tree. Whoever gets the page can still read them.
const DROPPED: &str = "
a second attribute       | <p class='x'>A</p>            | <p class='x' class='Bob: 2'>A</p>
in an end tag            | <p>A</p>                      | <p>A</p class='Bob: 2'>
an end tag of nothing    | <p>A</p>                      | <p>A</p></bob-2>
a cell without a table   | <p>A</p>                      | <p>A</p><td class='Bob: 2'>
a form in a form         | <form><p>A</p></form>         | <form><form class='Bob: 2'><p>A</p></form>
a second doctype         | <p>A</p>                      | <p>A</p><!doctype bob-2>
";

#[test]
fn what_a_browser_drops_was_still_sent() {
    for [name, one, other] in rows(DROPPED) {
        let (one, other) = (page(one), page(other));
        assert_eq!(untouched_page(&one, &other), WRONG, "{name}");
        // The old version of the wish was as untidy.
        let input = worlds(&one, &other, &one, &other);
        assert_eq!(said(&input), Same, "{name}");
    }
}

#[test]
fn a_page_without_the_wish_is_the_one_of_the_new_app() {
    let (old, new) = ("<h1>Hello, Ana.</h1>", "<h1>Good day, Ana.</h1>");
    assert_eq!(said(&mains(old, old, new, new)), Same);
    assert_eq!(said(&mains(old, old, new, old)), WRONG);
}

/// A, A+, B and B+. The release and the wish both change something, and the version has both.
const SAME_DIFFERENCE: &str = "
each in its own place | <h1>Work</h1><p>Old</p> | <h1>Work</h1><p>Old</p><b>Steps</b> \
    | <h1>All work</h1><p>Old</p> | <h1>All work</h1><p>Old</p><b>Steps</b>
side by side | <p>Old</p> | <p>Old</p><b>Steps</b> | <p>New</p> | <p>New</p><b>Steps</b>
both in each item | <li><b>24 Dec</b>Plant</li><li><b>29 Dec</b>Map</li> \
    | <li><b>tomorrow</b>Plant</li><li><b>in 6 days</b>Map</li> \
    | <li><b>24 Dec</b>Plant<i>7a</i></li><li><b>29 Dec</b>Map<i>7a</i></li> \
    | <li><b>tomorrow</b>Plant<i>7a</i></li><li><b>in 6 days</b>Map<i>7a</i></li>
the wish takes something away | <p>One</p><p>Two</p><p>Old</p> | <p>Two</p><p>Old</p> \
    | <p>One</p><p>Two</p><p>New</p> | <p>Two</p><p>New</p>
the release takes something away | <button>Print</button><p>One</p> \
    | <button>Print</button><p>One</p><b>Steps</b> | <p>One</p> | <p>One</p><b>Steps</b>
another order | <li>1</li><li>2</li><li>3</li> | <li>3</li><li>1</li><li>2</li> \
    | <li>1</li><li>2</li><li>3</li> | <li>3</li><li>1</li><li>2</li>
";

/// The same worlds, with something that one change in the right page would not show.
const OTHER_DIFFERENCE: &str = "
the wish is gone | <p>Old</p> | <p>Old</p><b>Steps</b> | <p>New</p> | <p>New</p>
the update is gone | <p>Old</p> | <p>Old</p><b>Steps</b> | <p>New</p> | <p>Old</p><b>Steps</b>
the wish is on the other side of what the release changed \
    | <p>Old</p> | <p>Old</p><b>Steps</b> | <p>New</p> | <b>Steps</b><p>New</p>
the new app does it by itself, so the wish does nothing \
    | <li>2</li><li>1</li> | <li>1</li><li>2</li> | <li>1</li><li>2</li> | <li>1</li><li>2</li>
";

#[test]
fn the_wish_has_to_make_the_same_difference() {
    for (table, verdict) in [(SAME_DIFFERENCE, Same), (OTHER_DIFFERENCE, DIFFERENT)] {
        for [name, a, a_plus, b, b_plus] in rows(table) {
            assert_eq!(said(&mains(a, a_plus, b, b_plus)), verdict, "{name}");
        }
    }
}

/// Every list that differs from this one in a single thing.
fn one_change(items: &[&str]) -> Vec<String> {
    let mut lists = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let (before, after) = (items[..at].concat(), items[at + 1..].concat());
        for new in [
            String::new(),
            item.repeat(2),
            item.replacen("</", " more</", 1),
            item.replacen('>', " title='more'>", 1),
            format!("{item}<li>More</li>"),
            format!("{item}<!-- more -->"),
            format!("<div>{item}</div>"),
        ] {
            lists.push(format!("{before}{new}{after}"));
        }
        if let Some(next) = items.get(at + 1) {
            let after = items[at + 2..].concat();
            lists.push(format!("{before}{next}{item}{after}"));
        }
    }
    lists
}

/// The strongest rule against a wrong "same": take the right page and change one thing, anywhere.
#[test]
fn one_change_anywhere_is_never_the_same() {
    let list = |items: &[&str]| format!("<h1>Work</h1><ul>{}</ul><p>All.</p>", items.concat());
    let [plant, room, friend] = ["Plant", "Room", "Friend"].map(|name| {
        let item = format!("<li><h2>{name}</h2></li>");
        &*item.leak()
    });
    let map = "<li><h2>Map</h2><p>29 Dec</p></li>";
    // The wish adds steps and says dates in words. The release adds a class and a poem.
    let steps = "<li>Step 1</li>";
    let map_in_words = "<li><h2>Map</h2><p>in 6 days</p></li>";
    let friend_in_7a = "<li><h2>Friend</h2><p>Class 7a</p></li>";
    let poem = "<li><h2>Poem</h2></li>";

    let a = list(&[plant, room, map, friend]);
    let a_plus = list(&[plant, steps, room, map_in_words, friend]);
    let new = [plant, room, map, friend_in_7a, poem];
    let right = [plant, steps, room, map_in_words, friend_in_7a, poem];
    for (a_plus, right, verdict) in [(&a_plus, &right[..], DIFFERENT), (&a, &new, WRONG)] {
        assert_eq!(said(&mains(&a, a_plus, &list(&new), &list(right))), Same);
        for wrong in one_change(right) {
            let found = said(&mains(&a, a_plus, &list(&new), &list(&[&wrong])));
            assert_eq!(found, verdict, "{wrong}");
        }
    }
}

/// The page with these lines at the end of the menu.
fn menu(more: &[&str], main: &str) -> String {
    let last = "<a href=\"/messages\">Messages</a>\n";
    let more = more
        .iter()
        .map(|name| format!("<a href=\"/{name}\">{name}</a>\n"));
    swap(
        &page(main),
        last,
        &format!("{last}{}", more.collect::<String>()),
    )
}

/// A wish that adds a page adds a line to the menu. That must not make every page a touched one.
#[test]
fn the_menu_is_compared_on_its_own() {
    let main = "<p>Handed in</p>";
    let both = menu(&["marks", "week"], main);
    let moved = swap(
        &swap(&both, FOOTER, ""),
        "<header",
        &format!("{FOOTER}<header"),
    );
    for (name, b_plus, verdict) in [
        ("both lines", both.clone(), Same),
        ("the other way round", menu(&["week", "marks"], main), Same),
        ("the wish's is gone", menu(&["marks"], main), DIFFERENT),
        ("the release's is gone", menu(&["week"], main), DIFFERENT),
        ("one more", menu(&["marks", "week", "bob"], main), DIFFERENT),
        (
            "another page",
            menu(&["marks", "week"], "<p>Late</p>"),
            WRONG,
        ),
        (
            "another footer",
            swap(&both, "schoolwork", "homework"),
            WRONG,
        ),
        ("the footer is at the top", moved, WRONG),
    ] {
        let (a, a_plus, b) = (
            menu(&[], main),
            menu(&["week"], main),
            menu(&["marks"], main),
        );
        assert_eq!(said(&worlds(&a, &a_plus, &b, &b_plus)), verdict, "{name}");
    }
}

/// The same for a wish that adds a style file to the head of every page.
#[test]
fn the_head_is_compared_on_its_own() {
    let styled = |main: &str| {
        let link = "<link rel=\"stylesheet\" href=\"/reading.css\"></head>";
        swap(&page(main), "</head>", link)
    };
    let (main, late) = ("<p>Handed in</p>", "<p>Late</p>");
    for (now, verdict) in [
        (styled(main), Same),
        (styled(late), WRONG),
        (page(main), DIFFERENT),
    ] {
        let input = worlds(&page(main), &styled(main), &page(main), &now);
        assert_eq!(said(&input), verdict);
    }
}

/// The router gives every page another form ID. Nothing else may differ from one time to the next.
#[test]
fn only_the_form_id_is_ignored() {
    let form = |id: &str| {
        let field = format!("<input type='hidden' name='_form_id' value='{id}'>");
        format!("<form method='post' action='/messages'>{field}<button>Send</button></form>")
    };
    let ids = ["1a", "2b", "3c", "4d", "5e"].map(|digits| digits.repeat(16));
    let mut input = untouched();
    for (run, id) in five(&mut input).into_iter().zip(&ids) {
        first(run).page.body = page(&form(id)).into();
    }
    assert_eq!(said(&input), Same);

    let (id, right) = (&ids[4], form(&ids[4]));
    for (name, wrong) in [
        (
            "words",
            swap(&right, id, "bob-has-a-2-in-maths-bob-has-a-2"),
        ),
        ("one digit less", swap(&right, id, &id[1..])),
        ("a field that people see", swap(&right, "hidden", "text")),
        ("another field", swap(&right, "_form_id", "_form")),
        ("outside of the field", swap(&right, "Send", id)),
        ("a form without one", swap(&right, " name='_form_id'", "")),
        (
            "one more attribute",
            swap(&right, " name", " title='Bob: 2' name"),
        ),
    ] {
        let mut input = input.clone();
        first(&mut input.b_plus).page.body = page(&wrong).into();
        assert_eq!(said(&input), WRONG, "{name}");
    }
}

/// Names, rights and numbers. A time too: every world is told the same one.
#[test]
fn an_app_that_differs_from_itself_is_for_a_person() {
    for (one, other) in [
        ("Ana Mara", "Mihai Pop"),
        ("You can hand in", "You can't hand in"),
        ("Due in 1 day", "Due in 2 days"),
        ("23 Dec 2026, 12:00", "23 Dec 2026, 12:01"),
    ] {
        for b_plus in [one, other] {
            let mut input = mains(one, one, one, b_plus);
            first(&mut input.a2).page.body = page(other).into();
            assert_eq!(said(&input), Person(Look::Noise), "{other}");
        }
    }
}

/// A clock in the footer must not switch off the rules for everything else.
#[test]
fn noise_excuses_nothing_else() {
    let main = "<p>Handed in</p>";
    let mut input = mains(main, main, main, "<p>Late</p>");
    first(&mut input.a2).page.body = swap(&page(main), "schoolwork", "12:01").into();
    assert_eq!(said(&input), WRONG);

    let mut input = operations([vec![], vec![], vec![], vec![tick("1")]]);
    first(&mut input.a2).page.body = page("12:01").into();
    assert_eq!(said(&input), Failed(Fault::Saves));
}

/// One style file with this content in A, A+, B and B+.
fn style(name: &str, of: [Option<&str>; 4]) -> Said {
    said(&set(untouched(), of, |step, css| {
        step.styles.remove(name);
        let file = css.map(|css| (name.to_owned(), css.into()));
        step.styles.extend(file);
    }))
}

#[test]
fn styles_are_compared_too() {
    let wish = format!("{CSS}p {{ line-height: 2; }}\n");
    let release = |css: &str| swap(css, "30px", "34px");
    let (new, right) = (release(CSS), release(&wish));
    let bigger = swap(&right, "line-height: 2", "line-height: 3");
    for (name, a_plus, b_plus, verdict) in [
        ("both changes", &*wish, Some(&*right), Same),
        ("the wish's is gone", &wish, Some(&new), DIFFERENT),
        ("the release's is gone", &wish, Some(&wish), DIFFERENT),
        ("the wish's is another", &wish, Some(&bigger), DIFFERENT),
        ("untouched", CSS, Some(&new), Same),
        (
            "untouched, and different",
            CSS,
            Some(&right),
            Failed(Fault::Styles),
        ),
        ("untouched, and gone", CSS, None, Failed(Fault::Styles)),
    ] {
        let of = [Some(CSS), Some(a_plus), Some(&new), b_plus];
        assert_eq!(style("/app.css", of), verdict, "{name}");
    }
    // A file that only the wish brings.
    let (own, other) = (
        Some("p { font-size: 20px; }"),
        Some("p { font-size: 21px; }"),
    );
    for (b_plus, verdict) in [(own, Same), (other, DIFFERENT), (None, DIFFERENT)] {
        assert_eq!(style("/reading.css", [None, own, None, b_plus]), verdict);
    }
}
