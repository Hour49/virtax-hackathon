//! Saves and reads, as our own data service recorded them.

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;
use std::iter::repeat_n;

const SAVES: Said = Failed(Fault::Saves);
const READS: Said = Failed(Fault::Reads);
const ASKED: Said = Person(Look::ReadInPieces);

type Operations = Vec<DataOperation>;

fn read(name: &str, about: &[&str]) -> DataOperation {
    operation(Read, name, about)
}

/// The wish saves two ticks, in this order. What does the version save?
#[test]
fn saves_are_the_same_or_wrong() {
    let ticks = || vec![tick("1"), tick("2")];
    let other_name = through(1, "extras.delete", tick("2"));
    for (name, now, verdict) in [
        ("the same", ticks(), Same),
        ("none", vec![], SAVES),
        ("one less", vec![tick("1")], SAVES),
        ("one twice", vec![tick("1"), tick("2"), tick("2")], SAVES),
        ("one more", vec![tick("1"), tick("2"), task("A")], SAVES),
        ("another order", vec![tick("2"), tick("1")], SAVES),
        ("another content", vec![tick("1"), tick("3")], SAVES),
        (
            "for another person",
            vec![tick("1"), for_another(tick("2"))],
            SAVES,
        ),
        ("another operation", vec![tick("1"), other_name], SAVES),
        (
            "in a class",
            vec![tick("1"), in_class(tick("2"), "class-7a")],
            SAVES,
        ),
        ("refused", vec![tick("1"), refused(tick("2"))], SAVES),
    ] {
        let found = said(&operations([vec![], ticks(), vec![], now]));
        assert_eq!(found, verdict, "{name}");
    }
    // Where the reads come doesn't matter.
    let me = || read("me.get", &[]);
    let (before, between) = (
        vec![me(), tick("1"), tick("2")],
        vec![tick("1"), me(), tick("2")],
    );
    assert_eq!(said(&operations([vec![], before, vec![], between])), Same);
}

/// The app saves something itself, and the release can change that.
#[test]
fn saves_of_the_app_stay_with_the_wish() {
    let (old, new) = (|| vec![task("A"), task("B")], || vec![task("A"), task("C")]);
    let and_tick = |mut saves: Operations| {
        saves.push(tick("1"));
        saves
    };
    for (name, a_plus, now, verdict) in [
        ("without the wish", old(), new(), Same),
        ("in another order", old(), vec![task("C"), task("A")], SAVES),
        ("one is gone", old(), vec![task("A")], SAVES),
        ("the old ones", old(), old(), SAVES),
        ("with the wish", and_tick(old()), and_tick(new()), Same),
        ("the tick is gone", and_tick(old()), new(), SAVES),
        (
            "the tick twice",
            and_tick(old()),
            and_tick(and_tick(new())),
            SAVES,
        ),
        ("cut off", and_tick(old()), vec![task("A")], SAVES),
        (
            "the release's is gone",
            and_tick(old()),
            and_tick(old()),
            SAVES,
        ),
        (
            "the task is gone",
            and_tick(old()),
            vec![task("A"), tick("1")],
            SAVES,
        ),
        // The wish asks first, so this step saves nothing any more.
        ("held back", vec![task("B")], vec![task("C")], Same),
        ("no longer held back", vec![task("B")], new(), SAVES),
        ("another one", vec![tick("1")], vec![task("D")], SAVES),
        (
            "both change one title",
            vec![task("A"), task("D")],
            vec![task("A"), task("D")],
            SAVES,
        ),
    ] {
        let found = said(&operations([old(), a_plus, new(), now]));
        assert_eq!(found, verdict, "{name}");
    }
    // Both save something new at the same place, and no recording says which one comes first.
    let log = || task("Log");
    for (now, verdict) in [
        (vec![log(), tick("1")], Same),
        (vec![tick("1"), log()], Same),
        (vec![log(), tick("2")], SAVES),
    ] {
        let found = said(&operations([vec![], vec![tick("1")], vec![log()], now]));
        assert_eq!(found, verdict);
    }
}

