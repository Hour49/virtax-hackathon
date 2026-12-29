//! "Not now": a version that causes it can't hold up the update, and trouble of ours costs nobody their
//! version (spec 05, "Whose fault is it?").

use crate::outside::until_it_ends;
use crate::stage::{
    BREAKS_APP, BROKEN, GOOD, How, NOT_NOW, Now, Program, Stage, Wish, a_wish, id, no_answer,
    our_failure,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use yours_core::formats::change::Change;
use yours_core::ids::Hash;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::{Points, Which};
use yours_core::ports::versions::{CheckError, RebuildError, Rebuilt};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{MadeBy, OldVersionSafety, UpdateState};
use yours_testkit::answers::FakeRebuild;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_testkit::updates::Makes;
use yours_updates::plan::{MOST_GOES, MOST_ROUNDS};
use yours_updates::rebuild::{Ports, Rebuilder};

const fn steps(tries: &'static [&'static str], old: Option<OldVersionSafety>) -> Wish {
    a_wish("steps", &["pupil-1"], tries, old)
}

/// The plain new app is tested, and no version is built yet.
fn before_the_versions(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Migrated {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

fn until_a_candidate(stage: &Stage, program: &Program) {
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
}

fn waits(program: &Program, what: &str) {
    let now = run(program.updates.go_on());
    assert!(matches!(now, Now::NotNow { .. }), "{what}: {now:?}");
}

fn orders_of(stage: &Stage, name: &str) -> Vec<u8> {
    let orders = stage.builds.orders().into_iter();
    let its = orders.filter(|order| order.old.id == id(name));
    its.map(|order| order.number).collect()
}

/// On purpose and every time. Its own people stay safe, and everybody else comes along.
#[test]
fn a_version_that_can_never_be_built_does_not_stop_the_update() {
    for (old, to) in [
        (Some(Safe), "steps, old"),
        (Some(Unsafe), "main"),
        (None, "main"),
    ] {
        let good = a_wish("good", &["pupil-2"], &[GOOD], None);
        let stage = Stage::new(&[steps(&[NOT_NOW; 3], old), good]);
        let program = stage.program();
        stage.begins(&program);
        let pauses = program.goes_on_after_each_pause();
        assert!(pauses <= usize::from(MOST_GOES), "{pauses}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
        assert_eq!(stage.uses("pupil-2"), "good, new");
        assert!(stage.has("pupil-1", "steps", "kept"));
        assert_eq!(stage.version("steps").cannot_start, to == "main");
        assert_eq!(orders_of(&stage, "steps"), [1; MOST_GOES as usize]);
        // The look at the plain new app is no version of anybody.
        let versions = run(stage.ledger.versions()).unwrap();
        assert_eq!(versions.len(), 3, "both old ones and the good new one");
    }
}

/// No other version is there that could show whether the platform works.
#[test]
fn it_needs_no_other_version_to_find_that_out() {
    let stage = Stage::new(&[steps(&[NOT_NOW], Some(Safe))]);
    let program = before_the_versions(&stage);
    for go in 1..=MOST_GOES {
        assert_eq!(stage.goes("steps"), go - 1);
        run(program.updates.go_on());
    }
    assert_eq!(stage.goes("steps"), MOST_GOES);
    assert_eq!(program.looks(), usize::from(MOST_GOES));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// The first try was fine to build and failed its check. What is built on it stays behind too.
#[test]
fn a_later_try_has_the_same_limit() {
    let child = Wish {
        parent: "steps",
        ..a_wish("child", &["pupil-2"], &[GOOD], Some(Safe))
    };
    let stage = Stage::new(&[steps(&[BROKEN, NOT_NOW, GOOD], Some(Unsafe)), child]);
    let program = stage.program();
    stage.begins(&program);
    program.goes_on_after_each_pause();
    assert!(stage.check(&program));
    assert_eq!(orders_of(&stage, "steps"), [1, 2, 2, 2]);
    assert!(orders_of(&stage, "child").is_empty());
    assert_eq!(stage.uses("pupil-1"), "main");
    assert_eq!(stage.uses("pupil-2"), "child, old");
}

/// Each piece in a program of its own. A counter in memory would begin again.
#[test]
fn a_restart_gives_no_go_away() {
    let stage = Stage::new(&[steps(&[NOT_NOW], Some(Safe))]);
    stage.begins(&stage.program());
    for _ in 0..50 {
        if run(stage.program().updates.go_on()) == Now::NoUpdate {
            break;
        }
    }
    assert!(stage.check(&stage.program()));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(orders_of(&stage, "steps").len(), usize::from(MOST_GOES));
}

/// What the version brings ends our own program, each time that it is built.
#[test]
fn a_version_that_ends_our_program_has_the_same_limit() {
    let stage = Stage::new(&[steps(&[GOOD], Some(Safe))]);
    drop(before_the_versions(&stage));
    for go in 1..=MOST_GOES {
        let program = stage.start(Places::hanging_at("one_try", Hangs::Before));
        run(program.updates.recover()).unwrap();
        assert_eq!(until_it_ends(program.updates.go_on()), None, "go {go}");
        assert_eq!(stage.goes("steps"), go);
    }
    let program = stage.start(Places::hanging_at("one_try", Hangs::Before));
    run(program.updates.recover()).unwrap();
    assert_eq!(until_it_ends(program.updates.go_on()), Some(Now::GoOn));
    drop(program);
    let program = stage.repair();
    assert!(orders_of(&stage, "steps").is_empty());
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// Trouble that is made on purpose.
type Fails = fn(&Stage);

fn fleet(call: FleetCall, fault: FleetFault) -> impl Fn(&Stage) {
    move |stage| stage.fleet.faults.next(call, fault)
}

/// What can go wrong in the look at the plain new app.
const NEW_APP_FAILS: [(&str, Fails); 12] = [
    ("no clean point", |stage| {
        fleet(FleetCall::Publish, FleetFault::Lost)(stage);
    }),
    ("a clean point that nobody heard of", |stage| {
        fleet(FleetCall::Publish, FleetFault::LostButDone)(stage);
    }),
    ("a clean point that does not start", |stage| {
        fleet(FleetCall::Publish, FleetFault::CannotStart)(stage);
    }),
    ("no room", |stage| {
        fleet(FleetCall::CopyWorld, FleetFault::Full)(stage);
    }),
    ("no world", |stage| {
        fleet(FleetCall::CopyWorld, FleetFault::LostButDone)(stage);
    }),
    ("a world that starts for ever", |stage| {
        fleet(FleetCall::CopyWorld, FleetFault::StillStarting)(stage);
    }),
    ("database change", |stage| {
        stage
            .live
            .faults
            .next(LiveCall::Migrate, LiveFault::Refuses);
    }),
    ("database change, not reached", |stage| {
        stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
    }),
    ("gate", |stage| {
        stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }),
    ("database", |stage| {
        stage.checks.faults.next((), our_failure());
    }),
    ("no answer", |stage| {
        stage.checks.faults.next((), no_answer());
    }),
    ("the owner's check", |stage| {
        *stage.new_app.lock().unwrap() = BREAKS_APP;
    }),
];

/// The version can't be built, and the plain new app can't be built or tested either. So it was not the
/// version, however long it takes. The release was fine before, so nothing about it is decided.
#[test]
fn while_the_plain_new_app_has_trouble_too_nobody_loses_a_go() {
    for (name, fails) in NEW_APP_FAILS {
        let stage = Stage::new(&[steps(&[NOT_NOW], None)]);
        // So the look needs the new data too, and not only the invented school.
        stage.owner_also_reads();
        let program = before_the_versions(&stage);
        for _ in 0..2 * MOST_GOES {
            fails(&stage);
            waits(&program, name);
            let left = stage.fleet.faults.left() + stage.live.faults.left();
            assert_eq!(
                left + stage.checks.faults.left(),
                0,
                "{name}: nobody looked"
            );
            assert_eq!(stage.goes("steps"), 0, "{name}: it is given back");
            assert_eq!(stage.record().state, UpdateState::Migrated, "{name}");
        }
        *stage.new_app.lock().unwrap() = GOOD;
        stage.builds.plan(&id("steps"), 1, Makes::CarriedOver);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
        // It has cost no try.
        let orders = [1; 2 * MOST_GOES as usize + 1];
        assert_eq!(orders_of(&stage, "steps"), orders, "{name}");
    }
}

/// The platform fails for a moment and is fine when we look. That counts, and once is no harm.
#[test]
fn one_short_failure_leaves_nobody_behind() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = before_the_versions(&stage);
    // This one is the clean point of the version: the look comes after it.
    let faults = &stage.fleet.faults;
    faults.next(FleetCall::Publish, FleetFault::Lost);
    waits(&program, "a short failure");
    assert_eq!((stage.goes("steps"), program.looks()), (1, 1));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// A version can cause none of these. So nobody has to look, and there is no limit.
#[test]
fn what_is_ours_for_certain_costs_no_go() {
    let ways: [(&str, Fails); 2] = [
        ("the AI is busy", |stage| {
            stage.builds.plan(&id("steps"), 1, Makes::Ours);
        }),
        ("the ledger can't save the new version", |stage| {
            stage.trouble.after_a_build.store(true, Ordering::SeqCst);
        }),
    ];
    for (name, fails) in ways {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let program = before_the_versions(&stage);
        for _ in 0..2 * MOST_GOES {
            fails(&stage);
            waits(&program, name);
            assert_eq!(stage.goes("steps"), 0, "{name}");
        }
        assert_eq!(program.looks(), 0, "{name}");
        stage.builds.plan(&id("steps"), 1, Makes::CarriedOver);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
    }
}

/// The real `Rebuilder` builds `steps` again. Its old files can't be made any more, so the first try asks the AI, and
/// the answer is the change of before.
fn built_for_real(stage: &Stage) -> Arc<FakeRebuild> {
    let old = stage.version("steps").build.unwrap();
    stage.change_version("steps", |row| {
        let files = &mut row.build.as_mut().unwrap().files;
        *files.values_mut().next().unwrap() = Hash::of(b"other bytes");
    });
    let rebuild = Arc::<FakeRebuild>::default();
    let ports = Ports {
        fleet: stage.fleet.clone(),
        workspace: stage.platform.clone(),
        rebuild: rebuild.clone(),
    };
    *stage.real_builds.lock().unwrap() = Some(Arc::new(Rebuilder::new(ports)));
    answers(&rebuild, Ok(old.change));
    rebuild
}

fn answers(rebuild: &FakeRebuild, answer: Result<Change, FleetError>) {
    let answer = answer.map(|change| Rebuilt {
        change,
        made_by: MadeBy {
            model: "a-model".to_owned(),
            prompt_version: "wish-code-3".to_owned(),
        },
    });
    rebuild.answer(&id("steps"), 1, answer.map_err(RebuildError::Fleet));
}

/// Trouble for the real `Rebuilder`: on the stage, or in what `Rebuild` says.
type FailsForReal<'a> = &'a dyn Fn(&Stage, &FakeRebuild);

/// No code of a wish runs where these happen. The plain new app works a moment later, and all the same no go is used
/// up: three short failures of ours would leave a good version behind.
#[test]
fn short_trouble_of_ours_while_a_version_is_built_costs_no_go() {
    let no_ledger = || {
        let why = "a planned failure".to_owned();
        LedgerError::Failed { why }.into()
    };
    let ways: [(&str, FailsForReal<'_>); 3] = [
        ("the ledger fails before the question", &|_, rebuild| {
            answers(rebuild, Err(no_ledger()));
        }),
        ("no room to read the new main app", &|stage, _| {
            fleet(FleetCall::Workspace, FleetFault::Full)(stage);
        }),
        ("no room for the new clean point", &|stage, _| {
            fleet(FleetCall::Publish, FleetFault::Full)(stage);
        }),
    ];
    for (name, fails) in ways {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let change = stage.version("steps").build.unwrap().change;
        let rebuild = built_for_real(&stage);
        let program = before_the_versions(&stage);
        for _ in 0..2 * MOST_GOES {
            fails(&stage, &rebuild);
            waits(&program, name);
            assert_eq!(stage.fleet.faults.left(), 0, "{name}");
            assert_eq!(stage.goes("steps"), 0, "{name}");
        }
        assert_eq!(program.looks(), 0, "{name}: nobody has to look");
        answers(&rebuild, Ok(change));
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
    }
}

/// The version keeps our database busy when it is visited, or its machine is gone before anybody knows
/// its name. Everything works for the plain new app, so this uses up its rounds.
#[test]
fn trouble_that_only_the_version_has_uses_up_its_rounds() {
    let ways: [(&str, Fails); 5] = [
        ("check", |stage| {
            stage.checks.faults.next((), our_failure());
        }),
        ("comparison", |stage| {
            stage.four_way.faults.next((), our_failure());
        }),
        ("records", |stage| {
            stage.trouble.records.store(1, Ordering::SeqCst);
        }),
        ("no world", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::Lost);
        }),
        // It is still there, and the look needs its room.
        ("a world that nobody heard of", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::LostButDone);
        }),
    ];
    for (name, fails) in ways {
        let good = a_wish("zoe", &["pupil-2"], &[GOOD], None);
        let stage = Stage::new(&[steps(&[GOOD], Some(Safe)), good]);
        let program = before_the_versions(&stage);
        until_a_candidate(&stage, &program);
        for round in 1..=MOST_ROUNDS {
            fails(&stage);
            waits(&program, name);
            assert_eq!(stage.rounds("steps"), round, "{name}");
        }
        assert_eq!(program.looks(), usize::from(MOST_ROUNDS), "{name}");
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, old", "{name}");
        assert_eq!(stage.uses("pupil-2"), "zoe, new", "{name}");
        assert_eq!(orders_of(&stage, "steps"), [1], "{name}: it costs no try");
    }
}

/// The names of the people are asked before anybody opens a page. The look at the new app doesn't ask for them, so it
/// would find nothing, and every version would be left behind.
#[test]
fn a_school_that_cannot_be_read_uses_up_no_round() {
    let good = a_wish("zoe", &["pupil-2"], &[GOOD], None);
    let stage = Stage::new(&[steps(&[GOOD], Some(Safe)), good]);
    let program = before_the_versions(&stage);
    until_a_candidate(&stage, &program);
    for _ in 0..=MOST_ROUNDS {
        let why = "planned".to_owned();
        let not_begun = CheckError::NotBegun(StoreError::Damaged { why });
        stage.four_way.faults.next((), not_begun);
        waits(&program, "nobody knows who is in the school");
        assert_eq!(stage.rounds("steps"), 0);
    }
    assert_eq!(program.looks(), 0);
    program.goes_on_after_each_pause();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "zoe, new");
}

/// The old version does the same in its own test. After the last round nobody may use it.
#[test]
fn an_old_version_that_only_makes_trouble_counts_as_unsafe() {
    let stage = Stage::new(&[steps(&[BROKEN; 3], None)]);
    stage.old_with_new.answers(&id("steps"), Err(our_failure()));
    let program = stage.program();
    stage.begins(&program);
    let pauses = program.goes_on_after_each_pause();
    assert_eq!(pauses, usize::from(MOST_ROUNDS));
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    assert!(stage.version("steps").cannot_start);
}

/// Between two goes, nothing of the look is left: an update that is stopped there clears up everything.
#[test]
fn the_owner_can_stop_it_between_two_goes() {
    let stage = Stage::new(&[steps(&[NOT_NOW], None)]);
    let program = before_the_versions(&stage);
    waits(&program, "the first go");
    assert_eq!(program.looks(), 1);
    assert_eq!(stage.worlds(), 0);
    assert_eq!(run(program.updates.stop("another day")), Ok(()));
    let why = "another day".to_owned();
    assert_eq!(program.ends(), How::Stopped { why });
    assert!(!stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// Nobody but the test worlds sees anything of the look, and nothing of it stays.
#[test]
fn nobody_notices_the_look() {
    let stage = Stage::new(&[steps(&[NOT_NOW], Some(Safe))]);
    let program = before_the_versions(&stage);
    let before = program.places.calls().len();
    let points = || run(Points::list(&*stage.platform, &Which::AllOurs)).unwrap();
    let points_before = points();
    waits(&program, "the first go");
    assert_eq!(points(), points_before);
    let calls = program.places.calls().split_off(before);
    assert!(calls.contains(&"publish".to_owned()), "{calls:?}");
    for call in ["hold pages", "hold saves", "capture", "go_back", "lease"] {
        assert!(!calls.contains(&call.to_owned()), "{call} in {calls:?}");
    }
    assert!(stage.saves("pupil-1", "steps", "meanwhile"));
    assert_eq!(stage.live_release().as_str(), crate::stage::OLD);
}
