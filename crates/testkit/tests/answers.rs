//! The fakes that give the answers of a test.
#![allow(clippy::unwrap_used)]

use serde_json::json;
use std::sync::Arc;
use yours_core::formats::check::{Check, FailureReason};
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::ids::{Hash, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{Method, Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::model::ModelError;
use yours_core::ports::versions::{
    CheckError, Checks, DataOperation, Observation, Observations, Rebuild, RebuildError,
    RebuildOrder, Rebuilt, StepRun, VisitError,
};
use yours_core::serves::AppVersion;
use yours_testkit::answers::{FakeChecks, FakeObservations, FakeRebuild, check_run};
use yours_testkit::build::{built, extra, family, file, machine, person, release};
use yours_testkit::{run, suite};

fn check(link: &str) -> Check {
    serde_json::from_value(json!({
        "version": 1,
        "names": { "links": [link], "headings": [], "labels": [], "records": [] },
        "scenes": [
            { "as": "pupil-1", "steps": [
                { "open": "/" }, { "follow": { "link": link } }, { "expect_status": 200 },
                { "expect_absent": { "target": { "page": true }, "text": "x" } },
            ]},
            { "as": "pupil-2", "steps": [{ "open": "/" }, { "expect_status": 200 }] },
        ],
    }))
    .unwrap()
}

fn world() -> TestWorld {
    TestWorld {
        beside: None,
        id: TestWorldId::new("world-1").unwrap(),
        app: machine("machine-1"),
        database: machine("machine-2"),
    }
}

#[test]
fn the_fake_checks_pass_the_suite() {
    run(suite::checks::run(async || {
        let checks = FakeChecks::new(|check, _, _| {
            let missing = [(1, 2, FailureReason::NotFound)];
            let has_link = check
                .names
                .links
                .as_slice()
                .iter()
                .any(|l| l.as_str() == "Steps");
            let fails: &[_] = if has_link { &[] } else { &missing };
            Ok(check_run(check, fails).unwrap())
        });
        suite::checks::Setup {
            checks: Arc::new(checks),
            world: world(),
            wish: family("family-steps"),
            passes: check("Steps"),
            misses_a_link: check("Missing"),
        }
    }));
}

#[test]
fn a_failed_expectation_does_not_end_its_scene() {
    let fails = [
        (1, 3, FailureReason::ExpectationFailed),
        (2, 1, FailureReason::RequestFailed),
    ];
    let steps = check_run(&check("Steps"), &fails).unwrap().steps;
    let short: String = steps
        .iter()
        .map(|step| match step {
            StepRun::Passed => 'p',
            StepRun::Failed(_) => 'f',
            StepRun::NotReached => 'n',
        })
        .collect();
    assert_eq!(short, "ppfpfn");
}

#[test]
fn a_check_can_have_no_result_and_every_run_is_remembered() {
    run(async {
        let checks = FakeChecks::new(|check, _, _| Ok(check_run(check, &[]).unwrap()));
        let why = "planned".to_owned();
        checks.faults.next((), CheckError::BadCheck { why });
        let (check, world, steps) = (check("Steps"), world(), family("family-steps"));
        checks.run(&check, Some(&steps), &world).await.unwrap_err();
        checks.run(&check, None, &world).await.unwrap();
        let world = world.id;
        assert_eq!(checks.runs(), [(Some(steps), world.clone()), (None, world)]);
    });
}

fn order() -> RebuildOrder {
    let old = built("steps");
    let build = old.build.unwrap();
    RebuildOrder {
        version: old.id,
        new_parent: AppVersion::Main,
        release: release("release-2"),
        words: old.words,
        old_change: build.change,
        names: build.check.names,
        try_number: 1,
        last_failure: None,
    }
}

fn rebuild() -> FakeRebuild {
    let (fake, order) = (FakeRebuild::default(), order());
    let why = "it was cut off".to_owned();
    fake.answer(&order.version, 1, Err(RebuildError::NotUsable { why }));
    let good = Rebuilt {
        change: order.old_change,
        files: vec![file("pages/steps.php", "the page of steps\n")],
        made_by: built("steps").build.unwrap().made_by,
    };
    fake.answer(&order.version, 2, Ok(good));
    fake
}

#[test]
fn the_fake_rebuild_passes_the_suite() {
    run(suite::rebuild::run(async || suite::rebuild::Setup {
        rebuild: Arc::new(rebuild()),
        order: order(),
    }));
}

#[test]
fn a_try_without_an_answer_is_an_error() {
    let fake = rebuild();
    let third = RebuildOrder {
        try_number: 3,
        ..order()
    };
    let answer = run(fake.rebuild(&third));
    let refused = matches!(answer, Err(RebuildError::Model(ModelError::Refused { .. })));
    assert!(refused);
    assert_eq!(fake.orders(), [third]);
}

fn request(path: &str) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: vec![],
        body: vec![],
    }
}

fn other_world() -> TestWorldId {
    TestWorldId::new("world-2").unwrap()
}

fn observations() -> FakeObservations {
    let fake = FakeObservations::default();
    let operation = |name: &str| DataOperation {
        contract: ContractName::new("class-app-v1").unwrap(),
        operation: OperationName::new(name).unwrap(),
        kind: OperationKind::Read,
        about: vec![person("pupil-1")],
        classes: vec![],
        content: [(FieldName::new("family").unwrap(), Hash::of(name.as_bytes()))].into(),
        allowed: true,
    };
    let shown = Observation {
        page: Page {
            status: 200,
            headers: vec![],
            body: b"home".to_vec(),
        },
        operations: vec![operation("me.get"), operation("assignments.list")],
        form_id: None,
    };
    let ana = person("pupil-1");
    fake.shows(&world().app, &ana, "/", shown);
    let record = extra("family-steps", "a");
    fake.has_record(&world().id, &ana, &record, json!({ "done": true }));
    fake.has_record(&other_world(), &ana, &record, json!({ "done": false }));
    fake
}

#[test]
fn the_fake_observations_pass_the_suite() {
    run(suite::observations::run(async || {
        suite::observations::Setup {
            observations: Arc::new(observations()),
            world: world().id,
            other_world: other_world(),
            machine: world().app,
            live: machine("machine-9"),
            request: request("/"),
        }
    }));
}

#[test]
fn a_visit_that_nobody_planned_is_an_error() {
    run(async {
        let (fake, ana) = (observations(), person("pupil-1"));
        let other = fake.visit(&world().app, &ana, &request("/other")).await;
        assert!(matches!(
            other,
            Err(VisitError::Store(StoreError::Failed { .. }))
        ));
        fake.faults.next((), VisitError::NotATest);
        let failed = fake.visit(&world().app, &ana, &request("/")).await;
        assert_eq!(failed, Err(VisitError::NotATest));
    });
}
