//! People try the shared version and say yes or no to it. Only `Joins` is under test: the version is made shared
//! past `Shares`, so that these tests need nothing else that isn't built.

use crate::outside::{Paper, Trouble};
use crate::stage::{Going, OWNER, Stage, WISHES, hash};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use yours_core::access::CopyRecords;
use yours_core::choice::Address;
use yours_core::formats::class_app_v1::{Read, Write};
use yours_core::ids::{Epoch, MachineId, VersionId};
use yours_core::machine::Purpose;
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::sharing::{NamedWish, SharedWish};
use yours_core::version::{Approval, Sharing};
use yours_sharing::joining::{NotOffered, Offer, Records};
use yours_sharing::joins::{Joins, LONGEST_TRIAL, Problem, Stands, Trying};
use yours_testkit::build::{Visitor, built, extra, family, file, person, put, step, version, wish};
use yours_testkit::fleet::private;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;
use yours_testkit::run;

/// Ben. His wish `plan` was named as alike with `steps`, which was picked.
const BEN: &str = "pupil-2";
const CLEO: &str = "pupil-3";

/// `steps` is shared, and everybody still uses their own version. All three keep ticks.
fn shared() -> Stage {
    let stage = Stage::new();
    let mut wishes = Vec::new();
    for (id, author) in WISHES {
        stage.change(id, |row| {
            let build = row.build.as_mut().unwrap();
            let mut check = serde_json::to_value(&build.check).unwrap();
            check["names"]["records"] = json!([{
                "name": "tick", "key_pattern": "step-{n}", "meaning": "A step is done.",
                "example": true,
            }]);
            build.check = serde_json::from_value(check).unwrap();
        });
        wishes.push(NamedWish {
            version: version(id),
            family: family(id),
            build: hash(id),
            author: person(author),
        });
    }
    let shared = SharedWish {
        family: family("steps"),
        wishes,
        joined: BTreeSet::new(),
        factory: None,
        open: None,
    };
    run(stage.ledger.add_shared_wish(&shared)).unwrap();
    is_approved(&stage, "steps");
    stage
}

fn is_approved(stage: &Stage, id: &str) {
    stage.change(id, |row| row.sharing = Sharing::Shared);
    let approval = Approval {
        build: hash(id),
        by: person(OWNER),
        at: stage.clock.now(),
        taken_back: None,
    };
    run(stage.ledger.approve(&approval)).unwrap();
}

/// The owner takes the approval back. The rest of it doesn't matter here.
fn is_taken_back(stage: &Stage) {
    run(stage.ledger.take_back(&hash("steps"), stage.clock.now())).unwrap();
}

fn joins(stage: &Stage) -> Joins {
    stage.joins(&Arc::default(), &Arc::default())
}

fn steps() -> VersionId {
    version("steps")
}

fn start(stage: &Stage, name: &str) -> Trying {
    run(joins(stage).start(&person(name), &steps())).unwrap()
}

fn yes(stage: &Stage, name: &str, epoch: Epoch) -> Result<Stands, Problem> {
    run(joins(stage).yes(&person(name), &steps(), epoch))
}

fn no(stage: &Stage, name: &str, epoch: Epoch) -> Result<Stands, Problem> {
    run(joins(stage).no(&person(name), &steps(), epoch))
}

fn has_joined(stage: &Stage, name: &str) -> bool {
    let is_there = *stage.access(name).version() == wish("steps");
    let is_known = stage.wish("steps").unwrap().joined.contains(&person(name));
    assert_eq!(is_there, is_known, "{name}: the row, and the ledger");
    is_there
}

/// A page of this version that Ben has open.
fn page(stage: &Stage, id: &str, epoch: Epoch) -> Visitor {
    let page = Visitor::new(BEN).on(id, id, epoch);
    page.at(stage.clock.now())
}

