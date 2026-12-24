//! The suite for the limits on lists and senders (spec 02, "Long lists"). It uses the setup of
//! `suite::live`, and runs beside it.
//!
//! The limits stand here as numbers and not as the constants of the core, so that a changed constant fails.

use super::cases;
use super::contracts::moved;
use super::live::Setup;
use crate::build::{Visitor, person, row, school_time, step};
use serde_json::Value;
use std::cell::Cell;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewSubmission, Read};
use yours_core::formats::class_app_v2::{NewAssignment, NewMessage, Write};
use yours_core::ids::ClassId;
use yours_core::ports::live::{DataError, Saved};
use yours_core::text::Text;
use yours_core::time::{TextTime, Time};

/// What the real side tests by itself.
pub const NOT_PROVEN: [&str; 1] =
    ["two saves at the same moment can't both be the last one that is allowed"];

/// Runs every case on the data of release 1. This and the next one can run side by side.
pub async fn run_before_the_change(make: impl AsyncFn() -> Setup) {
    every_case(async || School::new(make().await, false)).await;
}

/// Runs every case on the changed data, with both contracts.
pub async fn run_after_the_change(make: impl AsyncFn() -> Setup) {
    every_case(async || {
        let setup = make().await;
        setup.moves().await;
        School::new(setup, true)
    })
    .await;
}

async fn every_case(make: impl AsyncFn() -> School) {
    cases! { make;
        a_list_has_the_newest_1000_messages
        a_far_deadline_pushes_no_assignment_out
        a_list_of_messages_has_400_kib_of_text
        a_list_of_assignments_has_400_kib_of_text
        a_person_sends_50_messages_in_24_hours
        a_teacher_makes_50_assignments_in_24_hours
        what_was_sent_later_does_not_count
        a_person_sends_72_kib_of_messages_in_24_hours
        a_teacher_makes_72_kib_of_assignments_in_24_hours
        hand_ins_have_no_such_limit_and_are_never_cut
    }
}

const ASSIGNMENTS: Read = Read::Assignments { class: None };
const MESSAGES: Read = Read::Messages { about_pupil: None };
const SUBMISSIONS: Read = Read::Submissions {
    assignment: None,
    pupil: None,
};
const REFUSED: DataError = DataError::Refused(Refusal::AppRule);

/// One character, four bytes in UTF-8.
const WIDE: &str = "\u{1f600}";
/// One byte in UTF-8, six in JSON.
const NARROW: &str = "\u{1}";

fn day(day: u64) -> Time {
    school_time().plus(day * 86_400)
}

struct School {
    setup: Setup,
    /// With the data of release 2. Then the contracts take turns to save, and every list is read in both.
    is_changed: bool,
    saves: Cell<usize>,
}

/// A save under its name, to send it again.
struct Sent {
    number: usize,
    who: &'static str,
    write: Write,
}

impl School {
    fn new(setup: Setup, is_changed: bool) -> Self {
        let saves = Cell::new(0);
        Self {
            setup,
            is_changed,
            saves,
        }
    }

    fn visitor(&self, who: &str, now: Time) -> Visitor {
        let visitor = if self.is_changed {
            moved(who)
        } else {
            Visitor::new(who)
        };
        visitor.at(now)
    }

    fn next(&self, who: &'static str, write: Write) -> Sent {
        let number = self.saves.get();
        self.saves.set(number + 1);
        Sent { number, who, write }
    }

    async fn send(&self, sent: &Sent, now: Time) -> Result<Saved, DataError> {
        let form = format!("form {}", sent.number);
        let from = self.visitor(sent.who, now).sends(&form).arrive();
        let store = &self.setup.store;
        if self.is_changed && sent.number.is_multiple_of(2) {
            store.save_v2(&from, step(1), &sent.write, now).await
        } else {
            let write = sent.write.in_v1();
            store.save(&from, step(1), &write, now).await
        }
    }

    async fn save(&self, who: &'static str, now: Time, write: Write) -> Result<Saved, DataError> {
        self.send(&self.next(who, write), now).await
    }

    /// Saves it, and gives the number of the new row.
    async fn new_row(&self, who: &'static str, now: Time, write: Write) -> u64 {
        match self.save(who, now, write).await {
            Ok(Saved::Now(answer)) => answer["id"].as_u64().unwrap(),
            other => panic!("not saved now: {other:?}"),
        }
    }