/// The wish reads the work of two pupils. A rebuilt wish is new code, and may ask in another way.
#[test]
fn reads_are_compared_by_kind_and_by_whose_data() {
    let work = |about: &[&str]| read("submissions.list", about);
    let both = || work(&["pupil-1", "pupil-2"]);
    for (name, now, verdict) in [
        ("another question", vec![with(both(), "assignment=5")], Same),
        ("twice", vec![both(), both()], Same),
        (
            "pupil by pupil",
            vec![work(&["pupil-2"]), work(&["pupil-1"])],
            Same,
        ),
        ("no longer", vec![], READS),
        ("one pupil less", vec![work(&["pupil-1"])], READS),
        ("one pupil more", vec![both(), work(&["pupil-3"])], READS),
        (
            "also messages",
            vec![both(), read("messages.list", &["pupil-1"])],
            READS,
        ),
        (
            "messages of nobody",
            vec![both(), read("messages.list", &[])],
            READS,
        ),
        (
            "of one class too",
            vec![both(), in_class(both(), "class-7b")],
            Same,
        ),
        ("one that is refused", vec![both(), refused(both())], READS),
    ] {
        let found = said(&operations([vec![], vec![both()], vec![], now]));
        assert_eq!(found, verdict, "{name}");
    }
    // The whole list names neither a person nor a class, and can have more in it than the one of a class.
    let all = || read("assignments.list", &[]);
    let of_class = || in_class(all(), "class-7b");
    for (now, verdict) in [
        (vec![of_class()], Same),
        (vec![all()], READS),
        (vec![of_class(), all()], READS),
    ] {
        let found = said(&operations([vec![], vec![of_class()], vec![], now]));
        assert_eq!(found, verdict);
    }
}

/// The same step, opened by a teacher.
fn by_teacher(of: [Operations; 4]) -> CompareInput {
    journey(vec![("teacher-1", operations(of))])
}

/// Each word is a read. `all` names nobody and no class, as the list of all tasks does. `7a` names a class, `Ana` a pupil,
/// and `Ana+7a` both. `messages:` is another kind of data, and `!` was refused.
fn reads(words: &str) -> Operations {
    words.split_whitespace().map(one_read).collect()
}