fn saves(stage: &Stage, page: &Visitor, form: &str, write: &Write) {
    let page = page.clone().sends(form);
    let from = page.arrive();
    let saved = stage.live.save(&from, step(1), write, page.now);
    run(saved).unwrap();
}

/// Is this record of `steps` there for this page?
fn sees(stage: &Stage, page: &Visitor, key: &str) -> bool {
    let read = Read::Extra(extra("steps", key));
    let answer = run(stage.live.read(&page.arrive(), &read, page.now));
    answer.unwrap()["found"].as_bool().unwrap()
}

/// Is this record of Ben accepted?
fn has(stage: &Stage, of: &str, key: &str) -> bool {
    let (ben, key) = (person(BEN), extra(of, key));
    let found = stage.live.record(&World::Live, &ben, &key);
    run(found).unwrap().is_some()
}

fn machines(stage: &Stage) -> BTreeSet<MachineId> {
    let all = WISHES.map(|(_, who)| stage.machine_of(Address::App, who).id);
    all.into()
}

#[test]
fn three_people_come_to_one_machine() {
    let stage = shared();
    assert_eq!(machines(&stage).len(), 3, "Ana has the shared one already");
    for name in [BEN, CLEO] {
        let trying = start(&stage, name);
        // Nobody tries something in the machine of everybody.
        let fork = stage.machine_of(Address::Try, name);
        let own = private(&steps(), &person(name), trying.epoch);
        assert_eq!(fork.purpose, Purpose::App(own));
        assert_eq!(yes(&stage, name, trying.epoch), Ok(Stands::Joined));
        assert!(has_joined(&stage, name));
    }
    let one = machines(&stage);
    assert_eq!(one.len(), 1);
    let id = version("steps");
    let machine = stage.machine_of(Address::App, BEN);
    assert_eq!(
        machine.purpose,
        Purpose::App(Serves::Shared { version: id })
    );

    // They keep the version, each in a fork of their own.
    is_taken_back(&stage);
    let forks = machines(&stage);
    assert_eq!(forks.len(), 3);
    assert!(forks.is_disjoint(&one));
}

#[test]
fn what_one_of_them_builds_on_top_is_only_theirs() {
    let stage = shared();
    for name in [BEN, CLEO] {
        let epoch = start(&stage, name).epoch;
        yes(&stage, name, epoch).unwrap();
    }
    let parent = stage.row("steps").build.unwrap().clean_point;
    let new = NewBuild {
        version: version("layer"),
        parent,
        files: vec![file("pages/layer.php", "layer")],
    };
    let mut layer = built("layer");
    layer.build.as_mut().unwrap().clean_point = run(stage.fleet.publish(&new)).unwrap();
    layer.parent = wish("steps");
    layer.author = person(BEN);
    run(stage.ledger.save_version(&layer)).unwrap();
    stage.uses(BEN, "layer");

    let bens = stage.machine_of(Address::App, BEN);
    let row = stage.access(BEN);
    let own = private(&version("layer"), &person(BEN), row.epoch());
    assert_eq!(bens.purpose, Purpose::App(own));
    let others = ["pupil-1", CLEO].map(|who| stage.machine_of(Address::App, who).id);
    assert_eq!(others[0], others[1]);
    assert_ne!(others[0], bens.id);
    // He has said yes to it already, so there is nothing to try.
    assert_eq!(run(joins(&stage).offers(&person(BEN))), Ok(vec![]));
}

