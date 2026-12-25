//! Saves and reads: what the README leaves open, lists of names that can't be used, and silent steps.

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;

const SAVES: Said = Failed(Fault::Saves);
const READS: Said = Failed(Fault::Reads);
const SILENT: Said = Unsure(Gap::SilentVersion);

fn read(name: &str, about: &[&str]) -> DataOperation {
    operation(Read, name, about)
}

/// A read of all that a pupil has, and one of all that is in a class, show more than one of a pupil in a class. That one is
/// a part of both, so if it is in their place, a person decides.
#[test]
fn a_person_in_a_class_is_less_than_the_person_and_the_class() {
    let of = |about: &[&str]| read("submissions.list", about);
    let narrow = || vec![in_class(of(&["pupil-1"]), "class-7a")];
    let wide = || vec![of(&["pupil-1"]), in_class(of(&[]), "class-7a")];
    for (old, now, verdict) in [
        (narrow(), narrow(), Same),
        (narrow(), wide(), READS),
        (wide(), narrow(), Person(Look::LooksDifferent)),
    ] {
        assert_eq!(said(&operations([vec![], old, vec![], now])), verdict);
    }
}

/// One request can ask for several people, or for several classes. It is right only if it is right for each of them.
#[test]
fn a_read_of_several_is_right_only_if_each_of_them_is() {
    let of = |pupil| read("submissions.list", &[pupil]);
    let class = |class| in_class(read("submissions.list", &[]), class);
    for [one, other] in [
        [of("pupil-1"), of("pupil-2")],
        [class("class-7a"), class("class-7b")],
    ] {
        let mut both = one.clone();
        both.about.extend(other.about.clone());
        both.classes.extend(other.classes.clone());
        for (old, verdict) in [(vec![one.clone(), other], Same), (vec![one], READS)] {
            let found = said(&operations([vec![], old, vec![], vec![both.clone()]]));
            assert_eq!(found, verdict, "{both:?}");
        }
    }
}

/// One list is read in pieces, and another one is gone. That has failed, whichever of the two is looked at first.
#[test]
fn of_several_missing_reads_the_worst_one_counts() {
    let all = |name| read(name, &[]);
    for [in_pieces, gone] in [["a.list", "b.list"], ["b.list", "a.list"]] {
        let old = vec![all(in_pieces), all(gone)];
        let now = vec![in_class(all(in_pieces), "class-7a")];
        let found = said(&operations([vec![], old, vec![], now]));
        assert_eq!(found, READS, "{gone} is gone");
    }
}

/// The README leaves these open: both answers would pass its tests. We take the one that is never a wrong "same".
#[test]
fn what_the_wish_takes_away_and_the_new_app_still_does_is_wrong() {
    let tasks = || vec![read("assignments.list", &["pupil-1"])];
    assert_eq!(
        said(&operations([tasks(), vec![], tasks(), tasks()])),
        READS
    );
    let (old, new) = (|| vec![task("Map")], || vec![task("Plan")]);
    for now in [vec![], new()] {
        assert_eq!(said(&operations([old(), vec![], new(), now])), SAVES);
    }
    // And if the new app doesn't do it any more either, nothing is left for the wish.
    assert_eq!(said(&operations([old(), vec![], vec![], vec![]])), SAVES);
}

/// The wish sends a message, and now the new app sends the same one. The version would send it twice, wherever that
/// is in the step. It is the same if one of them only changes another save into it.
#[test]
fn a_save_that_the_new_app_does_by_itself_now_is_not_done_twice() {
    let message = || operation(Write, "messages.create", &["pupil-1"]);
    let of = |titles: &[&str]| -> Vec<_> {
        let save = |title: &&str| {
            if *title == "message" {
                message()
            } else {
                task(title)
            }
        };
        titles.iter().map(save).collect()
    };
    for (old, wish, release, now) in [
        (
            &[][..],
            &["message"][..],
            &["log", "message"][..],
            &["log", "message", "message"][..],
        ),
        (
            &[],
            &["message"],
            &["log", "message"],
            &["message", "log", "message"],
        ),
        (&[], &["message"], &["log", "message"], &["log", "message"]),
        (
            &["A"],
            &["A", "message"],
            &["message", "A"],
            &["message", "A", "message"],
        ),
        (
            &["A"],
            &["A", "message"],
            &["message", "A"],
            &["message", "A"],
        ),
        (&["A"], &["A", "B"], &["B"], &["B", "B"]),
        (&["A"], &["B"], &["A", "B"], &["B", "B"]),
        (&["A", "C"], &["B", "C"], &["A", "B"], &["B", "B"]),
    ] {
        let found = said(&operations([of(old), of(wish), of(release), of(now)]));
        assert_eq!(found, SAVES, "{now:?}");
    }
}

