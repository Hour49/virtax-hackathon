//! What a person sees on a page, and what the names in a check mean there.

use crate::hostile_pages::{self, END};
use crate::site::{Site, page, step, steps};
use serde_json::{Value, json};

fn shows(target: Value, text: &str) -> Value {
    json!({"expect_text": {"target": target, "contains": text}})
}

fn sees(text: &str) -> Value {
    shows(json!({"page": true}), text)
}

fn holds(label: &str, value: &str) -> Value {
    json!({"expect_field": {"label": label, "value": value}})
}

/// What stands in `main`, and a text that a person finds there or not.
const TEXTS: [(&str, &str, bool); 18] = [
    (
        "<p>Ana M&#259;r&#x103; &amp; Dorian O&#039;Vale</p>",
        "Ana Mără & Dorian O'Vale",
        true,
    ),
    ("<p>Ana Mără</p>", "ana mără", false),
    ("<p>Ana Mără</p>", "Ana Mara", false),
    ("<p>one \t\r\n&#12;&#13; two</p>", "one two", true),
    ("<p>one  two</p>", "one  two", false),
    ("<p>one&nbsp;two</p>", "one two", false),
    ("<p>one&nbsp;two</p>", "one\u{a0}two", true),
    (
        "<p>Fall<b>ing</b> be<!-- not seen -->hind</p>",
        "Falling behind",
        true,
    ),
    ("<p>one <b> two</b></p>", "one two", true),
    ("<pre>a  b\n  c</pre>", "a  b\n  c", true),
    ("<pre>a  b</pre>", "a b", false),
    // What stands in a field is its value.
    ("<textarea>Ana</textarea>", "Ana", false),
    ("<select><option>Ana</option></select>", "Ana", false),
    ("<dialog open><p>Ana</p></dialog>", "Ana", true),
    (
        "<details><summary>More</summary> <p>Ana</p></details>",
        "Ana",
        true,
    ),
    ("<p aria-hidden=\"true\">Ana</p>", "Ana", true),
    ("<p>1 &lt; 2 <a href=\"/a\">Ana</a></p>", "1 < 2 Ana", true),
    ("<p>&lt;b&gt;Ana&lt;/b&gt;</p>", "<b>Ana</b>", true),
];

/// Nobody sees the name in these.
const UNSEEN: [&str; 13] = [
    "<!-- Ana -->",
    "<p hidden>Ana</p>",
    "<div hidden=\"\"><p>Ana</p></div>",
    "<script>Ana</script>",
    "<script type=\"text/html\"><p>Ana</p></script>",
    "<style>Ana</style>",
    "<template><p>Ana</p></template>",
    "<noscript><p>Ana</p></noscript>",
    "<iframe>Ana</iframe>",
    "<input list=\"people\"> <datalist id=\"people\"><option>Ana</option></datalist>",
    "<dialog><p>Ana</p></dialog>",
    "<input type=\"hidden\" value=\"Ana\">",
    "<img src=\"/ana.png\" alt=\"Ana\" title=\"Ana\">",
];

#[test]
fn text_is_what_a_person_sees() {
    for (main, text, seen) in TEXTS {
        let outcome = if seen { "ok" } else { "expectation_failed" };
        assert_eq!(step(main, sees(text)).0, outcome, "{text:?} in {main}");
    }
    for main in UNSEEN {
        assert_eq!(step(main, sees("Ana")).0, "expectation_failed", "{main}");
        let absent = json!({"expect_absent": {"target": {"page": true}, "text": "Ana"}});
        assert_eq!(step(main, absent).0, "ok", "{main}");
    }
}