#[test]
fn the_ticks_come_along_and_the_old_ones_stay() {
    let stage = shared();
    let at_home = page(&stage, "plan", stage.access(BEN).epoch());
    saves(&stage, &at_home, "1", &put("plan", "step-1", json!(true)));
    let trying = start(&stage, BEN);
    let copies = CopyRecords {
        from: family("plan"),
        to: family("steps"),
    };
    assert_eq!(trying.records, Records::ComeAlong(copies));
    let trial = page(&stage, "steps", trying.epoch);
    assert!(sees(&stage, &trial, "step-1"));
    saves(&stage, &trial, "2", &put("steps", "step-2", json!(true)));
    // Meanwhile he ticks one more at home.
    saves(&stage, &at_home, "3", &put("plan", "step-3", json!(true)));
    assert!(!has(&stage, "steps", "step-1"), "nothing counts yet");

    yes(&stage, BEN, trying.epoch).unwrap();
    for key in ["step-1", "step-2", "step-3"] {
        assert!(has(&stage, "steps", key), "{key}");
    }
    // He goes back, and all is as he left it.
    stage.uses(BEN, "plan");
    let expected = [("step-1", true), ("step-2", false), ("step-3", true)];
    for (key, there) in expected {
        assert_eq!(has(&stage, "plan", key), there, "{key}");
    }
}

/// The page can only say so if the program says so, before the yes and also after a restart.
#[test]
fn whoever_starts_empty_is_told_before() {
    let stage = shared();
    let at_home = page(&stage, "plan", stage.access(BEN).epoch());
    saves(&stage, &at_home, "1", &put("plan", "step-1", json!(true)));
    stage.change("plan", |row| {
        let build = row.build.as_mut().unwrap();
        let check = serde_json::to_string(&build.check).unwrap();
        let check = check.replace("step-{n}", "task-{n}");
        build.check = serde_json::from_str(&check).unwrap();
    });
    let offers = run(joins(&stage).offers(&person(BEN))).unwrap();
    assert_eq!(offers[0].records, Records::StayBehind);
    let trying = start(&stage, BEN);
    assert_eq!(trying.records, Records::StayBehind);
    let trial = page(&stage, "steps", trying.epoch);
    assert!(!sees(&stage, &trial, "step-1"));
    assert_eq!(
        run(joins(&stage).trying(&person(BEN))),
        Ok(Some(trying.clone()))
    );
    yes(&stage, BEN, trying.epoch).unwrap();
    assert!(!has(&stage, "steps", "step-1"));
    assert!(has(&stage, "plan", "step-1"));
}

#[test]
fn a_no_leaves_everything_as_it_was() {
    let stage = shared();
    let before = stage.access(BEN);
    let trying = start(&stage, BEN);
    assert_eq!(stage.access(BEN).version(), before.version());
    let trial = page(&stage, "steps", trying.epoch);
    saves(&stage, &trial, "1", &put("steps", "step-1", json!(true)));
    for _click in 0..2 {
        assert_eq!(no(&stage, BEN, trying.epoch), Ok(Stands::Ended));
    }
    let after = stage.access(BEN);
    assert_eq!(
        (after.version(), after.stored_trial()),
        (before.version(), None)
    );
    assert!(!has(&stage, "steps", "step-1"));
    assert!(!has_joined(&stage, BEN));
    // A yes that comes too late counts as none, and he can try it again.
    assert_eq!(yes(&stage, BEN, trying.epoch), Ok(Stands::Ended));
    assert!(!has_joined(&stage, BEN));
    assert!(start(&stage, BEN).epoch > trying.epoch);
}

#[test]
fn a_second_click_changes_nothing() {
    let stage = shared();
    let first = start(&stage, BEN);
    let until = stage.clock.now().plus(LONGEST_TRIAL);
    assert_eq!((first.version.clone(), first.until), (steps(), until));
    let trial = page(&stage, "steps", first.epoch);
    saves(&stage, &trial, "1", &put("steps", "step-1", json!(true)));
    stage.clock.pass(60);
    assert_eq!(start(&stage, BEN), first);
    assert!(sees(&stage, &trial, "step-1"), "his tick is still there");
    for _click in 0..2 {
        assert_eq!(yes(&stage, BEN, first.epoch), Ok(Stands::Joined));
    }
    // The first answer counts.
    assert_eq!(no(&stage, BEN, first.epoch), Ok(Stands::Joined));
    assert!(has_joined(&stage, BEN));
    let again = run(joins(&stage).start(&person(BEN), &steps()));
    assert_eq!(again, Err(NotOffered::SaidYes.into()));
}