    /// The numbers in a list, in its order. Both contracts have to say the same.
    async fn list(&self, who: &str, now: Time, read: &Read) -> Result<Vec<u64>, DataError> {
        let from = self.visitor(who, now).arrive();
        let store = &self.setup.store;
        let shown = store.read(&from, read, now).await.map(|list| ids(&list));
        if self.is_changed {
            let other = store.read_v2(&from, read, now).await;
            assert_eq!(other.map(|list| ids(&list)), shown, "{read:?}");
        }
        shown
    }
}

fn ids(answer: &Value) -> Vec<u64> {
    let items = answer["items"].as_array().unwrap().iter();
    items.map(|item| item["id"].as_u64().unwrap()).collect()
}

fn message(to: &str, about: &str, text: &str) -> Write {
    Write::CreateMessage(NewMessage {
        to: person(to),
        about_pupil: person(about),
        text: Text::new(text).unwrap(),
        teacher_only: false,
    })
}

fn to_the_teacher(about: &str, text: &str) -> Write {
    message("teacher-1", about, text)
}

fn assignment(class: &str, title: &str, instructions: &str, due_at: Time) -> Write {
    Write::ScheduleAssignment(NewAssignment {
        class: ClassId::new(class).unwrap(),
        title: Text::new(title).unwrap(),
        instructions: Text::new(instructions).unwrap(),
        due_at: TextTime(due_at),
    })
}

fn hand_in(assignment: u64, work: &str) -> Write {
    Write::CreateSubmission(NewSubmission {
        assignment: row(assignment),
        work: Text::new(work).unwrap(),
    })
}

/// Chosen by the time that we set and then by number, after the rows that the filter leaves out.
async fn a_list_has_the_newest_1000_messages(school: School) {
    let mut sent = Vec::new();
    let hello = || to_the_teacher("pupil-1", "Hello");
    for number in 0..996 {
        sent.push(school.new_row("pupil-1", day(number / 50), hello()).await);
    }
    let now = day(20);
    let list = async || school.list("teacher-1", now, &MESSAGES).await.unwrap();
    // The teacher has 4 in the seed, and number 5 is the oldest.
    assert_eq!(list().await, [&[5, 1, 2, 3], &sent[..]].concat());
    sent.push(school.new_row("pupil-1", now, hello()).await);
    assert_eq!(list().await, [&[1, 2, 3], &sent[..]].concat());
    // Those of the first day have all the same time.
    for _ in 0..10 {
        sent.push(school.new_row("pupil-1", now, hello()).await);
    }
    assert_eq!(list().await, sent[7..]);

    let about_pupil = Some(person("pupil-5"));
    let about = Read::Messages { about_pupil };
    let filtered = school.list("teacher-1", now, &about).await;
    assert_eq!(filtered, Ok(vec![5]));

    // The highest number, but not the newest time: the clock of the server was set back.
    let before_all = Time::from_seconds(day(0).seconds() - 30 * 86_400).unwrap();
    let write = to_the_teacher("pupil-2", "Hello");
    school.new_row("pupil-2", before_all, write).await;
    assert_eq!(list().await, sent[7..]);
}

/// Its author chooses the deadline, so it must not decide what is new.
async fn a_far_deadline_pushes_no_assignment_out(school: School) {
    let mut far = Vec::new();
    for number in 0..1001 {
        let write = assignment("class-7a", "Far", "Far away.", day(3650));
        far.push(school.new_row("teacher-1", day(number / 50), write).await);
    }
    let now = day(20);
    let write = assignment("class-7b", "Real", "For tomorrow.", day(21));
    let real = school.new_row("teacher-2", now, write).await;
    let list = school.list("teacher-1", now, &ASSIGNMENTS).await;
    assert_eq!(list, Ok([&[real], &far[2..]].concat()));

    // What the filter or a right leaves out doesn't count.
    let class = ClassId::new("class-7b").ok();
    let of_class = Read::Assignments { class };
    for (who, read) in [("teacher-1", of_class), ("pupil-5", ASSIGNMENTS)] {
        let list = school.list(who, now, &read).await;
        assert_eq!(list, Ok(vec![7, 8, real]), "{who}");
    }
}