/// What stands in `main`, and what the link "Open", the heading "At risk", the label "Title" and the
/// ID `assignment-5` mean there.
const TARGETS: [(&str, &str, &str); 24] = [
    ("link", "<p>Open</p>", "not_found"),
    ("link", "<a href=\"/a\">Open it</a>", "not_found"),
    ("link", "<a href=\"/a\">\n  Open\n</a>", "ok"),
    (
        "link",
        "<a href=\"/a\">Open</a> <a href=\"/a\">Open</a>",
        "ambiguous_target",
    ),
    (
        "link",
        "<a href=\"/a\" hidden>Open</a> <a href=\"/a\">Open</a>",
        "ok",
    ),
    ("heading", "<p>At risk</p>", "not_found"),
    ("heading", "<section><h2>At risk</h2></section>", "ok"),
    (
        "heading",
        "<section><p>New</p> <h4>At risk</h4></section>",
        "ok",
    ),
    ("heading", "<h1>At risk</h1>", "ok"),
    ("heading", "<div><h2>At risk</h2></div>", "not_found"),
    (
        "heading",
        "<section><h2>Pupils</h2> <h3>At risk</h3></section>",
        "not_found",
    ),
    (
        "heading",
        "<section><div><h2>At risk</h2></div></section>",
        "not_found",
    ),
    (
        "heading",
        "<h1>At risk</h1> <section><h2>At risk</h2></section>",
        "ambiguous_target",
    ),
    (
        "heading",
        "<section hidden><h2>At risk</h2></section>",
        "not_found",
    ),
    (
        "label",
        "<label for=\"t\">Title</label> <input id=\"x\">",
        "not_found",
    ),
    (
        "label",
        "<label for=\"t\">Title</label> <input id=\"t\" value=\"Open\">",
        "ok",
    ),
    (
        "label",
        "<label>Title <input></label> <label>Title <input></label>",
        "ambiguous_target",
    ),
    ("data_id", "<p id=\"assignment-55\">Open</p>", "not_found"),
    ("data_id", "<p id=\"assignment-5\">Open</p>", "ok"),
    (
        "data_id",
        "<p id=\"assignment-5\">Open</p> <p id=\"assignment-5\">Open</p>",
        "ambiguous_target",
    ),
    (
        "data_id",
        "<p id=\"assignment-5\" hidden>Open</p>",
        "not_found",
    ),
    ("page", "", "ok"),
    ("page", "</main><main hidden>Open</main>", "ok"),
    ("page", "</main><main>Open</main>", "ambiguous_target"),
];

#[test]
fn a_selector_needs_exactly_one() {
    let names = json!({"link": "Open", "heading": "At risk", "label": "Title", "data_id": "assignment-5", "page": true});
    for (kind, main, outcome) in TARGETS {
        let target = json!({kind: names[kind]});
        // A missing target is no proof that the text is absent.
        let absent = json!({"expect_absent": {"target": target, "text": "nobody"}});
        assert_eq!(step(main, absent).0, outcome, "{kind} in {main}");
        let contains = if kind == "heading" { "At risk" } else { "Open" };
        if kind != "page" {
            assert_eq!(
                step(main, shows(target, contains)).0,
                outcome,
                "{kind} in {main}"
            );
        }
    }
    let no_main = Site::new().on(
        "GET /",
        page(200, "<!doctype html><body><p>Open</p></body>"),
    );
    let (words, _) = steps(no_main, json!([{"open": "/"}, sees("Open")]));
    assert_eq!(words, ["ok", "not_found"]);

    // A data ID leads to the element if it is a link, or else to the only link in it.
    let row = |links: &str| format!("<ul><li id=\"assignment-5\">{links}</li></ul>");
    for (main, outcome) in [
        (
            "<a id=\"assignment-5\" href=\"/a\">Open</a>".to_owned(),
            "ok",
        ),
        (row("<b>Leaves</b> <a href=\"/a\">Open</a>"), "ok"),
        (
            row("<a href=\"/a\">Open</a> <a href=\"/a\">Open</a>"),
            "ambiguous_target",
        ),
        (row("Leaves"), "not_found"),
        (row("<a>Open</a>"), "not_found"),
    ] {
        let follow = json!({"follow": {"data_id": "assignment-5"}});
        let (word, asked) = step(&main, follow);
        assert_eq!(word, outcome, "{main}");
        assert_eq!(asked.len(), usize::from(word == "ok"), "{main}");
    }
    let without_address = step("<a>Open</a>", json!({"follow": {"link": "Open"}}));
    assert_eq!(without_address, ("not_found".to_owned(), vec![]));
}

