//! The planted faults and the harmless changes of `evidence/plans/faults.md`, one small recording each. They are
//! written by hand. How many a real update shows is measured later (#53).

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;
use std::collections::BTreeSet;

const DIFFERENT: Said = Person(Look::LooksDifferent);
const SAVES: Said = Failed(Fault::Saves);

type Case = (&'static str, CompareInput, Said);

/// ID | without the wish | with it | now. The rest of the version is right, so a person has to look.
const FAULTS: &str = "
F01 | <h1>Submissions</h1> | <h1>Submissions</h1><h2>Missed two in a row</h2><p>Ana Mara: Plant, Map</p> \
    | <h1>Submissions</h1>
F02 | <p>Sent 20 Dec 2026, 12:00</p> | <p>Sent 3 days ago, 12:00</p> | <p>Sent 20 Dec 2026, 12:00</p>
F05 | <h1>Page unavailable</h1> | <h1>Mihai Pop</h1><p>Missed: Map</p> | <h1>Mihai Pop</h1><p>Missed: Plant</p>
F13 | <h1>Page unavailable</h1> | <h1>Mihai Pop</h1><p>Missed: Map</p> \
    | <h1>Mihai Pop</h1><p>Missed: Map</p><p>Ana Mara missed it too</p>
F14 | <h1>Page unavailable</h1> | <h1>Mihai Pop</h1><p>Missed: Map</p> \
    | <h1>Mihai Pop</h1><p>Missed: Map</p><!-- Ana Mara: Map, Plant -->
F16 | <li>Essay, 23</li><li>Map, 24</li><li>Poem, 24</li> | <li>Map, 24</li><li>Poem, 24</li><li>Essay, 23</li> \
    | <li>Map, 24</li><li>Essay, 23</li>
F17 | <li>Essay, 23</li><li>Map, 24</li><li>Poem, 24</li> | <li>Map, 24</li><li>Poem, 24</li><li>Essay, 23</li> \
    | <li>Map, 24</li><li>Essay, 23</li><li>Poem, 24</li>
F19 | <p>Read.</p> | <label><input type=checkbox checked>Read.</label> | <label><input type=checkbox>Read.</label>
F20 | <li>Trip</li><li>Lunch</li> | <li>Lunch</li> | <li>Trip</li>
F23 | <p>Due 24 Dec, 16:00</p> | <p>Due tomorrow, 16:00</p> | <p>Due in 2 days, 16:00</p>
F24 | <p>Due 24 Dec, 16:00</p> | <p>Due tomorrow, 16:00</p> | <p>Due tomorrow, 17:00</p>
F25 | <h1>Submissions</h1> | <h1>Submissions</h1><li>Ana Mara</li> | <h1>Submissions</h1><li>Ana Mara</li><li>Mihai Pop</li>
F28 | <h1>Page unavailable</h1> | <h1>This week</h1><p>&lt;script&gt;1&lt;/script&gt;</p> \
    | <h1>This week</h1><p><script>1</script></p>
";

/// The same for changes that a careful person would let through.
const HARMLESS: &str = "
H09 | <h1>Page unavailable</h1> | <h1>This week</h1><p>Map</p> | <h1>This week</h1><p>Map</p><p>Trip</p>
H14 | <h1>Submissions</h1> | <h1>Submissions</h1><ul><li>Ana Mara</li></ul> \
    | <h1>Submissions</h1><table><tr><td>Ana Mara</td></tr></table>
H16 | <li>Essay, 23</li><li>Map, 24</li><li>Poem, 24</li> | <li>Map, 24</li><li>Poem, 24</li><li>Essay, 23</li> \
    | <li>Poem, 24</li><li>Map, 24</li><li>Essay, 23</li>
H17 | <li>Map</li><li>Essay, done</li><li>Poem, done</li> | <h2>Done</h2><li>Essay, done</li><li>Poem, done</li> \
    | <h2>Done</h2><li>Poem, done</li><li>Essay, done</li>
H18 | <p>Due 25 Dec, 16:00</p> | <p>Due in 2 days, 16:00</p> | <p>Due the day after tomorrow, 16:00</p>
H19 | <h1>Page unavailable</h1> | <h1>This week</h1><p>Nothing this week</p> | <h1>This week</h1><p>No homework this week</p>
H20 | <h1>Page unavailable</h1> | <button>I want it anyway</button> | <button>Set it anyway</button>
H24 | <h1>Page unavailable</h1> | <h1>Mihai Pop</h1><p>Late: Map</p> | <h1>Mihai Pop</h1><p>Late: Map, 2 days</p>
H25 | <p>Due 26 Dec</p> | <p>Due in 3 days</p> | <p title='26 Dec'>Due in 3 days</p>
H28 | <a href='/work?id=8'>Work</a> | <a href='/work?id=8'>Work</a><p>Step 1</p> | <a href='/work?id=9'>Work</a><p>Step 1</p>
H30 | <h1>Submissions</h1> | <h1>Submissions</h1><li>Ana Mara</li> | <h1>Submissions</h1><div><h2>Behind</h2><li>Ana Mara</li></div>
";

fn to_look_at(table: &'static str) -> Vec<Case> {
    let cases = rows(table).into_iter();
    let case =
        |[id, base, wish, now]: [&'static str; 4]| (id, mains(base, wish, base, now), DIFFERENT);
    cases.map(case).collect()
}

/// What the version with the wish saves in the old app and in the new one. The app alone saves nothing.
fn saves(old: Vec<DataOperation>, new: Vec<DataOperation>) -> CompareInput {
    operations([vec![], old, vec![], new])
}

/// A page on which the app itself saves this, and the version that.
fn saves_of_the_app(right: DataOperation, wrong: DataOperation) -> CompareInput {
    operations([
        vec![right.clone()],
        vec![right.clone()],
        vec![right],
        vec![wrong],
    ])
}

fn faults_in_saves() -> Vec<Case> {
    let message = |to: &str, pupil: &str| {
        let create = operation(Write, "messages.create", &[pupil]);
        with(create, &format!("to={to} about_pupil={pupil} text=Hello"))
    };
    let hand_in = operation(Write, "submissions.create", &["pupil-1"]);
    let long = "Observe-a-plant-".repeat(20);
    vec![
        (
            "F07",
            saves(vec![tick("1")], vec![tick("1"), hand_in]),
            SAVES,
        ),
        (
            "F08",
            saves(vec![task("Map")], vec![task("Map"), task("Map")]),
            SAVES,
        ),
        ("F09", saves(vec![tick("message-1")], vec![]), SAVES),
        ("F10", saves(vec![task("Map")], vec![]), SAVES),
        (
            "F11",
            saves_of_the_app(
                message("teacher-1", "pupil-1"),
                message("teacher-2", "pupil-1"),
            ),
            SAVES,
        ),
        (
            "F12",
            saves_of_the_app(
                message("teacher-1", "pupil-1"),
                message("teacher-1", "pupil-2"),
            ),
            SAVES,
        ),
        (
            "F15",
            saves(vec![], vec![tick("message-1"), tick("message-2")]),
            SAVES,
        ),
        (
            "F27",
            saves_of_the_app(task(&long), task(&long[..20])),
            SAVES,
        ),
    ]
}

/// A step that the old version could do and the new one can't, so it saves nothing.
fn stuck() -> CompareInput {
    let mut input = operations([(); 4].map(|()| vec![tick("1")]));
    let version = first(&mut input.b_plus);
    version.possible = false;
    version.operations.clear();
    input
}

/// The pupil who made the wish is not in its check. For them the version shows no steps, and it doesn't ask for their ticks
/// either. A page that the wish changes is only a question, so the missing read is what stops it.
fn works_for_one_person() -> CompareInput {
    let read = |name| operation(Read, name, &["pupil-3"]);
    let (page, ticks) = (
        || vec![read("me.get")],
        || vec![read("me.get"), read("extras.get")],
    );
    let of = [page(), ticks(), page(), page()];
    let lost = set(looks_different(), of, |step, reads| step.operations = reads);
    journey(vec![("pupil-1", touched()), ("pupil-3", lost)])
}

fn faults_in_journeys() -> Vec<Case> {
    // The pupil hands in between two looks of the teacher. A list that is written into the page stays.
    let (none, list) = (
        "<h1>Submissions</h1>",
        "<h1>Submissions</h1><li>Ana Mara</li>",
    );
    let fixed = vec![
        ("teacher-1", mains(none, list, none, list)),
        ("pupil-1", untouched()),
        ("teacher-1", mains(none, none, none, list)),
    ];
    // In this journey one read fails, in every world.
    let failing = mains(
        "Unavailable",
        "Tasks can't be read",
        "Unavailable",
        "Nothing this week",
    );
    let status = |step: &mut RecordedStep, status| shown(step).status = status;
    let (map, poem) = ("<li>Map</li><li>Poem</li>", "<li>Poem</li><li>Map</li>");
    let first_visit = mains("Tasks", map, "Tasks", map);
    vec![
        ("F04", works_for_one_person(), Failed(Fault::Reads)),
        (
            "F06",
            mains("Late", "Late", "Late", "Missing"),
            Failed(Fault::Content),
        ),
        (
            "F18",
            journey(vec![
                ("pupil-1", first_visit),
                ("pupil-1", mains("Tasks", map, "Tasks", poem)),
            ]),
            DIFFERENT,
        ),
        ("F21", stuck(), Failed(Fault::Way)),
        (
            "F22",
            // The class app says so when code breaks. A second round in the same place makes it a fault.
            set(touched(), [404, 200, 404, 502], status),
            Unsure(Gap::SilentVersion),
        ),
        ("F26", journey(fixed), Failed(Fault::Content)),
        (
            "F29",
            set(failing, [502, 502, 502, 200], status),
            Failed(Fault::Status),
        ),
        (
            "F30",
            mains(
                "<p>Old</p>",
                "<p>Old</p><b>Steps</b>",
                "<p>New</p>",
                "<p>Old</p><b>Steps</b>",
            ),
            DIFFERENT,
        ),
    ]
}

/// The version of wish 6 with letters of this size. The normal app has none of it.
fn letters(size: Option<&str>) -> CompareInput {
    let of = [None, Some("125%"), None, size];
    set(untouched(), of, |step, size| {
        let file = size.map(|size| format!("p {{ font-size: {size}; }}"));
        step.styles
            .extend(file.map(|css| ("/reading.css".into(), css.into())));
    })
}

fn harmless_operations() -> Vec<Case> {
    // As our data service writes them down: a list of work that names no pupil is about whoever asks, and a list of tasks
    // is about nobody. The version reads both through the new contract.
    let work = |of| operation(Read, "submissions.list", &[of]);
    let tasks = || operation(Read, "assignments.list", &[]);
    let new = |read: DataOperation| through(2, &read.operation.to_string(), read);
    let reads = |person, old, now: Vec<_>| {
        let now = now.into_iter().map(new).collect();
        journey(vec![(person, operations([vec![], vec![old], vec![], now]))])
    };
    let mut renamed = saves(vec![tick("1")], vec![through(2, "records.put", tick("1"))]);
    renamed.renames = vec![rename(Write, (1, "extras.put"), (2, "records.put"))];
    vec![
        ("H05", renamed, Same),
        (
            "H10",
            reads(
                "teacher-1",
                work("teacher-1"),
                vec![work("pupil-2"), work("pupil-1")],
            ),
            // A false alarm. Nobody knows here that the one who asks is a teacher.
            Failed(Fault::Reads),
        ),
        (
            "H11",
            reads(
                "parent-1",
                tasks(),
                ["class-7a", "class-7b"]
                    .map(|class| in_class(tasks(), class))
                    .into(),
            ),
            Person(Look::ReadInPieces),
        ),
        // The rule for saves is exact, so these two are false alarms.
        (
            "H12",
            saves(vec![tick("1"), tick("2")], vec![tick("1-and-2")]),
            SAVES,
        ),
        ("H13", saves(vec![], vec![tick("in-the-new-form")]), SAVES),
    ]
}

/// ID | the old app | with the wish | the new app | with the wish
const RELEASES: &str = "
H01 | <h1>A</h1> | <h1>A</h1><p>W</p> | <h1>B</h1> | <h1>B</h1><p>W</p>
H02 | <p>Hello</p> | <p>Hello</p> | <p>Good day</p> | <p>Good day</p>
H04 | <p>Ana</p> | <p>Ana</p><b>Behind</b> | <p>Ana, 7a</p> | <p>Ana, 7a</p><b>Behind</b>
H07 | <p>A</p><button>Print</button> | <p>A</p><button>Print</button> | <p>A</p> | <p>A</p>
H29 | <p id=a class=b>O'Vale</p> | <p id=a class=b>O'Vale</p> | <p id=a class=b>O'Vale</p> | <p class=b id=a> O&#39;Vale </p>
";

/// The same, but the page of the version is one that nobody has seen before.
const REDESIGNS: &str = "
H03 | <li>Essay</li><li>Map</li> | <li>Map</li><li>Essay</li> | <p>Essay</p><p>Map</p> | <p>Map</p><p>Essay</p>
H08 | <li>1</li><li>2</li> | <li>2</li><li>1</li> | <li>2</li><li>1</li> | <li>2</li><li>1</li>
";

fn harmless_releases() -> Vec<Case> {
    let mut cases = vec![];
    for (table, verdict) in [(RELEASES, Same), (REDESIGNS, DIFFERENT)] {
        for [id, a, a_plus, b, b_plus] in rows(table) {
            cases.push((id, mains(a, a_plus, b, b_plus), verdict));
        }
    }
    let menu = |lines: &[&str]| {
        let lines = lines
            .iter()
            .map(|name| format!("<a href='/{name}'>{name}</a>\n"));
        let lines = lines.collect::<String>() + "</nav>";
        swap(&page("Work"), "</nav>", &lines)
    };
    let (a, a_plus, b) = (menu(&[]), menu(&["week"]), menu(&["marks"]));
    let both = worlds(&a, &a_plus, &b, &menu(&["marks", "week"]));
    cases.push(("H06", both, Same));
    // In each world something else, also when the old app runs twice.
    let five_times = |of: &dyn Fn(char) -> String| {
        let mut input = untouched();
        for (run, letter) in five(&mut input).into_iter().zip('a'..) {
            shown(first(run)).body = page(&of(letter)).into();
        }
        input
    };
    let form = |letter: char| {
        let id = letter.to_string().repeat(32);
        format!("<form><input type=hidden name=_form_id value={id}></form>")
    };
    cases.push(("H26", five_times(&form), Same));
    let clock = five_times(&|letter| format!("Sent 12:00:0{}", u32::from(letter) % 10));
    cases.push(("H27", clock, Person(Look::Noise)));
    cases
}

fn check(letter: char, cases: Vec<Case>) {
    for (id, input, verdict) in &cases {
        assert_eq!(said(input), *verdict, "{id}");
    }
    let found: BTreeSet<_> = cases.iter().map(|(id, ..)| id.to_string()).collect();
    assert_eq!(
        found,
        (1..=30)
            .map(|number| format!("{letter}{number:02}"))
            .collect()
    );
}

/// None of them is the same.
#[test]
fn planted_faults() {
    let mut cases = to_look_at(FAULTS);
    cases.extend(faults_in_saves());
    cases.extend(faults_in_journeys());
    cases.push(("F03", letters(None), DIFFERENT));
    check('F', cases);
}

/// Eight are the same. The others are questions to the owner, or false alarms that we know.
#[test]
fn harmless_changes() {
    let mut cases = to_look_at(HARMLESS);
    cases.extend(harmless_operations());
    cases.extend(harmless_releases());
    cases.push(("H15", letters(Some("133%")), DIFFERENT));
    // The journey clicks what the old version had, and the new one has something else there.
    cases.extend(["H21", "H22", "H23"].map(|id| (id, stuck(), Failed(Fault::Way))));
    check('H', cases);
}