/// Of two equal saves, the wish drops one and the release the other one. Both still do it once, and so would never
/// the version.
#[test]
fn a_save_that_both_still_do_is_not_lost() {
    let of = |titles: &[&str]| titles.iter().map(|title| task(title)).collect::<Vec<_>>();
    for (old, wish, release, now) in [
        (
            &["A", "B", "A"][..],
            &["B", "A"][..],
            &["A", "B"][..],
            &["B"][..],
        ),
        (&["A", "A"], &["B", "A", "B"], &["A"], &["B", "B"]),
    ] {
        let found = said(&operations([of(old), of(wish), of(release), of(now)]));
        assert_eq!(found, SAVES, "{now:?}");
    }
}

/// The wish makes one of two reminders urgent. The release sends a language with each one, and in one case it also sends
/// them in another order. Then the place of a save doesn't say which one it was.
#[test]
fn a_change_in_another_save_is_never_the_same() {
    type Save = fn(&str) -> DataOperation;
    // What says whose it is: the person, the class or a field.
    let ways: [(&str, Save); 3] = [
        ("person", |whose| {
            operation(Write, "reminders.create", &[whose])
        }),
        ("class", |whose| {
            in_class(operation(Write, "reminders.create", &[]), whose)
        }),
        ("field", |_| operation(Write, "reminders.create", &[])),
    ];
    let (one, other, new) = ("pupil-1", "pupil-2", " lang=1");
    for ((name, way), (order, urgent, verdict)) in ways.iter().flat_map(|way| {
        [
            ([one, other], one, Same),
            ([one, other], other, SAVES),
            ([other, one], other, SAVES),
            // It is right, but nobody knows which of the two has moved. A person can't see saves, so it has failed.
            ([other, one], one, SAVES),
        ]
        .map(|case| (way, case))
    }) {
        let of = |whose: [&str; 2], urgent: &str, more: &str| -> Vec<_> {
            let remind = |whose: &str| {
                let title = if *name == "field" { whose } else { "Map" };
                let fields = format!("title={title} urgent={}{more}", whose == urgent);
                with(way(whose), &fields)
            };
            whose.map(remind).into()
        };
        let old = [one, other];
        let four = [
            of(old, "", ""),
            of(old, one, ""),
            of(order, "", new),
            of(order, urgent, new),
        ];
        assert_eq!(
            said(&operations(four)),
            verdict,
            "{name}, {order:?}: {urgent}"
        );
    }
}

/// The release moves every day by one, so the first message now has the day of the second one. The wish makes the message
/// about Poem urgent, and the version the one about Map.
#[test]
fn a_changed_save_does_not_take_over_the_wish_of_another_one() {
    let save = |fields: &str| with(operation(Write, "messages.create", &["pupil-1"]), fields);
    let old = |poem: &str| {
        vec![
            save("title=Map day=5 week=1 urgent=no"),
            save(&format!("title=Poem day=6 week=2 urgent={poem}")),
        ]
    };
    let new = |map: &str| {
        vec![
            save(&format!("title=Map day=6 week=2 urgent={map}")),
            save("title=Poem day=7 week=3 urgent=no"),
        ]
    };
    let four = [old("no"), old("yes"), new("no"), new("yes")];
    assert_eq!(said(&operations(four)), SAVES);
}

