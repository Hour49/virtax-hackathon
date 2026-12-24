//! Steps of a journey in the five worlds, on pages like those of the class app.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;
pub use yours_core::formats::release::OperationKind::{self, Read, Write};
use yours_core::formats::release::{ContractName, FieldName, OperationName, Rename};
use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::guest::Page;
pub use yours_core::ports::versions::DataOperation;
use yours_core::time::TextTime;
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
                page: Ok(Page {
                    status: 200,
                    headers: vec![],
                    body: html.into(),
                }),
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
        people: BTreeMap::new(),
        typed: BTreeMap::new(),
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

/// The page of a step that has one.
pub fn shown(step: &mut RecordedStep) -> &mut Page {
    step.page.as_mut().unwrap()
}

/// The step ended without a page. What was recorded until then stays.
pub fn without_page(step: &mut RecordedStep, why: NoPage) {
    step.page = Err(why);
    step.styles.clear();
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

fn people(names: &[&str]) -> Vec<PersonId> {
    let name = |name: &&str| PersonId::new(*name).unwrap();
    names.iter().map(name).collect()
}

fn contract(number: u8) -> ContractName {
    ContractName::new(format!("class-app-v{number}")).unwrap()
}

pub fn operation(kind: OperationKind, name: &str, about: &[&str]) -> DataOperation {
    DataOperation {
        contract: contract(1),
        operation: OperationName::new(name).unwrap(),
        kind,
        about: people(about),
        classes: vec![],
        content: BTreeMap::new(),
        allowed: true,
    }
}

/// A save of the wish: one tick of this pupil.
pub fn tick(step: &str) -> DataOperation {
    let put = operation(Write, "extras.put", &["pupil-1"]);
    with(put, &format!("family=steps key={step} value=true"))
}

/// A task that the app itself saves. It belongs to a class and names nobody.
pub fn task(title: &str) -> DataOperation {
    let create = operation(Write, "assignments.create", &[]);
    in_class(with(create, &format!("class=7a title={title}")), "class-7a")
}

/// The same operation with these fields, such as `title=Map urgent=false`. The values are JSON.
pub fn with(mut operation: DataOperation, fields: &str) -> DataOperation {
    let field = |field: &str| {
        let (name, value) = field.split_once('=').unwrap();
        (FieldName::new(name).unwrap(), Hash::of(value.as_bytes()))
    };
    operation.content = fields.split_whitespace().map(field).collect();
    operation
}

pub fn for_another(mut operation: DataOperation) -> DataOperation {
    operation.about = people(&["pupil-2"]);
    operation
}

pub fn in_class(mut operation: DataOperation, class: &str) -> DataOperation {
    operation.classes = vec![ClassId::new(class).unwrap()];
    operation
}

pub fn refused(mut operation: DataOperation) -> DataOperation {
    operation.allowed = false;
    operation
}

/// The same operation through the contract with this number, under this name.
pub fn through(number: u8, name: &str, mut operation: DataOperation) -> DataOperation {
    operation.contract = contract(number);
    operation.operation = OperationName::new(name).unwrap();
    operation
}

/// A line of the reviewed list that only gives an operation another name.
pub fn rename(kind: OperationKind, from: (u8, &str), to: (u8, &str)) -> Rename {
    Rename {
        from_contract: contract(from.0),
        to_contract: contract(to.0),
        from: OperationName::new(from.1).unwrap(),
        to: OperationName::new(to.1).unwrap(),
        kind,
        renamed_fields: BTreeMap::new(),
        new_fields: BTreeMap::new(),
        reviewed_by: PersonId::new("owner-1").unwrap(),
        reviewed_at: TextTime::try_from("2026-12-23T12:00:00Z".to_owned()).unwrap(),
    }
}

/// The same line with fields: `old>new` for each renamed one, and the new ones as a JSON object.
pub fn with_fields(mut line: Rename, renamed: &str, new: &str) -> Rename {
    let pair = |pair: &str| {
        let (old, new) = pair.split_once('>').unwrap();
        (FieldName::new(old).unwrap(), FieldName::new(new).unwrap())
    };
    line.renamed_fields = renamed.split_whitespace().map(pair).collect();
    line.new_fields = serde_json::from_str(new).unwrap();
    line
}

/// The same page in all worlds, and these operations in A, A+, B and B+.
pub fn operations(of: [Vec<DataOperation>; 4]) -> CompareInput {
    set(untouched(), of, |step, operations| {
        step.operations = operations
    })
}