/// The list ends at the first item that does not fit. An older and shorter one behind it stays out.
async fn a_list_of_messages_has_400_kib_of_text(school: School) {
    let write = |text: &str| to_the_teacher("pupil-2", text);
    school.new_row("pupil-2", day(0), write("a")).await;
    let edge = "\u{e9}".repeat(8192);
    let edge = school.new_row("pupil-2", day(0), write(&edge)).await;
    let mut long = Vec::new();
    for number in 0..12 {
        let write = to_the_teacher("pupil-1", &WIDE.repeat(8192));
        long.push(school.new_row("pupil-1", day(1 + number / 2), write).await);
    }
    let now = day(8);
    // 16 KiB and 12 times 32 KiB.
    let list = school.list("teacher-1", now, &MESSAGES).await;
    assert_eq!(list, Ok([&[edge], &long[..]].concat()));
    let last = school.new_row("pupil-2", now, write("a")).await;
    let list = school.list("teacher-1", now, &MESSAGES).await;
    assert_eq!(list, Ok([&long[..], &[last]].concat()));
}

/// The title counts too, and how long the text is as JSON doesn't.
async fn a_list_of_assignments_has_400_kib_of_text(school: School) {
    let (title, instructions) = (WIDE.repeat(512), NARROW.repeat(14 * 1024));
    let mut long = Vec::new();
    for number in 0..26 {
        let write = assignment("class-7a", &title, &instructions, day(3650));
        long.push(school.new_row("teacher-1", day(number / 4), write).await);
    }
    let now = day(7);
    // 25 times 16 KiB.
    let list = school.list("pupil-1", now, &ASSIGNMENTS).await;
    assert_eq!(list, Ok(long[1..].to_vec()));
    let write = assignment("class-7a", "a", "a", day(3650));
    long.push(school.new_row("teacher-1", now, write).await);
    let list = school.list("pupil-1", now, &ASSIGNMENTS).await;
    assert_eq!(list, Ok(long[2..].to_vec()));
}

async fn a_person_sends_50_messages_in_24_hours(school: School) {
    // To different people, about different pupils: it is one count for the sender.
    let write = |number: usize| match number % 3 {
        0 => message("pupil-1", "pupil-1", "Hello"),
        1 => message("parent-1", "pupil-1", "Hello"),
        _ => message("pupil-5", "pupil-5", "Hello"),
    };
    let of_another = message("pupil-5", "pupil-5", "Hello");
    let other_kind = assignment("class-7a", "A task", "Write.", day(30));
    fifty(&school, &MESSAGES, write, of_another, other_kind).await;
}

async fn a_teacher_makes_50_assignments_in_24_hours(school: School) {
    let of = |class| assignment(class, "A task", "Write.", day(30));
    let write = |number: usize| of(["class-7a", "class-7b"][number % 2]);
    let other_kind = message("pupil-1", "pupil-1", "Hello");
    fifty(&school, &ASSIGNMENTS, write, of("class-7b"), other_kind).await;
}

/// The limit of teacher-1. The 24 hours go back from each save, they are no calendar day.
async fn fifty(
    school: &School,
    list: &Read,
    write: impl Fn(usize) -> Write,
    of_another: Write,
    other_kind: Write,
) {
    let first = day(1);
    let shown = async || school.list("teacher-1", first, list).await.unwrap();
    school.new_row("teacher-1", first, write(0)).await;
    for number in 1..49 {
        let now = first.plus(10);
        school.new_row("teacher-1", now, write(number)).await;
    }
    let last = school.next("teacher-1", write(49));
    let Ok(Saved::Now(answer)) = school.send(&last, first.plus(10)).await else {
        panic!("number 50 is allowed")
    };

    let before = shown().await;
    let too_many = school.next("teacher-1", write(50));
    for later in [20, 86_399] {
        let saved = school.send(&too_many, first.plus(later)).await;
        assert_eq!(saved, Err(REFUSED), "{later} seconds later");
    }
    assert_eq!(shown().await, before, "nothing is saved");
    let again = school.send(&last, first.plus(30)).await;
    assert_eq!(again, Ok(Saved::Before(answer)), "a repeat is no new one");
    school
        .new_row("teacher-2", first.plus(30), of_another)
        .await;
    school
        .new_row("teacher-1", first.plus(30), other_kind)
        .await;

    // The first one is 24 hours old now. The refused save left its name free.
    let saved = school.send(&too_many, first.plus(86_400)).await;
    assert!(matches!(saved, Ok(Saved::Now(_))), "{saved:?}");
    let saved = school
        .save("teacher-1", first.plus(86_400), write(51))
        .await;
    assert_eq!(saved, Err(REFUSED));
    let now = first.plus(86_410);
    school.new_row("teacher-1", now, write(51)).await;
}