/// The release sends a language with each message, and says "yes" once where all said "no". That value hasn't come from
/// another message, so it is still clear which one is which.
#[test]
fn a_value_that_only_one_save_has_lost_is_no_question() {
    let of = |fields: [&str; 3]| -> Vec<_> {
        let save = |fields| with(operation(Write, "messages.create", &["pupil-1"]), fields);
        fields.map(save).into()
    };
    let four = [
        of([
            "title=Map day=5 urgent=no",
            "title=Poem day=6 urgent=no",
            "title=Trip day=7 urgent=no",
        ]),
        of([
            "title=Map day=5 urgent=no color=1",
            "title=Poem day=6 urgent=no",
            "title=Trip day=7 urgent=no",
        ]),
        of([
            "title=Map day=5 urgent=yes lang=1",
            "title=Poem day=6 urgent=no lang=1",
            "title=Trip day=7 urgent=no lang=1",
        ]),
        of([
            "title=Map day=5 urgent=yes color=1 lang=1",
            "title=Poem day=6 urgent=no lang=1",
            "title=Trip day=7 urgent=no lang=1",
        ]),
    ];
    assert_eq!(said(&operations(four)), Same);
}

/// The wish saves the same in another way, and the release has a new field in the old one. Nobody knows what is right.
#[test]
fn a_save_that_is_another_operation_now_is_not_lost() {
    let of = |name: &str, fields| vec![with(operation(Write, name, &["pupil-1"]), fields)];
    let (old, new) = ("title=Map", "title=Map urgent=true");
    let (a, a_plus, b) = (
        of("tasks.create", old),
        of("tasks.plan", old),
        of("tasks.create", new),
    );
    for b_plus in [b.clone(), a_plus.clone(), of("tasks.plan", new)] {
        let four = [a.clone(), a_plus.clone(), b.clone(), b_plus];
        assert_eq!(said(&operations(four)), SAVES);
    }
}

/// One side saves something more after a task, and on the other side that task is gone or comes later. Nobody knows then if
/// the new save belonged to it, as a message about this task. If the task only changes, that is no question.
#[test]
fn a_save_does_not_stay_without_the_one_beside_it() {
    let of = |titles: &str| titles.split_whitespace().map(task).collect::<Vec<_>>();
    for (old, wish, release, now, verdict) in [
        ("A B", "A new B", "B", "new B", SAVES),
        ("A B", "A new B", "B A", "new B A", SAVES),
        ("A B", "A new B", "B A", "B A new", SAVES),
        ("A B", "A B new", "B A", "B A new", SAVES),
        // The wish holds the task back, and the release writes down each one.
        ("A B", "B", "A log B", "log B", SAVES),
        ("A", "A new", "C", "C new", Same),
    ] {
        let found = said(&operations([old, wish, release, now].map(of)));
        assert_eq!(found, verdict, "{old}, {wish}, {release}, {now}");
    }
}

/// The wish gives the task another title, and the release makes it urgent. Everything else has to stay.
#[test]
fn a_save_that_both_change_is_right_in_every_field() {
    let of = |fields| with(operation(Write, "tasks.create", &["pupil-1"]), fields);
    let both = || of("title=Plan urgent=true");
    for (name, now, verdict) in [
        ("both", both(), Same),
        ("for another person", for_another(both()), SAVES),
        ("in a class", in_class(both(), "class-7a"), SAVES),
        ("refused", refused(both()), SAVES),
        (
            "one more field",
            of("title=Plan urgent=true color=1"),
            SAVES,
        ),
        (
            "another operation",
            through(1, "tasks.change", both()),
            SAVES,
        ),
    ] {
        let four = [
            of("title=Map urgent=false"),
            of("title=Plan urgent=false"),
            of("title=Map urgent=true"),
            now,
        ];
        assert_eq!(
            said(&operations(four.map(|save| vec![save]))),
            verdict,
            "{name}"
        );
    }
}

