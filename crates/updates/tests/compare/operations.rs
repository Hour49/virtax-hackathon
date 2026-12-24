//! Saves and reads, as our own data service recorded them.

use crate::support::Said::{Failed, Same, Unsure};
use crate::support::*;
use std::iter::repeat_n;

const SAVES: Said = Failed(Fault::Saves);
const READS: Said = Failed(Fault::Reads);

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
            "another class",
            vec![both(), in_class(both(), "class-7b")],
            READS,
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