/// A test world has the fixed time of the invented school, also with a copy of the live data in it, where everything was
/// sent later. If that counted, whoever has ever written 50 messages could save nothing in a test, and no update
/// would pass any more.
async fn what_was_sent_later_does_not_count(school: School) {
    let message = || message("pupil-1", "pupil-1", "Hello");
    let task = || assignment("class-7a", "A task", "Write.", day(30));
    for number in 0..50 {
        let now = day(1).plus(1 + number * 3600);
        school.new_row("teacher-1", now, message()).await;
        school.new_row("teacher-1", now, task()).await;
    }
    for write in [message(), task()] {
        // The first one of the 50 is in the same second, so it does count, and 49 more fit.
        for _ in 0..49 {
            school
                .new_row("teacher-1", day(1).plus(1), write.clone())
                .await;
        }
        let saved = school.save("teacher-1", day(1).plus(1), write).await;
        assert_eq!(saved, Err(REFUSED));
    }
}

async fn a_person_sends_72_kib_of_messages_in_24_hours(school: School) {
    let write = |text: &str| to_the_teacher("pupil-1", text);
    let (now, long) = (day(1), WIDE.repeat(8192));
    for _ in 0..2 {
        school.new_row("pupil-1", now, write(&long)).await;
    }
    // A refused save doesn't count, so what is left is still there.
    let saved = school.save("pupil-1", now, write(&long)).await;
    assert_eq!(saved, Err(REFUSED));
    let rest = NARROW.repeat(8192);
    school.new_row("pupil-1", now, write(&rest)).await;
    // Once in each contract.
    for _ in 0..2 {
        let saved = school.save("pupil-1", now, write("a")).await;
        assert_eq!(saved, Err(REFUSED));
    }
    let other = to_the_teacher("pupil-2", &long);
    school.new_row("pupil-2", now, other).await;
    school.new_row("pupil-1", day(2), write(&long)).await;
}

async fn a_teacher_makes_72_kib_of_assignments_in_24_hours(school: School) {
    let write = |title: &str, text: &str| assignment("class-7a", title, text, day(30));
    let now = day(1);
    // The longest that a person can type: 66 KiB.
    let longest = write(&WIDE.repeat(512), &WIDE.repeat(16_384));
    school.new_row("teacher-1", now, longest).await;
    let title = "a".repeat(512);
    let too_long = write(&title, &NARROW.repeat(5633));
    assert_eq!(school.save("teacher-1", now, too_long).await, Err(REFUSED));
    let rest = write(&title, &NARROW.repeat(5632));
    school.new_row("teacher-1", now, rest).await;
    for _ in 0..2 {
        let saved = school.save("teacher-1", now, write("a", "a")).await;
        assert_eq!(saved, Err(REFUSED));
    }
    // Messages have a limit of their own.
    let hello = message("pupil-1", "pupil-1", "Hello");
    school.new_row("teacher-1", now, hello).await;
    school.new_row("teacher-1", day(2), write("a", "a")).await;
}

/// The page of hand-ins takes a missing one for "not handed in", so a shorter list would say something
/// false about a pupil.
async fn hand_ins_have_no_such_limit_and_are_never_cut(school: School) {
    let now = day(1);
    let long = WIDE.repeat(16_384);
    let mut count = 13;
    for (who, assignment) in [
        ("pupil-1", 5),
        ("pupil-1", 6),
        ("pupil-2", 1),
        ("pupil-2", 3),
        ("pupil-2", 5),
        ("pupil-2", 6),
        ("pupil-3", 4),
    ] {
        school.new_row(who, now, hand_in(assignment, &long)).await;
        count += 1;
    }
    let shown = async |read: &Read| {
        let list = school.list("teacher-1", day(6), read).await;
        list.map(|ids| ids.len())
    };
    // 448 KiB, and more with those of the seed.
    assert_eq!(shown(&SUBMISSIONS).await, Ok(count));

    let mut tasks = Vec::new();
    for number in 0..246 {
        let write = assignment("class-7a", "A task", "Write.", day(30));
        tasks.push(school.new_row("teacher-1", day(number / 50), write).await);
    }
    for task in &tasks[..245] {
        for who in ["pupil-1", "pupil-2", "pupil-3", "pupil-4"] {
            school.new_row(who, day(6), hand_in(*task, "Done")).await;
        }
    }
    assert_eq!(shown(&SUBMISSIONS).await, Ok(1000));
    school
        .new_row("pupil-1", day(6), hand_in(tasks[245], "Done"))
        .await;
    assert_eq!(shown(&SUBMISSIONS).await, Err(REFUSED));
    // One task alone can still be read.
    let one = Read::Submissions {
        assignment: Some(row(tasks[0])),
        pupil: None,
    };
    assert_eq!(shown(&one).await, Ok(4));
}