const TWO_GROUPS: &str = r#"<fieldset>
<legend>Plant</legend>
<label><input type="radio" name="plant" checked> Fern</label>
<fieldset>
<legend>Colour</legend>
<label><input type="radio" name="colour" checked> Red</label>
<label><input type="radio" name="colour"> Green</label>
</fieldset>
</fieldset>"#;

/// The same name in two forms makes two groups.
const TWO_FORMS: &str = r#"<form>
<fieldset><legend>Colour</legend> <label><input type="radio" name="c" checked> Red</label></fieldset>
</form>
<form>
<fieldset><legend>Colour</legend> <label><input type="radio" name="c" checked> Red</label></fieldset>
</form>"#;

const ONE_LEGEND_FOR_TWO: &str = r#"<fieldset>
<legend>Plant</legend>
<label><input type="radio" name="plant" checked> Fern</label>
<label><input type="radio" name="colour" checked> Red</label>
</fieldset>"#;

/// What stands in `main`, a label, and what its field holds.
const LABELS: [(&str, &str, Result<&str, &str>); 21] = [
    (
        "<label for=\"t\">Title</label> <input id=\"t\" value=\"x\">",
        "Title",
        Ok("x"),
    ),
    ("<label>Title <input value=\"x\"></label>", "Title", Ok("x")),
    (
        "<label><b>Title</b> of <i>it</i> <input value=\"x\"></label>",
        "Title of it",
        Ok("x"),
    ),
    (
        "<label for=\"t\">Title <input value=\"x\"></label> <input id=\"t\" value=\"y\">",
        "Title",
        Ok("y"),
    ),
    (
        "<label for=\"gone\">Title <input value=\"x\"></label>",
        "Title",
        Err("not_found"),
    ),
    (
        "<label>Class <select><option>7a</option> <option>7b</option></select></label>",
        "Class",
        Ok("7a"),
    ),
    (
        "<label>Work <textarea>draft</textarea></label>",
        "Work",
        Ok("draft"),
    ),
    (
        "<label for=\"t\">Title</label> <label for=\"t\">Name</label> <input id=\"t\" value=\"x\">",
        "Name",
        Ok("x"),
    ),
    (
        "<label for=\"t\">Title</label> <input id=\"t\" value=\"x\"> <input id=\"t\" value=\"y\">",
        "Title",
        Ok("x"),
    ),
    (
        "<label>Title <input> <input></label>",
        "Title",
        Err("ambiguous_target"),
    ),
    (
        "<label for=\"t\">Title</label> <input type=\"hidden\" id=\"t\">",
        "Title",
        Err("not_found"),
    ),
    (
        "<label for=\"t\">Title</label> <p id=\"t\">x</p>",
        "Title",
        Err("not_found"),
    ),
    ("<p>Title <input></p>", "Title", Err("not_found")),
    // A button can have the same name as a field, and it is no field.
    (
        "<label>Search <input value=\"x\"></label> <button>Search</button>",
        "Search",
        Ok("x"),
    ),
    ("<button>Search</button>", "Search", Err("not_found")),
    // A group of radio buttons has its legend, and only the nearest one.
    (TWO_GROUPS, "Plant", Ok("Fern")),
    (TWO_GROUPS, "Colour", Ok("Red")),
    (TWO_GROUPS, "Red", Err("not_found")),
    (ONE_LEGEND_FOR_TWO, "Plant", Err("ambiguous_target")),
    (TWO_FORMS, "Colour", Err("ambiguous_target")),
    (
        "<fieldset><legend>Plant</legend> <input value=\"x\"></fieldset>",
        "Plant",
        Err("not_found"),
    ),
];