#[test]
fn an_old_page_does_not_answer_a_later_trial() {
    let stage = shared();
    let old = start(&stage, BEN).epoch;
    no(&stage, BEN, old).unwrap();
    let new = start(&stage, BEN);
    assert_eq!(yes(&stage, BEN, old), Ok(Stands::Ended));
    assert_eq!(no(&stage, BEN, old), Ok(Stands::Ended));
    assert_eq!(run(joins(&stage).trying(&person(BEN))), Ok(Some(new)));
    assert!(!has_joined(&stage, BEN));
}

#[test]
fn when_the_time_is_up_a_yes_counts_as_none() {
    let stage = shared();
    let trying = start(&stage, BEN);
    stage.clock.pass(LONGEST_TRIAL);
    assert_eq!(run(joins(&stage).trying(&person(BEN))), Ok(None));
    assert_eq!(yes(&stage, BEN, trying.epoch), Ok(Stands::Ended));
    assert!(!has_joined(&stage, BEN));
}

/// Two parts of the program let people try something.
#[test]
fn a_trial_of_an_own_wish_goes_on() {
    let stage = shared();
    let start = AccessChange::StartTrial {
        version: version("another"),
        until: stage.clock.now().plus(60),
        copies: None,
    };
    let (ben, now) = (person(BEN), stage.clock.now());
    let row = stage.live.change_access(&World::Live, &ben, &start, now);
    let row = run(row).unwrap();
    let refused = run(joins(&stage).start(&ben, &steps()));
    assert_eq!(refused, Err(Problem::OtherTrial));
    // It is none of a shared version, so it is no business of this part.
    assert_eq!(run(joins(&stage).trying(&ben)), Ok(None));
    assert_eq!(stage.access(BEN), row);
}

#[test]
fn only_what_is_offered_can_be_tried() {
    let stage = shared();
    let offers = |name: &str| run(joins(&stage).offers(&person(name))).unwrap();
    let copies = CopyRecords {
        from: family("plan"),
        to: family("steps"),
    };
    let bens = Offer {
        version: steps(),
        records: Records::ComeAlong(copies),
    };
    assert_eq!(offers(BEN), [bens]);
    assert_eq!(offers("pupil-1"), [], "it is her own");
    assert_eq!(offers(OWNER), [], "no wish of theirs was named");

    let refused = |name: &str, id: &str, problem: Problem| {
        let row = stage.access(name);
        let answer = run(joins(&stage).start(&person(name), &version(id)));
        assert_eq!(answer, Err(problem), "{name} tries {id}");
        assert_eq!(stage.access(name), row);
    };
    refused(OWNER, "steps", NotOffered::NotForThem.into());
    refused("pupil-1", "steps", NotOffered::SaidYes.into());
    refused(BEN, "nobodys", Problem::NoSuchVersion);
    // It is not on its way to anybody.
    refused(BEN, "list", Problem::NoSuchVersion);
    // An update made another build, and the page is old.
    let mut newer = stage.row("steps");
    newer.id = version("steps-2");
    newer.build.as_mut().unwrap().hash = hash("steps-2");
    run(stage.ledger.save_version(&newer)).unwrap();
    is_approved(&stage, "steps-2");
    refused(BEN, "steps", NotOffered::NotShared.into());
    let offers = run(joins(&stage).offers(&person(BEN))).unwrap();
    assert_eq!(offers[0].version, version("steps-2"));
}

