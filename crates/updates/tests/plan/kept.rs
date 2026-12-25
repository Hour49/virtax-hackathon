//! What the record keeps for the owner about the tries of a version.

use crate::stage::{Stage, V, new};
use std::collections::BTreeMap;
use yours_core::formats::journey::JourneyId;
use yours_core::ports::versions::LastFailure;
use yours_core::version::{How, NotSeen, Part, Try, Verdict};
use yours_testkit::build::version;
use yours_updates::plan::Refused;

const TWO: [crate::stage::Row<'_>; 2] = [("steps", "main", &["ana"]), ("extra", "steps", &["ben"])];

fn why(text: &str) -> LastFailure {
    let why = text.to_owned();
    LastFailure::OtherTest { why }
}

fn failures(stage: &Stage, id: &str) -> Vec<(u8, LastFailure)> {
    let row = stage.record.versions.get(&version(id));
    let all = row.map(|row| row.failures.clone());
    all.unwrap_or_default().into_iter().collect()
}

fn fails(stage: &mut Stage, id: &str, number: u8, text: &str) {
    stage.fails(id, number);
    let why = why(text);
    stage.of(id, V::TryFails { number, why });
}

#[test]
fn the_reason_of_each_try_stays() {
    let mut stage = Stage::new(&TWO);
    fails(&mut stage, "steps", 1, "one");
    fails(&mut stage, "steps", 2, "two");
    // The answer got lost, and it is sent again.
    let again = why("two");
    stage.of(
        "steps",
        V::TryFails {
            number: 2,
            why: again,
        },
    );
    // Nothing usable came out of the last one.
    stage.begins("steps", 3);
    stage.of("steps", V::NotUsable { number: 3 });
    let not_usable = LastFailure::NotUsable {
        why: "three".to_owned(),
    };
    let three = V::TryFails {
        number: 3,
        why: not_usable.clone(),
    };
    stage.of("steps", three);
    let expected = [(1, why("one")), (2, why("two")), (3, not_usable)];
    assert_eq!(failures(&stage, "steps"), expected);
    assert_eq!(failures(&stage, "extra"), [], "the other one has not begun");
}

/// The second silence in the same place is the reason, and no other event says so.
#[test]
fn a_try_that_was_silent_twice_has_a_reason_too() {
    let mut stage = Stage::new(&TWO);
    fails(&mut stage, "steps", 1, "one");
    stage.is_built("steps", 2);
    let build = new("steps", 2);
    for round in 1..=2 {
        stage.of(
            "steps",
            V::TestsBegin {
                build: build.clone(),
                round,
            },
        );
        let part = Part::Comparison;
        let silent = V::Silent {
            build: build.clone(),
            part,
            why: why("silent"),
        };
        assert_eq!(failures(&stage, "steps").len(), 1, "round {round}");
        stage.of("steps", silent);
    }
    let expected = [(1, why("one")), (2, why("silent"))];
    assert_eq!(failures(&stage, "steps"), expected);
}

/// The tries of a child begin again at 1 when its parent is built again. The old reasons were about code
/// that stands on something which is gone.
#[test]
fn they_begin_again_with_the_tries() {
    let mut stage = Stage::new(&TWO);
    stage.looks_different("steps", 1);
    stage.owner_says("steps", true);
    fails(&mut stage, "extra", 1, "on the first parent");
    fails(&mut stage, "extra", 2, "on the first parent");
    stage.owner_says("steps", false);
    stage.passes("steps", 2);
    stage.begins("extra", 1);
    assert_eq!(failures(&stage, "extra"), []);
    // A restart begins the same try again, and nothing is lost by that.
    let build = new("extra-again", 1);
    let next = V::Built {
        number: 1,
        version: version("extra-again-1"),
        build: build.clone(),
        how: How::Rebuilt,
    };
    stage.of("extra", next);
    stage.finds("extra", Part::OwnCheck, Verdict::Failed);
    stage.of(
        "extra",
        V::TryFails {
            number: 1,
            why: why("new"),
        },
    );
    stage.begins("extra", 1);
    assert_eq!(failures(&stage, "extra"), [(1, why("new"))]);
}

fn not_seen(page: &str) -> NotSeen {
    NotSeen {
        pages: [page.to_owned()].into(),
        journeys: [JourneyId::new("teacher").unwrap()].into(),
        check_step: None,
    }
}

fn its(stage: &Stage) -> NotSeen {
    let tries = stage.record.versions[&version("steps")]
        .tries
        .as_ref()
        .unwrap();
    match &tries.last {
        Try::Built(new) => new.not_seen.clone(),
        other @ (Try::Running | Try::NotUsable) => panic!("{other:?}"),
    }
}

#[test]
fn what_was_not_seen_belongs_to_one_build() {
    let mut stage = Stage::new(&TWO);
    stage.is_built("steps", 1);
    assert_eq!(its(&stage), NotSeen::default());
    let says = |number, page| V::NotSeen {
        build: new("steps", number),
        not_seen: not_seen(page),
    };
    for _ in 0..2 {
        stage.of("steps", says(1, "/messages"));
        assert_eq!(its(&stage), not_seen("/messages"));
    }
    let found = |stage: &Stage| -> BTreeMap<Part, Verdict> {
        let tries = stage.record.versions[&version("steps")]
            .tries
            .clone()
            .unwrap();
        let Try::Built(new) = tries.last else {
            panic!("{tries:?}");
        };
        new.found
    };
    assert_eq!(found(&stage), [].into(), "it is no verdict");
    stage.refuses_of("steps", says(2, "/"), &Refused::OtherBuild);
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    stage.is_built("steps", 2);
    assert_eq!(its(&stage), NotSeen::default());
    stage.refuses_of("steps", says(1, "/"), &Refused::OtherBuild);
}