#[test]
fn labels_name_controls() {
    for (main, label, value) in LABELS {
        let (value, outcome) = match value {
            Ok(value) => (value, "ok"),
            Err(reason) => ("", reason),
        };
        assert_eq!(
            step(main, holds(label, value)).0,
            outcome,
            "{label} in {main}"
        );
    }
    // A button's label is what stands on it.
    for (button, outcome) in [
        ("<button>Save</button>", "ok"),
        ("<button type=\"submit\"><b>Save</b></button>", "ok"),
        ("<input type=\"submit\" value=\"Save\">", "ok"),
        ("<button type=\"button\">Save</button>", "not_found"),
        ("<input type=\"button\" value=\"Save\">", "not_found"),
        ("<button type=\"reset\">Save</button>", "not_found"),
    ] {
        let shown = shows(json!({"label": "Save"}), "Save");
        assert_eq!(step(button, shown).0, outcome, "{button}");
    }
}

const WEEKS: &str = r#"<ul>
<li>Week 51
<label>Done <input type="checkbox"></label>
<ul>
<li id="assignment-4">Read the chart <label>Done <input type="checkbox"></label></li>
<li id="assignment-5">Choose a plant <label>Done <input type="checkbox" checked></label></li>
</ul>
</li>
</ul>
<table>
<tr><th>Choose a colour</th> <th>Done</th></tr>
<tr><td>Shadow, first try</td> <td><label for="far">Done</label></td></tr>
<tr><td>Shadow, second try</td> <td></td></tr>
<tr id="assignment-6"><td>Birds</td> <td><input type="checkbox" id="far" checked></td></tr>
</table>
<a id="assignment-7" href="/a">Open</a> <a href="/b">Open</a>"#;

#[test]
fn within_is_the_innermost_place() {
    for (within, outcome) in [
        (json!({"item": "Choose a plant"}), "ok"),
        (json!({"data_id": "assignment-5"}), "ok"),
        (json!({"data_id": "assignment-4"}), "expectation_failed"),
        // The week holds all three boxes.
        (json!({"item": "Week 51"}), "ambiguous_target"),
        // Two rows have the text, and none of them is taken.
        (json!({"item": "Shadow"}), "ambiguous_target"),
        (json!({"item": "Shadow, second"}), "not_found"),
        (json!({"item": "Rain"}), "not_found"),
        // A row of headings is no item.
        (json!({"item": "Choose a colour"}), "not_found"),
        // The label of this box stands in another row, and that row does not have the box.
        (json!({"item": "Shadow, first"}), "not_found"),
        (json!({"item": "Birds"}), "ok"),
        (json!({"data_id": "assignment-6"}), "ok"),
    ] {
        let field = json!({"label": "Done", "within": within, "value": "on"});
        let (word, _) = step(WEEKS, json!({"expect_field": field}));
        assert_eq!(word, outcome, "{within}");
    }
    // The place can be the link itself.
    let link = json!({"link": "Open", "within": {"data_id": "assignment-7"}});
    let (word, asked) = step(WEEKS, json!({"follow": link}));
    assert_eq!((word.as_str(), asked[0].what.as_str()), ("ok", "GET /a"));
}

const STEPS: &str = r#"<section>
<h2>Short steps</h2>
<table>
<thead><tr><th>Pupil</th> <th>Missing</th></tr></thead>
<tbody>
<tr id="person-pupil-1"><th scope="row">Ana Mără</th> <td>2 <ul><li>Shadow</li> <li>Leaves</li></ul></td></tr>
<tr id="person-pupil-2"><th scope="row">Dorian O'Vale</th> <td>0</td></tr>
</tbody>
</table>
<ol>
<li>One</li>
<li hidden>Nobody</li>
<li>Two <ol><li>Inside</li></ol></li>
<li>Three</li>
</ol>
</section>
<section>
<h2>Nothing yet</h2>
</section>"#;