#[test]
fn what_is_taken_back_during_a_trial_cannot_be_joined() {
    let stage = shared();
    let trying = start(&stage, BEN);
    is_taken_back(&stage);
    let refused = yes(&stage, BEN, trying.epoch);
    assert_eq!(refused, Err(NotOffered::NotShared.into()));
    assert!(!has_joined(&stage, BEN));
    assert!(stage.access(BEN).stored_trial().is_some());
    assert_eq!(no(&stage, BEN, trying.epoch), Ok(Stands::Ended));
    assert_eq!(stage.access(BEN).stored_trial(), None);
}

/// The approval ends just before each call of a start.
#[test]
fn nobody_is_left_in_a_trial_that_was_taken_back_meanwhile() {
    let (mut refused, mut begun) = (0, 0);
    for number in 1.. {
        let stage = Arc::new(shared());
        let there = stage.clone();
        let paper = Arc::new(Paper::before(number, move || is_taken_back(&there)));
        let places = Arc::new(Places::default());
        let answer = run(stage.joins(&places, &paper).start(&person(BEN), &steps()));
        if !paper.has_acted() {
            break;
        }
        let calls = places.calls();
        let start = calls.iter().position(|name| name == "change_access");
        let is_before = start.is_none_or(|start| number <= start + 1);
        let trial = stage.access(BEN).stored_trial().cloned();
        match answer {
            Ok(trying) => {
                assert!(!is_before, "before call {number} of {calls:?}");
                assert_eq!(trial.map(|trial| trial.epoch), Some(trying.epoch));
                begun += 1;
            }
            Err(problem) => {
                assert_eq!(problem, NotOffered::NotShared.into());
                assert_eq!(trial, None, "before call {number} of {calls:?}");
                refused += usize::from(!is_before);
            }
        }
    }
    assert!(refused > 0, "no start has looked again: {begun}");
}

#[test]
fn while_the_gate_is_closed_nobody_begins_or_joins() {
    let stage = shared();
    let closed = Err(NotOffered::Updating.into());
    run(stage.live.close_gate(&World::Live)).unwrap();
    let begun = run(joins(&stage).start(&person(BEN), &steps()));
    assert_eq!(begun.map(|_| ()), Err(NotOffered::Updating.into()));
    run(stage.live.open_gate(&World::Live)).unwrap();
    let trying = start(&stage, BEN);
    run(stage.live.close_gate(&World::Live)).unwrap();
    assert_eq!(yes(&stage, BEN, trying.epoch), closed);
    assert_eq!(no(&stage, BEN, trying.epoch), closed);
    run(stage.live.open_gate(&World::Live)).unwrap();
    assert_eq!(yes(&stage, BEN, trying.epoch), Ok(Stands::Joined));
}

#[test]
fn with_too_many_records_the_trial_goes_on() {
    let stage = shared();
    let trying = start(&stage, BEN);
    let trial = page(&stage, "steps", trying.epoch);
    saves(&stage, &trial, "1", &put("steps", "step-0", json!(true)));
    let at_home = page(&stage, "plan", stage.access(BEN).epoch());
    for number in 1..=1000 {
        let key = format!("step-{number}");
        saves(&stage, &at_home, &key, &put("plan", &key, json!(true)));
    }
    let refused = yes(&stage, BEN, trying.epoch);
    assert_eq!(refused, Err(Problem::TooManyRecords));
    assert!(!has_joined(&stage, BEN));
    let delete = Write::DeleteExtra(extra("steps", "step-0"));
    saves(&stage, &trial, "2", &delete);
    assert_eq!(yes(&stage, BEN, trying.epoch), Ok(Stands::Joined));
}

/// The person clicks again until they hear something else than "later".
fn until_told(click: impl Fn() -> Result<Stands, Problem>) -> Stands {
    for _ in 0..4 {
        match click() {
            Ok(stands) => return stands,
            Err(Problem::Later { .. }) => {}
            Err(problem) => panic!("{problem:?}"),
        }
    }
    panic!("it never gets better");
}

