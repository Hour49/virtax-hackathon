//! Saves and reads, as our own data service recorded them.

use crate::support::Said::{Failed, Same, Unsure};
use crate::support::*;
use yours_core::formats::release::{ContractName, OperationName, Rename};
use yours_core::ids::PersonId;
use yours_core::time::TextTime;

const SAVES: Said = Failed(Fault::Saves);
const READS: Said = Failed(Fault::Reads);

type Operations = Vec<RecordedOperation>;

/// A task that the app itself saves.
fn task(title: &str) -> RecordedOperation {
    with(
        operation(Write, "assignments.create", &["teacher-1"]),
        title,
    )
}

fn read(name: &str, about: &[&str]) -> RecordedOperation {
    operation(Read, name, about)
}

/// The wish saves two ticks, in this order. What does the version save?
#[test]
fn saves_are_the_same_or_wrong() {
    let ticks = || vec![tick("1"), tick("2")];
    let other_person = with(operation(Write, "extras.put", &["pupil-2"]), "2");
    let other_name = with(operation(Write, "extras.delete", &["pupil-1"]), "2");
    for (name, now, verdict) in [
        ("the same", ticks(), Same),
        ("none", vec![], SAVES),
        ("one less", vec![tick("1")], SAVES),
        ("one twice", vec![tick("1"), tick("2"), tick("2")], SAVES),
        ("one more", vec![tick("1"), tick("2"), task("A")], SAVES),
        ("another order", vec![tick("2"), tick("1")], SAVES),
        ("another content", vec![tick("1"), tick("3")], SAVES),
        ("for another person", vec![tick("1"), other_person], SAVES),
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
        (
            "another question",
            vec![with(both(), "of this month")],
            Same,
        ),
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

fn rename(kind: OperationKind, from: (u8, &str), to: (u8, &str)) -> Rename {
    let contract = |number: u8| ContractName::new(format!("class-app-v{number}")).unwrap();
    Rename {
        from_contract: contract(from.0),
        to_contract: contract(to.0),
        from: OperationName::new(from.1).unwrap(),
        to: OperationName::new(to.1).unwrap(),
        kind,
        reviewed_by: PersonId::new("owner-1").unwrap(),
        reviewed_at: TextTime::try_from("2026-12-23T12:00:00Z".to_owned()).unwrap(),
    }
}

/// The wish saves a tick. What does the version save, when `extras.put` is called `records.put` in release 2?
#[test]
fn a_reviewed_rename_changes_the_name_and_nothing_else() {
    let put = || rename(Write, (1, "extras.put"), (2, "records.put"));
    let (tick, renamed) = (|| tick("1"), || in_v2(tick("1"), "records.put"));
    let other_person = in_v2(
        with(operation(Write, "extras.put", &["pupil-2"]), "1"),
        "records.put",
    );
    let mut in_v3 = renamed();
    in_v3.data.contract = ContractName::new("class-app-v3").unwrap();
    for (name, list, saved, now, verdict) in [
        ("on the list", vec![put()], tick(), renamed(), Same),
        ("not on the list", vec![], tick(), renamed(), SAVES),
        (
            "other content",
            vec![put()],
            tick(),
            with(renamed(), "2"),
            SAVES,
        ),
        ("another person", vec![put()], tick(), other_person, SAVES),
        ("another contract", vec![put()], tick(), in_v3, SAVES),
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
            in_v1(renamed()),
            renamed(),
            SAVES,
        ),
        // And release 2 a new one with the old name.
        (
            "a new one with the old name",
            vec![put()],
            tick(),
            in_v2(tick(), "extras.put"),
            SAVES,
        ),
        // A name that stays needs no line in the list.
        (
            "the same name",
            vec![],
            tick(),
            in_v2(tick(), "extras.put"),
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
    let new_tick = |step| in_v2(tick(step), "records.put");
    for (renames, verdict) in [
        (vec![put(), list()], Same),
        (vec![put()], READS),
        (vec![list()], SAVES),
    ] {
        let mut input = operations([
            vec![tick("1")],
            vec![tick("1"), tick("2"), work()],
            vec![new_tick("1")],
            vec![new_tick("1"), new_tick("2"), in_v2(work(), "work.list")],
        ]);
        input.renames = renames;
        assert_eq!(said(&input), verdict);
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
}