#[test]
fn items_are_counted_and_ordered() {
    let steps = json!({"heading": "Short steps"});
    let row = json!({"data_id": "person-pupil-1"});
    for (place, count, number, outcome) in [
        (&steps, "exactly", 4, "expectation_failed"),
        (&steps, "exactly", 5, "ok"),
        (&steps, "exactly", 6, "expectation_failed"),
        (&steps, "at_least", 5, "ok"),
        (&steps, "at_least", 6, "expectation_failed"),
        (&steps, "at_most", 4, "expectation_failed"),
        (&steps, "at_most", 5, "ok"),
        // The row itself is the place, so only the tasks in it count.
        (&row, "exactly", 2, "ok"),
        (&json!({"page": true}), "exactly", 5, "ok"),
        (&json!({"heading": "Nothing yet"}), "exactly", 0, "ok"),
        (
            &json!({"heading": "No such list"}),
            "exactly",
            0,
            "not_found",
        ),
    ] {
        let (word, _) = step(STEPS, json!({"expect_count": {"in": place, count: number}}));
        assert_eq!(word, outcome, "{place}: {count} {number}");
    }
    let five = ["Ana Mără", "Dorian O'Vale", "One", "Two", "Three"];
    let swapped = ["Dorian O'Vale", "Ana Mără", "One", "Two", "Three"];
    let six = ["Ana Mără", "Dorian O'Vale", "One", "Two", "Three", "Three"];
    for (place, texts, outcome) in [
        (&steps, json!(five), "ok"),
        (&steps, json!(swapped), "expectation_failed"),
        (&steps, json!(five[..4]), "expectation_failed"),
        (&steps, json!(six), "expectation_failed"),
        (&row, json!(["Shadow", "Leaves"]), "ok"),
        (&row, json!(["Leaves", "Shadow"]), "expectation_failed"),
    ] {
        let (word, _) = step(
            STEPS,
            json!({"expect_order": {"in": place, "texts": texts}}),
        );
        assert_eq!(word, outcome, "{place}: {texts}");
    }
}

/// A control, and what the field holds.
const FIELDS: [(&str, &str); 17] = [
    (
        "<input value=\" Say &quot;hi&quot;  now\">",
        " Say \"hi\"  now",
    ),
    ("<input>", ""),
    ("<input type=\"number\" value=\"3\">", "3"),
    (
        "<input type=\"datetime-local\" value=\"2026-12-24T16:00\">",
        "2026-12-24T16:00",
    ),
    ("<input value=\"x\" disabled>", "x"),
    ("<input value=\"x\" readonly>", "x"),
    // The parser leaves out the first line break, as a browser does.
    (
        "<textarea>\r\n  one\r\n\r\ntwo </textarea>",
        "  one\n\ntwo ",
    ),
    ("<input type=\"checkbox\" value=\"7\">", ""),
    ("<input type=\"checkbox\" value=\"7\" checked>", "on"),
    (
        "<select><option>7a</option> <option value=\"b\" selected>\n 7b </option></select>",
        "7b",
    ),
    (
        "<select><option selected>7a</option> <option selected>7b</option></select>",
        "7b",
    ),
    (
        "<select><option>7a</option> <option>7b</option></select>",
        "7a",
    ),
    (
        "<select><option disabled>Choose</option> <option>7b</option></select>",
        "7b",
    ),
    (
        "<select><optgroup disabled><option>7a</option></optgroup> <option>7b</option></select>",
        "7b",
    ),
    (
        "<select><option disabled selected>Choose</option> <option>7b</option></select>",
        "Choose",
    ),
    ("<select><option disabled>Choose</option></select>", ""),
    ("<select></select>", ""),
];