fn one_read(word: &str) -> DataOperation {
    let allowed = word.trim_end_matches('!');
    let (name, whose) = allowed.split_once(':').unwrap_or(("work", allowed));
    let (mut about, mut class, mut filters) = (vec![], None, vec![]);
    for part in whose.split('+') {
        match part {
            "all" => {}
            "Ana" | "Ben" => {
                let pupil = if part == "Ana" { "pupil-1" } else { "pupil-2" };
                about.push(pupil);
                filters.push(format!(r#"pupil="{pupil}""#));
            }
            "7a" | "7b" => {
                filters.push(format!(r#"class="class-{part}""#));
                class = Some(format!("class-{part}"));
            }
            _ => panic!("nobody knows what {part} is"),
        }
    }
    let mut found = with(read(&format!("{name}.list"), &about), &filters.join(" "));
    if let Some(class) = class {
        found = in_class(found, &class);
    }
    if word == allowed {
        found
    } else {
        refused(found)
    }
}

fn verdict_of(word: &str) -> Said {
    match word {
        "same" => Same,
        "asked" => ASKED,
        "wrong" => READS,
        _ => panic!("{word} is no verdict"),
    }
}

/// What a page reads with the wish, and what it reads in the version. The right read is still there, so only the second one
/// counts.
const ONE_MORE: &str = "
same  | all        | all 7a       | one class of all
same  | all        | all Ana      | one person of all
same  | all        | all Ana+7a   | one person in one class
same  | Ana        | Ana Ana+7a   | of the same person, only one class
same  | 7a         | 7a Ana+7a    | of the same class, only one person
wrong | 7a         | 7a all       | all of them
wrong | Ana        | Ana all      | all of them, and not only Ana's
wrong | Ana+7a     | Ana+7a Ana   | in every class
wrong | Ana+7a     | Ana+7a 7a    | everybody in this class
wrong | 7a         | 7a 7b        | another class
wrong | Ana        | Ana Ben      | another person
wrong | Ana        | Ana Ben+7a   | another person, in one class
wrong | 7a         | 7a Ana+7b    | one person, but in another class
wrong | Ana        | Ana 7a       | a class is no part of a person
wrong | 7a         | 7a Ana       | a person is no part of a class
wrong | all        | all messages:7a | another kind of data
wrong | all        | all 7a!      | a part that was refused
wrong | all!       | all! 7a      | nobody may read a part of what was refused
wrong | all!       | all! 7a!     | refused too, but it wasn't asked for before
wrong | all        | all 7a messages:Ana | a part doesn't hide what is new
";

/// A narrower read isn't other data (H11). A wider one still is, and so is all that no right read has in it.
#[test]
fn a_part_of_a_right_read_is_no_other_data() {
    for [verdict, old, now, name] in rows(ONE_MORE) {
        let found = said(&by_teacher([vec![], reads(old), vec![], reads(now)]));
        assert_eq!(found, verdict_of(verdict), "{name}: {old}, now {now}");
    }
}

/// Now the right read is gone. Something can be in its place.
const IN_ITS_PLACE: &str = "
asked | all        | 7a 7b        | class by class, as in H11
asked | all        | 7a           | nobody knows if there are more classes
asked | all        | Ana Ben      | person by person
asked | Ana        | Ana+7a       | the person has more classes, or not
asked | 7a         | Ana+7a Ben+7a | the class has more people, or not
asked | all 7b     | 7a 7b        | one of the two was read anyway
asked | Ana 7a     | Ana+7a       | it is a part of both
wrong | all        |              | nothing, as in F04
wrong | all 7a     | 7a           | only what was read anyway
wrong | all Ana    | Ana          | the same for a person
wrong | all messages:all | messages:all messages:7a | only a part of something else
wrong | all messages:all | 7a 7b   | the other one has nothing in its place
wrong | all        | 7a 7b!       | one part was refused
wrong | all        | 7a messages:7a | and something new
wrong | 7a         | all          | more than before is not in its place
";

/// Nobody knows if the pieces are all of it, so a person decides. If nothing is in its place, the wish may work only for
/// some people (F04), and that has failed.
#[test]
fn a_list_that_is_read_in_pieces_is_for_a_person() {
    for [verdict, old, now, name] in rows(IN_ITS_PLACE) {
        let found = said(&by_teacher([vec![], reads(old), vec![], reads(now)]));
        assert_eq!(found, verdict_of(verdict), "{name}: {old}, now {now}");
    }
    // What another step reads is not in its place.
    let step = |now| {
        let of = [vec![], reads("all"), vec![], reads(now)];
        ("teacher-1", operations(of))
    };
    let found = compare(&journey(vec![step("7a 7b"), step(""), step("all")]));
    let steps: Vec<_> = found.steps.values().map(Said::from).collect();
    assert_eq!(steps, [ASKED, READS, Same]);
}

/// The owner sees the two pages anyway. That a list is read in pieces they can only hear, so nothing on a page hides it.
#[test]
fn a_page_that_looks_different_too_does_not_hide_that_a_list_is_read_in_pieces() {
    let mut noise = untouched();
    shown(first(&mut noise.a2)).body = page("<h1>Something else</h1>").into();
    for (input, look) in [
        (looks_different(), Look::LooksDifferent),
        (noise, Look::Noise),
    ] {
        assert_eq!(said(&input), Person(look));
        let of = [vec![], reads("all"), vec![], reads("7a 7b")];
        let input = set(input, of, |step, reads| step.operations = reads);
        assert_eq!(said(&input), ASKED, "{look:?}");
    }
}

/// The old app, with the wish, the new app, and the version. What is right comes from the first three, as for all reads.
const OF_THE_APP: &str = "
asked | all  | all | all | 7a 7b  | the list of the app itself, in pieces
same  | all  | all | all | all 7a | and one part more
same  | all  | all | 7a  | 7a     | the release reads less now
wrong | all  | all | 7a  | all    | the version still reads all of it
wrong | all  | all |     | 7a     | the release doesn't read it any more
wrong |      | all | 7a  | 7a     | only what the new app reads anyway
asked |      | all | 7a  | 7a 7b  | and one more
same  |      | all | 7a  | all 7a | both of them
";

#[test]
fn a_part_belongs_to_what_is_right_in_the_new_app() {
    for [verdict, a, a_plus, b, b_plus, name] in rows(OF_THE_APP) {
        let found = said(&by_teacher([a, a_plus, b, b_plus].map(reads)));
        assert_eq!(found, verdict_of(verdict), "{name}");
    }
}

/// The version reads through the new contract. There the list can have another name.
#[test]
fn a_part_is_known_by_its_new_name() {
    let line = || rename(Read, (1, "work.list"), (2, "hand_ins.list"));
    for (name, list, verdict) in [
        ("work.list", vec![], ASKED),
        ("hand_ins.list", vec![line()], ASKED),
        ("hand_ins.list", vec![], READS),
    ] {
        let now = reads("7a 7b").into_iter();
        let now = now.map(|one| through(2, name, one)).collect();
        let mut input = by_teacher([vec![], reads("all"), vec![], now]);
        input.renames = list;
        assert_eq!(said(&input), verdict, "{name}");
    }
}

/// If a list could be of one pupil and the request names none, our data service writes down who asks. For a teacher, Ana's
/// work is a part of that list. For Ben it is somebody else's, and a page that Ben opens and that asks for it is just what
/// this comparison is there for. Nobody knows here whether the one who asks is a teacher, so both have failed. **For the
/// teacher that is a false alarm, and we know it** (H10).
#[test]
fn the_work_of_somebody_else_is_no_part_of_the_askers_own_list() {
    for person in ["teacher-1", "pupil-2"] {
        let own = || read("work.list", &[person]);
        for (name, now) in [
            ("beside it", vec![own(), one_read("Ana")]),
            ("in its place", reads("Ana")),
            ("in one class", reads("Ana+7a")),
        ] {
            let step = operations([vec![], vec![own()], vec![], now]);
            let found = said(&journey(vec![(person, step)]));
            assert_eq!(found, READS, "{name}, {person}");
        }
    }
}

#[test]
fn reads_of_the_app_are_no_fault_of_the_wish() {
    let (tasks, marks) = (
        || read("assignments.list", &["pupil-1"]),
        || read("marks.list", &["pupil-1"]),
    );
    for (name, a_plus, b, b_plus, verdict) in [
        (
            "the release reads more",
            vec![],
            vec![marks()],
            vec![marks()],
            Same,
        ),
        (
            "only the version does",
            vec![],
            vec![],
            vec![marks()],
            READS,
        ),
        (
            "both do",
            vec![tasks()],
            vec![marks()],
            vec![tasks(), marks()],
            Same,
        ),
        (
            "now the app reads it too",
            vec![tasks()],
            vec![tasks()],
            vec![tasks()],
            Same,
        ),
        (
            "the release's is gone",
            vec![tasks()],
            vec![marks()],
            vec![tasks()],
            READS,
        ),
    ] {
        let found = said(&operations([vec![], a_plus, b, b_plus]));
        assert_eq!(found, verdict, "{name}");
    }
    // The wish needs less than the app.
    for (b, b_plus, verdict) in [
        (vec![tasks()], vec![], Same),
        (vec![tasks(), marks()], vec![marks()], Same),
        (vec![tasks(), marks()], vec![], READS),
    ] {
        let found = said(&operations([vec![tasks()], vec![], b, b_plus]));
        assert_eq!(found, verdict);
    }
}

/// The wish saves a tick. What does the version save, when `extras.put` is called `records.put` in release 2?
#[test]
fn a_reviewed_rename_changes_the_name_and_nothing_else() {
    let put = || rename(Write, (1, "extras.put"), (2, "records.put"));
    let new_name = |number, operation| through(number, "records.put", operation);
    let (tick, renamed) = (|| tick("1"), || new_name(2, tick("1")));
    for (name, list, saved, now, verdict) in [
        ("on the list", vec![put()], tick(), renamed(), Same),
        ("not on the list", vec![], tick(), renamed(), SAVES),
        (
            "other content",
            vec![put()],
            tick(),
            new_name(2, crate::support::tick("2")),
            SAVES,
        ),
        (
            "another person",
            vec![put()],
            tick(),
            for_another(renamed()),
            SAVES,
        ),
        (
            "another contract",
            vec![put()],
            tick(),
            new_name(3, tick()),
            SAVES,
        ),
        (
            "the list is for reads",
            vec![rename(Read, (1, "extras.put"), (2, "records.put"))],
            tick(),
            renamed(),
            SAVES,
        ),
        // Release 1 had another operation with this name.
        (
            "an old one with the new name",
            vec![put()],
            new_name(1, tick()),
            renamed(),
            SAVES,
        ),
        // And release 2 a new one with the old name.
        (
            "a new one with the old name",
            vec![put()],
            tick(),
            through(2, "extras.put", tick()),
            SAVES,
        ),
        // A name that stays needs no line in the list.
        (
            "the same name",
            vec![],
            tick(),
            through(2, "extras.put", tick()),
            Same,
        ),
    ] {
        let mut input = operations([vec![], vec![saved], vec![], vec![now]]);
        input.renames = list;
        assert_eq!(said(&input), verdict, "{name}");
    }
}

/// Release 2 has new names for a save of the app, for a save of the wish and for a read.
#[test]
fn a_rename_is_for_reads_too_and_for_the_app() {
    let put = || rename(Write, (1, "extras.put"), (2, "records.put"));
    let list = || rename(Read, (1, "submissions.list"), (2, "work.list"));
    let work = || read("submissions.list", &["pupil-1"]);
    let new_tick = |step| through(2, "records.put", tick(step));
    for (renames, verdict) in [
        (vec![put(), list()], Same),
        (vec![put()], READS),
        (vec![list()], SAVES),
    ] {
        let mut input = operations([
            vec![tick("1")],
            vec![tick("1"), tick("2"), work()],
            vec![new_tick("1")],
            vec![
                new_tick("1"),
                new_tick("2"),
                through(2, "work.list", work()),
            ],
        ]);
        input.renames = renames;
        assert_eq!(said(&input), verdict);
    }
}

/// What the wish saved through contract 1, the fields in the line of the operation, and what the version saves
/// through contract 2.
const FIELDS: &str = r#"
same     | title=Map due=24   | title>name            | {"urgent":false} | name=Map due=24 urgent=false
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=Map due=24 urgent=true
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=Map due=24
wrong    | title=Map due=24   | title>name            | {"urgent":false} | title=Map due=24 urgent=false
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=Plant due=24 urgent=false
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=24 due=Map urgent=false
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=Map urgent=false
wrong    | title=Map due=24   | title>name            | {"urgent":false} | name=Map due=24 urgent=false color=1
wrong    | title=Map due=24   | title>name            | {}               | name=Map due=24 urgent=false
wrong    | title=Map due=24   |                       | {"urgent":false} | name=Map due=24 urgent=false
same     | title=Map          |                       | {"level":"high"} | title=Map level="high"
wrong    | title=Map          |                       | {"level":"high"} | title=Map level=null
same     | title=Map          |                       | {"level":null}   | title=Map level=null
same     | title=Map          |                       | {"level":null}   | title=Map
wrong    | title=Map          |                       | {"level":null}   | title=Map level=1
same     | title=Map text=Dig | title>text text>title | {}               | text=Map title=Dig
wrong    | title=Map text=Dig | title>text text>title | {}               | title=Map text=Dig
bad list | title=Map text=Dig | title>text            | {}               | text=Map
bad list | title=Map text=Dig | title>text            | {}               | text=Dig
bad list | title=Map          |                       | {"title":1}      | title=Map
bad list | title=Map          |                       | {"title":1}      | title=1
"#;

/// The operation itself may keep its name. A new field that isn't sent counts as `null`: the list doesn't say
/// what the new app does without it. If two fields get one name, one of them would hide the other.
#[test]
fn a_reviewed_rename_can_name_fields() {
    let task = |fields| with(operation(Write, "assignments.create", &[]), fields);
    for to in ["assignments.create", "homework.create"] {
        let line = || rename(Write, (1, "assignments.create"), (2, to));
        for [verdict, old, renamed, new, now] in rows(FIELDS) {
            let (verdict, through_v1) = match verdict {
                "same" => (Same, Same),
                "wrong" => (SAVES, Same),
                _ => (Unsure(Gap::BadRenames), Unsure(Gap::BadRenames)),
            };
            for (now, verdict) in [
                (through(2, to, task(now)), verdict),
                // The new app still takes the old request.
                (task(old), through_v1),
            ] {
                let mut input = operations([vec![], vec![task(old)], vec![], vec![now]]);
                input.renames = vec![with_fields(line(), renamed, new)];
                assert_eq!(said(&input), verdict, "{to}: {old}, {renamed}, {new}");
            }
        }
    }
}

/// In the new app every task is urgent. That is a change of the release like any other, so the version needs it
/// too. If the wish changes the same save, it needs both changes, each in its own field.
#[test]
fn a_save_that_the_release_changes_too_is_compared_by_field() {
    let new = |fields| through(2, "assignments.create", with(task("Map"), fields));
    let urgent = || new("class=7a name=Map urgent=true");
    let as_before = || new("class=7a name=Map urgent=false");
    let of_7b = |task| in_class(task, "class-7b");
    let ticked = |task| vec![task, tick("1")];
    for (name, a_plus, b_plus, verdict) in [
        ("untouched", vec![task("Map")], vec![urgent()], Same),
        ("not urgent", vec![task("Map")], vec![as_before()], SAVES),
        ("a tick too", ticked(task("Map")), ticked(urgent()), Same),
        (
            "a tick, and not urgent",
            ticked(task("Map")),
            ticked(as_before()),
            SAVES,
        ),
        (
            "another title",
            vec![task("Plan")],
            vec![new("class=7a name=Plan urgent=true")],
            Same,
        ),
        (
            "another title, and not urgent",
            vec![task("Plan")],
            vec![new("class=7a name=Plan urgent=false")],
            SAVES,
        ),
        (
            "without the other title",
            vec![task("Plan")],
            vec![urgent()],
            SAVES,
        ),
        (
            "for another class",
            vec![of_7b(with(task("Map"), "class=7b title=Map"))],
            vec![of_7b(new("class=7b name=Map urgent=true"))],
            Same,
        ),
    ] {
        // Also if the step does it twice.
        for times in [1, 2] {
            let of = [
                vec![task("Map")],
                a_plus.clone(),
                vec![urgent()],
                b_plus.clone(),
            ];
            let mut input = operations(of.map(|saves| repeat_n(saves, times).flatten().collect()));
            let line = rename(Write, (1, "assignments.create"), (2, "assignments.create"));
            input.renames = vec![with_fields(line, "title>name", r#"{"urgent":false}"#)];
            assert_eq!(said(&input), verdict, "{name}");
        }
    }
}

/// Such a list could make two different operations equal, so nothing is compared with it.
#[test]
fn a_list_that_gives_one_name_two_meanings_is_not_used() {
    let of = |from, to| rename(Write, from, to);
    let (put, delete) = ((1, "extras.put"), (1, "extras.delete"));
    let (records, notes) = ((2, "records.put"), (2, "notes.put"));
    for (name, list) in [
        ("two new names for one", [of(put, records), of(put, notes)]),
        (
            "one new name for two",
            [of(put, records), of(delete, records)],
        ),
        ("a chain", [of(put, records), of(records, (3, "notes.put"))]),
        ("a circle", [of(put, records), of(records, put)]),
        ("inside one contract", [of(put, delete), of(records, notes)]),
    ] {
        let mut input = untouched();
        input.renames = list.into();
        assert_eq!(said(&input), Unsure(Gap::BadRenames), "{name}");
    }
    for (renamed, new) in [
        ("title>name text>name", "{}"),
        ("title>name", r#"{"name":1}"#),
    ] {
        let mut input = untouched();
        input.renames = vec![with_fields(of(put, records), renamed, new)];
        assert_eq!(said(&input), Unsure(Gap::BadRenames), "{renamed}, {new}");
    }
}