/// Two lists that can't be right, and a step that shows that a third one gives two fields one name. The step before
/// it was compared with the same list, so it doesn't count either. A fault that doesn't depend on the list still does.
#[test]
fn a_bad_list_is_not_used_for_any_step() {
    let put = || rename(Write, (1, "extras.put"), (2, "records.put"));
    let clash = || with_fields(put(), "key>family", "{}");
    let two_contracts = vec![
        put(),
        rename(Write, (1, "extras.delete"), (3, "records.delete")),
    ];
    let inside_the_new_one = vec![put(), rename(Write, (2, "notes.put"), (2, "notes.set"))];
    let both_fields = || vec![tick("1")];
    let later = operations([vec![], both_fields(), vec![], both_fields()]);
    for list in [two_contracts, inside_the_new_one, vec![clash()]] {
        let mut input = journey(vec![("pupil-1", untouched()), ("pupil-1", later.clone())]);
        input.renames = list;
        let result = compare(&input);
        for verdict in result.steps.values().chain([&result.overall]) {
            let Verdict::Unsure(why) = verdict else {
                panic!("{verdict:?}")
            };
            assert_eq!((why.kind, &why.step), (Gap::BadRenames, &None));
        }
        shown(first(&mut input.b_plus)).status = 500;
        assert_eq!(said(&input), Failed(Fault::Status));
    }
}

/// Two old contracts may lead into the new one.
#[test]
fn a_list_can_have_names_of_two_old_contracts() {
    let mut input = operations([
        vec![],
        vec![tick("1"), through(2, "extras.set", tick("2"))],
        vec![],
        ["1", "2"]
            .map(|step| through(3, &format!("records.put{step}"), tick(step)))
            .into(),
    ]);
    input.renames = vec![
        rename(Write, (1, "extras.put"), (3, "records.put1")),
        rename(Write, (2, "extras.set"), (3, "records.put2")),
    ];
    assert_eq!(said(&input), Same);
    input.renames.pop();
    assert_eq!(said(&input), SAVES);
}

/// What is there has to be able to be right in one way. If it can't, the version is at fault although it was silent.
#[test]
fn the_first_saves_of_a_silent_step_can_be_right_in_several_ways() {
    let tasks = |titles: &[&str]| titles.iter().map(|title| task(title)).collect::<Vec<_>>();
    let ticks = || vec![tick("1"), tick("2")];
    // Of two equal saves one is gone, and the new app saves something between them.
    let equal = [tasks(&["A", "A"]), tasks(&["A"]), tasks(&["A", "B", "A"])];
    // Both save something new at one place.
    let new = [vec![], ticks(), tasks(&["B"])];
    // Both change the one title that there is.
    let one = [tasks(&["A"]), tasks(&["B"]), tasks(&["C"])];
    // Both save the same one before it. Nobody knows if it comes once or twice, but it has to come.
    let same = [tasks(&["A"]), tasks(&["B", "A"]), tasks(&["B", "A"])];
    // Both save the same one, and the release another one before it. Until now it came once.
    let more = [vec![], tasks(&["B"]), tasks(&["A", "B"])];
    // The release turns them around, and the wish saves one more at the end. Nobody knows which one it belongs to.
    let sorted = [
        tasks(&["A", "B"]),
        tasks(&["A", "B", "C"]),
        tasks(&["B", "A"]),
    ];
    for ([a, a_plus, b], now, verdict) in [
        (&equal, tasks(&["A", "B"]), SILENT),
        (&equal, tasks(&["B", "A"]), SILENT),
        (&equal, tasks(&["B", "B"]), SAVES),
        (&new, vec![tick("1")], SILENT),
        (&new, tasks(&["B"]), SILENT),
        (&new, vec![tick("2")], SAVES),
        (&one, vec![], SILENT),
        (&one, tasks(&["B"]), SAVES),
        (&same, vec![], SILENT),
        (&same, tasks(&["A"]), SAVES),
        (&more, tasks(&["A", "B"]), SILENT),
        (&more, tasks(&["A", "B", "B"]), SAVES),
        (&sorted, tasks(&["B", "C"]), SILENT),
        (&sorted, tasks(&["C"]), SAVES),
    ] {
        let four = [a.clone(), a_plus.clone(), b.clone(), now.clone()];
        let mut input = operations(four);
        without_page(first(&mut input.b_plus), NoPage::NoAnswer);
        assert_eq!(said(&input), verdict, "{now:?}");
    }
}