#[test]
fn fields_show_their_value() {
    for (control, value) in FIELDS {
        let main = format!("<label>Field {control}</label>");
        assert_eq!(step(&main, holds("Field", value)).0, "ok", "{control}");
        if !control.starts_with("<select") {
            let other = if value == "on" { "" } else { "on" };
            let (word, _) = step(&main, holds("Field", other));
            assert_eq!(word, "expectation_failed", "{control}");
        }
    }
    let group = |checked: &str| {
        let red =
            format!("<label><input type=\"radio\" name=\"c\" value=\"r\"{checked}> Red</label>");
        let green = "<label><input type=\"radio\" name=\"c\" value=\"g\"> Green</label>";
        format!("<fieldset><legend>Colour</legend> {red} {green}</fieldset>")
    };
    assert_eq!(step(&group(" checked"), holds("Colour", "Red")).0, "ok");
    assert_eq!(step(&group(""), holds("Colour", "")).0, "ok");

    // The class that is not chosen is not the value, and not the text of the field as a target.
    let class = "<label>Class <select><option>7a</option> <option>7b</option></select></label>";
    assert_eq!(step(class, holds("Class", "7b")).0, "expectation_failed");
    let shown = |text: &str| step(class, shows(json!({"label": "Class"}), text)).0;
    assert_eq!(shown("7a"), "ok");
    assert_eq!(shown("7b"), "expectation_failed");
}

#[test]
fn hostile_pages_end() {
    let visit = |status: u16, page_of: Vec<u8>| {
        let site = Site::new().on("GET /", page(status, page_of));
        steps(site, json!([{"open": "/"}, sees(END)])).0
    };
    for (name, bytes) in hostile_pages::readable() {
        assert_eq!(visit(200, bytes), ["ok", "ok"], "{name}");
    }
    for (name, bytes) in hostile_pages::too_much() {
        assert_eq!(visit(200, bytes), ["request_failed", "-"], "{name}");
    }
    // A version can also send a status that does not exist.
    for status in [0, 99, 600, 999] {
        let words = visit(status, END.into());
        assert_eq!(words, ["request_failed", "-"], "{status}");
    }
}

/// The code writer is told so: the text is the name, and nothing else.
#[test]
fn a_name_with_something_added_is_another_name() {
    let plan =
        "<section><h2>Plan</h2><form method=\"post\"><button>Save+</button></form></section>";
    let save = |form: Value| json!({"submit": {"form": form, "fields": []}});
    let mut by_button = save(json!({"heading": "Plan"}));
    by_button["submit"]["button"] = json!("Save");
    for (looks, main) in [
        (
            shows(json!({"link": "Falling behind"}), "Falling"),
            "<a href=\"/a\">Falling behind+</a>",
        ),
        (
            shows(json!({"heading": "At risk"}), "At"),
            "<section><h2>At risk+</h2></section>",
        ),
        (
            holds("Title", ""),
            "<label for=\"t\">Title+</label> <input id=\"t\">",
        ),
        (
            holds("Colour", ""),
            "<fieldset><legend>Colour+</legend> <label><input type=\"radio\"> Red</label></fieldset>",
        ),
        (by_button, plan),
        (save(json!({"label": "Save"})), plan),
    ] {
        let arrow = " <span aria-hidden=\"true\">→</span>";
        for (added, outcome) in [("", "ok"), (arrow, "not_found"), (" (3)", "not_found")] {
            let main = main.replace('+', added);
            assert_eq!(step(&main, looks.clone()).0, outcome, "{looks} in {main}");
        }
    }
}

/// The contract's list of elements inside a line of text. All others separate words.
const IN_A_LINE: [&str; 25] = [
    "a", "abbr", "b", "bdi", "bdo", "cite", "code", "data", "dfn", "em", "i", "kbd", "mark", "q",
    "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr",
];

#[test]
fn cells_are_separate_words() {
    for main in [
        "<table><tr><td>Ana</td><td>7b</td></tr></table>",
        "<p>Ana</p><p>7b</p>",
        "<p>Ana<br>7b</p>",
        "<ul><li>Ana</li><li>7b</li></ul>",
        "<p><label>Ana</label>7b</p>",
        "<p>Ana<ins>7b</ins></p>",
        "<p>Ana<del>7b</del></p>",
        "<p>Ana<font>7b</font></p>",
    ] {
        assert_eq!(step(main, sees("Ana 7b")).0, "ok", "{main}");
    }
    for element in IN_A_LINE {
        let main = format!("<p>An<{element}>a</{element}></p>");
        assert_eq!(step(&main, sees("Ana")).0, "ok", "{main}");
    }
}
