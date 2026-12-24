use std::collections::BTreeMap;
pub use yours_core::formats::release::{ContractName, OperationKind, OperationName, Rename};
pub use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::guest::Page;
use yours_core::ports::versions::DataOperation;
pub use yours_updates::compare::*;

#[derive(Debug, Clone, Copy)]
pub enum Want {
    Same,
    Fail(ReasonKind),
    Review(ReasonKind),
}

pub fn key(route: &str) -> PageKey {
    PageKey {
        journey: "seed".into(),
        step: 1,
        person: PersonId::new("pupil-1").unwrap(),
        route: route.into(),
    }
}

pub fn recorded(route: &str, html: &str) -> RecordedPage {
    RecordedPage {
        key: key(route),
        page: Page {
            status: 200,
            headers: vec![],
            body: html.as_bytes().to_vec(),
        },
        operations: vec![],
        styles: BTreeMap::new(),
    }
}

pub fn fixture(a: &str, ap: &str, b: &str, bp: &str) -> CompareInput {
    let run = |html| Run {
        state: RunState::Complete,
        pages: vec![recorded("/tasks", html)],
    };
    CompareInput {
        a: run(a),
        a2: run(a),
        a_plus: run(ap),
        b: run(b),
        b_plus: run(bp),
        pages: vec![PageSpec {
            key: key("/tasks"),
            shared_parts: vec![],
            fields: vec![],
        }],
        known_routes: vec!["/tasks".into()],
        noise: vec![],
        renames: vec![],
        catalogs: vec![],
        locked_check: LockedCheck::Passed,
        limits: CompareLimits {
            html_bytes: 64 * 1024,
            dom_depth: 64,
            dom_nodes: 4096,
            style_bytes: 64 * 1024,
            pages_per_run: 200,
            operations_per_page: 1000,
        },
    }
}

pub fn plain() -> CompareInput {
    fixture(
        "<main>Task</main>",
        "<main>Task</main>",
        "<main>Task</main>",
        "<main>Task</main>",
    )
}

pub fn touched() -> CompareInput {
    fixture(
        "<main>Task</main>",
        "<main>Task <b>Steps</b></main>",
        "<main>Task</main>",
        "<main>Task <b>Steps</b></main>",
    )
}

pub fn first(run: &mut Run) -> &mut RecordedPage {
    run.pages.first_mut().unwrap()
}

pub fn html(run: &mut Run, value: &str) {
    first(run).page.body = value.as_bytes().to_vec();
}

pub fn operation(
    kind: OperationKind,
    name: &str,
    person: &str,
    content: &str,
) -> RecordedOperation {
    RecordedOperation {
        data: DataOperation {
            contract: ContractName::new("class-app-v1").unwrap(),
            operation: OperationName::new(name).unwrap(),
            kind,
            about: vec![PersonId::new(person).unwrap()],
            content: Hash::of(content.as_bytes()),
            allowed: true,
        },
        classes: vec![],
    }
}

pub fn write(content: &str) -> RecordedOperation {
    operation(OperationKind::Write, "extras.put", "pupil-1", content)
}

pub fn read(name: &str, person: &str) -> RecordedOperation {
    operation(OperationKind::Read, name, person, "query")
}

pub fn with_write() -> CompareInput {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![write("step-1=true")];
    first(&mut input.b_plus).operations = vec![write("step-1=true")];
    input
}

pub fn assert_verdict(actual: &Verdict, want: Want) {
    match (actual, want) {
        (Verdict::Same, Want::Same) => {}
        (Verdict::Failed(why), Want::Fail(kind))
        | (Verdict::NeedsPerson(why), Want::Review(kind)) => assert_eq!(why.kind, kind),
        _ => panic!("expected {want:?}, got {actual:?}"),
    }
}

pub fn check(input: &CompareInput, want: Want) -> Comparison {
    let result = compare(input);
    assert_verdict(&result.overall, want);
    assert_eq!(
        result.pages.len(),
        input.pages.len(),
        "every planned observation needs a result"
    );
    result
}

pub fn approve(input: &mut CompareInput, id: &str, field: Field, meaning: Meaning) {
    let place = Place {
        element_id: id.into(),
        field,
    };
    input.pages[0].fields.push(ClassifiedField {
        place: place.clone(),
        meaning,
    });
    input.noise.push(NoiseRule {
        page: key("/tasks"),
        place,
        kind: NoiseKind::Timestamp,
    });
}

pub fn add_page(input: &mut CompareInput, route: &str) {
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        run.pages.push(recorded(route, "<main>Other</main>"));
    }
    input.pages.push(PageSpec {
        key: key(route),
        shared_parts: vec![],
        fields: vec![],
    });
    input.known_routes.push(route.into());
}

macro_rules! page_case {
    ($name:ident, $a:expr, $ap:expr, $b:expr, $bp:expr, $want:expr) => {
        #[test]
        fn $name() {
            check(&fixture($a, $ap, $b, $bp), $want);
        }
    };
}
