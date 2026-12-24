//! Steps of a journey in the five worlds, on pages like those of the class app.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;
pub use yours_core::formats::release::OperationKind::{self, Read, Write};
use yours_core::formats::release::{ContractName, OperationName};
use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::guest::Page;
use yours_core::ports::versions::DataOperation;
pub use yours_updates::compare::*;

/// A verdict without its place, for tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Same,
    Person(Look),
    Unsure(Gap),
    Failed(Fault),
}

impl From<&Verdict> for Said {
    fn from(verdict: &Verdict) -> Self {
        match verdict {
            Verdict::Same => Self::Same,
            Verdict::NeedsPerson(why) => Self::Person(why.kind),
            Verdict::Unsure(why) => Self::Unsure(why.kind),
            Verdict::Failed(why) => Self::Failed(why.kind),
        }
    }
}

/// What comes out for the whole version. Whatever is compared, each step has a verdict, and none is worse
/// than the one for the whole.
pub fn said(input: &CompareInput) -> Said {
    let result = compare(input);
    assert!(result.steps.keys().eq(&input.steps), "{result:?}");
    let worst = result.steps.values().max();
    assert!(worst <= Some(&result.overall), "{result:?}");
    Said::from(&result.overall)
}

/// What the pages of the class app share. None of these has an ID.
pub const SHARED: [&str; 4] = ["head", "header", "nav", "footer"];

pub const CSS: &str = "body { margin: 0; }\np { margin-bottom: 14px; }\nh1 { font-size: 30px; }\n\
    .lead { font-size: 18px; }\nfooter { font-size: 12px; }\n";

/// A whole page, as `guests/class-app/lib/html.php` writes it.
pub fn page(main: &str) -> String {
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Assignments · Classroom</title><link rel="stylesheet" href="/app.css"></head><body><a class="skip" href="#main">Skip to content</a><header class="top"><a class="brand" href="/">Classroom</a><div class="identity"><strong>Ana Mără</strong><span>Pupil</span></div></header><div class="shell"><nav aria-label="Main"><a href="/">Home</a>
<a href="/assignments" aria-current="page">Assignments</a>
<a href="/messages">Messages</a>
</nav><main id="main" tabindex="-1">{main}</main></div><footer>Classroom <span>One place for schoolwork.</span></footer></body></html>"##
    )
}

/// A table with a row in each line and `|` between its cells.
pub fn rows<const N: usize>(table: &'static str) -> Vec<[&'static str; N]> {
    let lines = table.lines().filter(|line| !line.trim().is_empty());
    let cells = lines.map(|line| line.split('|').map(str::trim).collect::<Vec<_>>());
    cells.map(|row| row.try_into().unwrap()).collect()
}

/// `to` in the place of `from`, which has to be there once.
pub fn swap(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from} in {text}");
    text.replacen(from, to, 1)
}

pub fn key(step: u16, person: &str) -> StepKey {
    StepKey {
        journey: JourneyId::new("school-day").unwrap(),
        step,
        person: PersonId::new(person).unwrap(),
    }
}

/// One step, with these whole pages in A, A+, B and B+. A2 is like A.
pub fn worlds(a: &str, a_plus: &str, b: &str, b_plus: &str) -> CompareInput {
    let run = |html: &str| Run {
        state: RunState::Complete,
        steps: BTreeMap::from([(
            key(1, "pupil-1"),
            RecordedStep {
                possible: true,
                address: "/assignments".into(),
                page: Page {
                    status: 200,
                    headers: vec![],
                    body: html.into(),
                },
                operations: vec![],
                styles: BTreeMap::from([("/app.css".into(), CSS.into())]),
            },
        )]),
    };
    CompareInput {
        a: run(a),
        a2: run(a),
        a_plus: run(a_plus),
        b: run(b),
        b_plus: run(b_plus),
        steps: BTreeSet::from([key(1, "pupil-1")]),
        shared_parts: SHARED.map(Into::into).into(),
        renames: vec![],
        locked_check: LockedCheck::Passed,
        known_pages: BTreeSet::new(),
    }
}

