//! The update as a whole: which step may follow which.

use crate::stage::{Stage, V, built, new, old, owner, records};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::UpdateState::{
    Copied, Done, Migrated, Planned, Ready, Stopped, Switching, VersionsTested,
};
use yours_core::version::{Part, UpdateState, Verdict};
use yours_testkit::build::{operation, version};
use yours_updates::plan::{Event, MOST_LOST_SWITCHES, Refused};

const ONE: [crate::stage::Row<'_>; 1] = [("steps", "main", &["ana"])];
const ALL: [UpdateState; 8] = [
    Planned,
    Copied,
    Migrated,
    VersionsTested,
    Ready,
    Switching,
    Done,
    Stopped,
];

fn tested() -> Event {
    Event::Tested {
        without_the_owner: false,
    }
}

fn migrated(new_app: Verdict) -> Event {
    Event::Migrated { new_app }
}

fn begins() -> Event {
    Event::SwitchBegins(operation("the-switch"))
}

fn switched() -> Event {
    Event::Switched(operation("the-switch"))
}

fn never() -> Event {
    Event::SwitchNeverHappened(operation("the-switch"))
}

fn put_off() -> Event {
    Event::SwitchPutOff(operation("the-switch"))
}

fn lost(why: &str) -> Event {
    Event::SwitchLost {
        switch: operation("the-switch"),
        why: why.to_owned(),
    }
}

/// An update with one version, which passed as soon as that was possible.
fn at(state: UpdateState) -> Stage {
    if state == Stopped {
        let mut stage = at(Ready);
        stage.happens(Event::Stopped);
        return stage;
    }
    let mut stage = Stage::planned(&ONE);
    if state == Planned {
        return stage;
    }
    stage.happens(Event::Copied);
    if state == Copied {
        return stage;
    }
    stage.happens(migrated(Verdict::Passed));
    stage.passes("steps", 1);
    stage.goes_on_to(state);
    assert_eq!(stage.record.state, state);
    stage
}

/// Every step from every state. What is not named here is refused, and the repeat of the step that
/// led to a state changes nothing.
#[test]
fn every_step_from_every_state() {
    let steps: [(Event, &[(UpdateState, UpdateState)]); 10] = [
        (Event::Copied, &[(Planned, Copied), (Copied, Copied)]),
        (
            migrated(Verdict::Passed),
            &[(Copied, Migrated), (Migrated, Migrated)],
        ),
        (
            tested(),
            &[(Migrated, VersionsTested), (VersionsTested, VersionsTested)],
        ),
        (Event::Prepared, &[(VersionsTested, Ready), (Ready, Ready)]),
        (begins(), &[(Ready, Switching), (Switching, Switching)]),
        (switched(), &[(Switching, Done), (Done, Done)]),
        (never(), &[(Switching, Stopped)]),
        (put_off(), &[(Switching, Ready), (Ready, Ready)]),
        (lost("no room"), &[(Switching, Ready), (Ready, Ready)]),
        (
            Event::Stopped,
            &[
                (Planned, Stopped),
                (Copied, Stopped),
                (Migrated, Stopped),
                (VersionsTested, Stopped),
                (Ready, Stopped),
                (Stopped, Stopped),
            ],
        ),
    ];
    for state in ALL {
        for (event, allowed) in &steps {
            let mut stage = at(state);
            let before = stage.record.clone();
            let to = allowed.iter().find(|(from, _)| *from == state);
            match to {
                Some((_, to)) => {
                    stage.happens(event.clone());
                    assert_eq!(stage.record.state, *to, "{state:?}, {event:?}");
                    if *to == state {
                        assert_eq!(stage.record, before);
                    }
                    assert_eq!(stage.record.versions, before.versions);
                }
                None => stage.refuses(event, &Refused::WrongState(state)),
            }
        }
    }
}

/// After the copy failed or the owner called it off, and also when the switch surely never happened.
#[test]
fn an_update_that_stopped_or_is_done_stays_so() {
    let mut stage = at(Switching);
    stage.happens(never());
    assert_eq!(stage.record.state, Stopped);
    for event in [Event::Copied, begins(), switched(), tested()] {
        stage.refuses(&event, &Refused::WrongState(Stopped));
    }
    assert_eq!(stage.work(), []);
    let stage = at(Done);
    for event in [Event::Stopped, never(), begins()] {
        stage.refuses(&event, &Refused::WrongState(Done));
    }
}

/// Nothing that was tested is lost, and the next switch is a new one. The owner can still call it off.
#[test]
fn a_switch_that_was_put_off_can_be_tried_again() {
    let before = at(Ready).record;
    let mut stage = at(Switching);
    stage.happens(put_off());
    assert_eq!(stage.record, before);
    let mut stopped = stage.clone();
    stopped.happens(Event::Stopped);
    let next = operation("the-next-switch");
    stage.happens(Event::SwitchBegins(next.clone()));
    stage.refuses(&switched(), &Refused::OtherSwitch);
    stage.happens(Event::Switched(next));
    assert_eq!(stage.record.state, Done);
}

/// It comes again twice with everything that was tested. The third one ends the update, and the reason does not
/// blame the release. A point that takes too long in between counts for nothing.
#[test]
fn the_third_switch_that_is_lost_stops_the_update() {
    let mut stage = at(Ready);
    let tested = stage.record.versions.clone();
    for number in 1..MOST_LOST_SWITCHES {
        stage.happens(begins());
        stage.happens(lost("the first reason"));
        // It is sent again after a crash.
        stage.happens(lost("the first reason"));
        assert_eq!(stage.record.state, Ready);
        assert_eq!(stage.record.switch, None);
        assert_eq!(stage.record.lost_switches, number);
        assert_eq!(stage.record.why_stopped, None);
        stage.happens(begins());
        stage.happens(put_off());
        assert_eq!(stage.record.lost_switches, number);
    }
    stage.happens(begins());
    stage.happens(lost("no room"));
    stage.happens(lost("no room"));
    assert_eq!(stage.record.state, Stopped);
    assert_eq!(stage.record.lost_switches, MOST_LOST_SWITCHES);
    assert_eq!(stage.record.versions, tested);
    let why = stage.record.why_stopped.unwrap();
    assert!(why.contains("could not be reached"), "{why}");
    assert!(why.ends_with("no room"), "{why}");
    assert!(!why.contains("first reason"), "{why}");
}

/// If the plain new app is broken, no version is built at all.
#[test]
fn a_broken_new_app_stops_the_update() {
    let mut stage = at(Copied);
    for unusable in [Verdict::Unsure, Verdict::LooksDifferent] {
        stage.refuses(&migrated(unusable), &Refused::WrongVerdict);
    }
    stage.happens(migrated(Verdict::Failed));
    assert_eq!(stage.record.state, Stopped);
    assert_eq!(stage.work(), []);
}

/// A switch that we don't know the end of can't be stopped, and another one can't answer for it.
#[test]
fn only_the_live_database_ends_a_switch() {
    let ready = at(Ready);
    assert_eq!(ready.record.switch, None);
    let stage = at(Switching);
    let ours = operation("the-switch");
    assert_eq!(stage.record.switch.as_ref(), Some(&ours));
    stage.refuses(&Event::Stopped, &Refused::WrongState(Switching));
    let other = operation("another-switch");
    for event in [
        Event::SwitchBegins(other.clone()),
        Event::Switched(other.clone()),
        Event::SwitchNeverHappened(other.clone()),
        Event::SwitchPutOff(other.clone()),
        Event::SwitchLost {
            switch: other.clone(),
            why: String::new(),
        },
    ] {
        stage.refuses(&event, &Refused::OtherSwitch);
    }
    let done = at(Done);
    assert_eq!(done.record.switch.as_ref(), Some(&ours));
    done.refuses(&Event::Switched(other), &Refused::OtherSwitch);
}

/// Work on versions needs the migrated copy. The list of a running switch is fixed. After it, the
/// tries go on.
#[test]
fn versions_change_only_when_that_can_be_right() {
    let build = new("steps", 1);
    let events = [
        V::TryBegins {
            parent: None,
            number: 1,
        },
        built("steps", 1),
        V::Found {
            build: build.clone(),
            part: Part::OwnCheck,
            verdict: Verdict::Passed,
        },
        records(&build, "ana", Verdict::Passed),
        V::OldVersion {
            build: old("steps"),
            safety: Safe,
        },
    ];
    for state in ALL {
        let mut stage = at(state);
        for event in &events {
            if [Migrated, VersionsTested, Ready, Done].contains(&state) {
                stage.of("steps", event.clone());
            } else {
                let why = Refused::WrongState(state);
                stage.refuses_of("steps", event.clone(), &why);
                stage.refuses_of("steps", owner(&build, true), &why);
                assert_eq!(stage.work(), [], "{state:?}");
            }
        }
        assert_eq!(stage.record.state, state);
    }
}

/// Every version has to have a result, and a version whose people stay needs to know if it can.
#[test]
fn the_tests_are_over_when_nothing_is_missing() {
    let still = Refused::StillTesting(vec![version("steps")]);
    let mut stage = Stage::new(&ONE);
    for without_the_owner in [false, true] {
        let event = Event::Tested { without_the_owner };
        stage.refuses(&event, &still);
    }
    stage.is_built("steps", 1);
    stage.refuses(&tested(), &still);
    let mut passed = stage.clone();
    passed.all_pass_but("steps", None);
    passed.happens(tested());

    // Two more tries are left. They can go on after the switch.
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    stage.refuses(&tested(), &still);
    stage.old_is("steps", Safe);
    stage.happens(tested());

    // Without any version, there is nothing to wait for.
    let mut empty = Stage::new(&[]);
    assert_eq!(empty.work(), []);
    empty.happens(tested());
    empty.goes_on_to(Done);
}

/// A late result does not send the update back, and it counts for where people go.
#[test]
fn a_late_failure_before_the_switch_still_counts() {
    let mut stage = at(Ready);
    stage.finds("steps", Part::Comparison, Verdict::Failed);
    assert_eq!(stage.record.state, Ready);
    let to = stage.sends("ana", &yours_testkit::build::wish("steps"));
    assert_eq!(to, yours_core::serves::AppVersion::Main);
}