/// The database gives no answer, whether the change happened or not, or is still on its way.
#[test]
fn a_lost_answer_is_found_out() {
    const LOST: [LiveFault; 4] = [
        LiveFault::Fails,
        LiveFault::Lost,
        LiveFault::LostButDone,
        LiveFault::Late,
    ];
    for fault in LOST {
        let stage = shared();
        stage.live.faults.next(LiveCall::ChangeAccess, fault);
        let begun = run(joins(&stage).start(&person(BEN), &steps()));
        if let Err(problem) = &begun {
            assert!(matches!(problem, Problem::Later { .. }), "{problem:?}");
        }
        let trying = start(&stage, BEN);
        let told = run(joins(&stage).trying(&person(BEN)));
        assert_eq!(told, Ok(Some(trying.clone())), "{fault:?}");

        stage.live.faults.next(LiveCall::ChangeAccess, fault);
        let stands = until_told(|| yes(&stage, BEN, trying.epoch));
        assert_eq!(stands, Stands::Joined, "{fault:?}");
        assert!(has_joined(&stage, BEN));

        let stage = shared();
        let trying = start(&stage, BEN);
        stage.live.faults.next(LiveCall::ChangeAccess, fault);
        let stands = until_told(|| no(&stage, BEN, trying.epoch));
        assert_eq!(stands, Stands::Ended, "{fault:?}");
        assert_eq!(stage.access(BEN).stored_trial(), None);
    }
}

/// `Joined` is only said when the ledger has it. The program can end at any place, and the ledger can fail.
#[test]
fn a_yes_is_all_there_or_can_be_said_again() {
    let mut joined_before = 0;
    let mut says_yes = |places: Places, trouble: Option<Trouble>| {
        let stage = shared();
        let epoch = start(&stage, BEN).epoch;
        let paper = Arc::new(Paper::with(trouble));
        let places = Arc::new(places);
        let joins = stage.joins(&places, &paper);
        let (ben, steps) = (person(BEN), steps());
        let told = Going::new(joins.yes(&ben, &steps, epoch)).go_on();
        if let Some(Ok(stands)) = told {
            assert_eq!(stands, Stands::Joined);
            assert!(has_joined(&stage, BEN), "told so too early");
        } else if *stage.access(BEN).version() == AppVersion::Wish(steps) {
            joined_before += 1;
        }
        let stands = until_told(|| yes(&stage, BEN, epoch));
        assert_eq!(stands, Stands::Joined);
        assert!(has_joined(&stage, BEN));
        (places, paper)
    };
    for place in 1.. {
        let (places, _) = says_yes(Places::ending_at(place), None);
        if places.passed() < place {
            break;
        }
    }
    for is_done in [false, true] {
        for at in 1.. {
            let trouble = Some(Trouble { at, is_done });
            let (_, paper) = says_yes(Places::default(), trouble);
            if paper.calls.load(Ordering::Relaxed) < at {
                break;
            }
        }
    }
    assert!(joined_before > 0, "no end between the row and the ledger");
}

/// We can't say that it is shared, so nobody begins. We can't say whose trial it is, so nobody hears "none".
#[test]
fn without_the_facts_nothing_begins() {
    let stage = shared();
    stage.live.faults.next(LiveCall::Access, LiveFault::Fails);
    let answer = run(joins(&stage).start(&person(BEN), &steps()));
    assert!(matches!(answer, Err(Problem::Later { .. })), "{answer:?}");
    assert_eq!(stage.access(BEN).stored_trial(), None);

    for at in 1.. {
        let trouble = Some(Trouble { at, is_done: false });
        let paper = |trouble| Arc::new(Paper::with(trouble));
        let first = paper(trouble);
        let answer = run(stage.joins(&Arc::default(), &first).offers(&person(BEN)));
        if first.calls.load(Ordering::Relaxed) < at {
            assert!(answer.is_ok());
            break;
        }
        assert!(matches!(answer, Err(Problem::Later { .. })), "{answer:?}");
    }
}