/// The same for what stands in `main`.
pub fn mains(a: &str, a_plus: &str, b: &str, b_plus: &str) -> CompareInput {
    worlds(&page(a), &page(a_plus), &page(b), &page(b_plus))
}

/// The same page everywhere, and a wish that nobody sees on it.
pub fn untouched() -> CompareInput {
    let main = "<h1>Assignments</h1><p>Observe a plant</p>";
    mains(main, main, main, main)
}

/// The wish adds something, and the version still has it.
pub fn touched() -> CompareInput {
    let (base, wish) = ("<h1>Steps</h1>", "<h1>Steps</h1><p>Read page 12</p>");
    mains(base, wish, base, wish)
}

/// The version has lost the wish.
pub fn looks_different() -> CompareInput {
    let (base, wish) = ("<h1>Steps</h1>", "<h1>Steps</h1><p>Read page 12</p>");
    mains(base, wish, base, base)
}

/// A, A2, A+, B and B+.
pub fn five(input: &mut CompareInput) -> [&mut Run; 5] {
    [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ]
}

/// The first step of a run.
pub fn first(run: &mut Run) -> &mut RecordedStep {
    run.steps.values_mut().next().unwrap()
}

/// Gives the four worlds these values in their first step. A2 gets the one of A.
pub fn set<T: Clone>(
    mut input: CompareInput,
    [a, a_plus, b, b_plus]: [T; 4],
    put: impl Fn(&mut RecordedStep, T),
) -> CompareInput {
    let values = [a.clone(), a, a_plus, b, b_plus];
    for (run, value) in five(&mut input).into_iter().zip(values) {
        put(first(run), value);
    }
    input
}

/// These steps one after the other, each by this person.
pub fn journey(steps: Vec<(&str, CompareInput)>) -> CompareInput {
    let mut whole = untouched();
    whole.steps.clear();
    for run in five(&mut whole) {
        run.steps.clear();
    }
    for (number, (person, mut one)) in (1..).zip(steps) {
        let key = key(number, person);
        for (run, part) in five(&mut whole).into_iter().zip(five(&mut one)) {
            run.steps.insert(key.clone(), first(part).clone());
        }
        whole.steps.insert(key);
    }
    whole
}

pub fn operation(kind: OperationKind, name: &str, about: &[&str]) -> RecordedOperation {
    let about = about.iter().map(|person| PersonId::new(*person).unwrap());
    RecordedOperation {
        data: DataOperation {
            contract: ContractName::new("class-app-v1").unwrap(),
            operation: OperationName::new(name).unwrap(),
            kind,
            about: about.collect(),
            content: Hash::of(b""),
            allowed: true,
        },
        classes: vec![],
    }
}

/// A save of the wish: one tick of this pupil.
pub fn tick(step: &str) -> RecordedOperation {
    with(operation(Write, "extras.put", &["pupil-1"]), step)
}

/// The same operation with other content.
pub fn with(mut operation: RecordedOperation, content: &str) -> RecordedOperation {
    operation.data.content = Hash::of(content.as_bytes());
    operation
}

pub fn in_class(mut operation: RecordedOperation, class: &str) -> RecordedOperation {
    operation.classes = vec![ClassId::new(class).unwrap()];
    operation
}

pub fn refused(mut operation: RecordedOperation) -> RecordedOperation {
    operation.data.allowed = false;
    operation
}

/// The same operation through the contract of release 2, under this name.
pub fn in_v2(mut operation: RecordedOperation, name: &str) -> RecordedOperation {
    operation.data.contract = ContractName::new("class-app-v2").unwrap();
    operation.data.operation = OperationName::new(name).unwrap();
    operation
}

/// The same operation through the contract of release 1.
pub fn in_v1(mut operation: RecordedOperation) -> RecordedOperation {
    operation.data.contract = ContractName::new("class-app-v1").unwrap();
    operation
}

/// The same page in all worlds, and these operations in A, A+, B and B+.
pub fn operations(of: [Vec<RecordedOperation>; 4]) -> CompareInput {
    set(untouched(), of, |step, operations| {
        step.operations = operations
    })
}
