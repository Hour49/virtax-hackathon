//! The decisions that several packages share, one case for each line of the specs.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use yours_core::access::{
    AccessError, Arrival, Arrived, PersonAccess, Refusal, Trial, Wishes, check_arrival,
};
use yours_core::choice::{Address, Destination, NoTrial, Notice, VersionFacts, Wanted, wanted};
use yours_core::formats::class_app_v1::{ExtraRef, ExtraValue, NewSubmission, Read, Write};
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::{
    ActionId, DiskId, Epoch, ExtraKey, FamilyId, Hash, MachineId, NetworkId, OperationId, PersonId,
    PointId, ReleaseId, RequestId, SaveStep, VersionId,
};
use yours_core::lease::{GivenBack, Lease};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::platform::Room;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::Text;
use yours_core::time::{TextTime, Time};

fn person(name: &str) -> PersonId {
    PersonId::new(name).unwrap()
}
fn version(name: &str) -> VersionId {
    VersionId::new(name).unwrap()
}
fn wish(name: &str) -> AppVersion {
    AppVersion::Wish(version(name))
}
fn main_app(name: &str) -> Serves {
    let release = release(name);
    Serves::Everyone { release }
}
fn family(name: &str) -> FamilyId {
    FamilyId::new(name).unwrap()
}
fn release(name: &str) -> ReleaseId {
    ReleaseId::new(name).unwrap()
}
fn epoch(number: u64) -> Epoch {
    Epoch::new(number).unwrap()
}
fn at(seconds: u64) -> Time {
    Time::from_seconds(seconds).unwrap()
}

/// Ana uses `steps` with epoch 2 in her own fork, and it is second 100.
struct Case {
    machine: Option<MachineRecord>,
    pass: PassFor,
    signed: bool,
    issued: u64,
    now: u64,
    page_is_open: bool,
    access: PersonAccess,
    live: ReleaseId,
}

fn good() -> Case {
    Case {
        machine: Some(MachineRecord {
            id: MachineId::new("vm-1").unwrap(),
            world: World::Live,
            purpose: Purpose::App(Serves::Private {
                version: version("steps"),
                person: person("ana"),
                epoch: epoch(2),
            }),
            state: MachineState::Running,
            operation: OperationId::new("op-1").unwrap(),
            disk: DiskId::new("disk-1").unwrap(),
            network: NetworkId::new("net-1").unwrap(),
            last_used: at(90),
            sleeps: 0,
        }),
        pass: PassFor {
            person: person("ana"),
            app_version: wish("steps"),
            epoch: epoch(2),
            release: release("r1"),
            machine: MachineId::new("vm-1").unwrap(),
            action: ActionId(Hash::new("a".repeat(64)).unwrap()),
            request: RequestId::new("request-1").unwrap(),
        },
        signed: true,
        issued: 100,
        now: 100,
        page_is_open: true,
        access: PersonAccess::new_person().move_to(wish("steps")).unwrap(),
        live: release("r1"),
    }
}

impl Case {
    fn arrive(&self) -> Result<Arrived, Refusal> {
        let pass = Pass::new(self.pass.clone(), at(self.issued));
        let wishes = Wishes {
            own: Some(family("steps-family")),
            inherited: vec![family("parent-family")],
        };
        let arrival = Arrival {
            machine: self.machine.as_ref(),
            pass: self.signed.then_some(&pass),
            page_is_open: self.page_is_open,
            wishes: &wishes,
        };
        check_arrival(arrival, at(self.now))
    }

    fn decide(&self) -> Result<(), Refusal> {
        self.arrive()?
            .admit(&self.access, &self.live, at(self.now))
            .map(|_| ())
    }

    fn machine(&mut self) -> &mut MachineRecord {
        self.machine.as_mut().unwrap()
    }
}

/// Each case breaks one thing only, so it passes if that line of the decision is removed.
#[test]
fn every_line_of_the_access_decision_refuses_by_itself() {
    type Break = fn(&mut Case);
    let cases: [(Refusal, Break); 17] = [
        (Refusal::MachineUnknown, |c| c.machine = None),
        (Refusal::MachineServesNobody, |c| {
            c.machine().purpose = Purpose::Database
        }),
        (Refusal::MachineServesNobody, |c| {
            c.machine().purpose = Purpose::Workspace {
                from: PointId::new("point-1").unwrap(),
            };
        }),
        (Refusal::MachineNotRunning, |c| {
            c.machine().state = MachineState::Retiring
        }),
        (Refusal::MachineNotRunning, |c| {
            c.machine().state = MachineState::Unknown
        }),
        (Refusal::PassInvalid, |c| c.signed = false),
        (Refusal::PassExpired, |c| c.now = 160),
        (Refusal::PassExpired, |c| c.issued = 101),
        (Refusal::PageEnded, |c| c.page_is_open = false),
        (Refusal::OtherMachine, |c| {
            c.pass.machine = MachineId::new("vm-2").unwrap()
        }),
        (Refusal::OtherVersion, |c| {
            c.machine().purpose = Purpose::App(Serves::Shared {
                version: version("other"),
            });
        }),
        (Refusal::OtherPerson, |c| {
            let Purpose::App(Serves::Private { person: owner, .. }) = &mut c.machine().purpose
            else {
                panic!("a private fork")
            };
            *owner = person("bob");
        }),
        (Refusal::OldFork, |c| {
            let Purpose::App(Serves::Private { epoch: old, .. }) = &mut c.machine().purpose else {
                panic!("a private fork")
            };
            *old = epoch(1);
        }),
        (Refusal::OldRelease, |c| c.live = release("r2")),
        (Refusal::NotCurrent, |c| {
            c.access = c.access.move_to(wish("steps")).unwrap()
        }),
        (Refusal::NotCurrent, |c| {
            c.access = PersonAccess::new_person()
        }),
        (Refusal::NotCurrent, |c| {
            // The epoch fits, and the version does not.
            c.access = PersonAccess::new_person().move_to(wish("other")).unwrap();
        }),
    ];
    assert_eq!(good().decide(), Ok(()));
    for (reason, break_it) in cases {
        let mut case = good();
        break_it(&mut case);
        assert_eq!(case.decide(), Err(reason));
    }
}

#[test]
fn the_first_line_that_fails_gives_the_reason() {
    let mut case = good();
    case.live = release("r2");
    case.pass.machine = MachineId::new("vm-2").unwrap();
    case.signed = false;
    assert_eq!(case.decide(), Err(Refusal::PassInvalid));
    case.signed = true;
    assert_eq!(case.decide(), Err(Refusal::OtherMachine));
    assert!(Refusal::PassInvalid < Refusal::OtherMachine);
}

#[test]
fn a_person_on_a_version_may_still_use_the_main_app() {
    let mut case = good();
    case.machine().purpose = Purpose::App(main_app("r1"));
    case.pass.app_version = AppVersion::Main;
    assert_eq!(case.decide(), Ok(()));
    case.pass.epoch = epoch(1);
    assert_eq!(case.decide(), Err(Refusal::NotCurrent));
}

/// After a switch, the machine of the old main app may still run. It gets no data with a pass of the
/// new release, and the new machine gets none with an old pass.
#[test]
fn a_main_machine_serves_its_own_release_only() {
    for (machine, pass, live, answer) in [
        ("r1", "r1", "r1", Ok(())),
        ("r1", "r2", "r2", Err(Refusal::OtherRelease)),
        ("r2", "r1", "r2", Err(Refusal::OtherRelease)),
        ("r1", "r1", "r2", Err(Refusal::OldRelease)),
        ("r2", "r2", "r2", Ok(())),
    ] {
        let mut case = good();
        case.machine().purpose = Purpose::App(main_app(machine));
        case.pass.app_version = AppVersion::Main;
        case.pass.release = release(pass);
        case.live = release(live);
        assert_eq!(case.decide(), answer, "{machine}, {pass}, {live}");
    }
}

/// Ana tries `new` in its own fork until second 200.
fn trial() -> Case {
    let mut case = good();
    case.access = case
        .access
        .start_trial(version("new"), None, at(200), at(100))
        .unwrap();
    case.pass.app_version = wish("new");
    case.pass.epoch = epoch(3);
    case.machine().purpose = Purpose::App(Serves::Private {
        version: version("new"),
        person: person("ana"),
        epoch: epoch(3),
    });
    case
}

#[test]
fn a_trial_works_until_its_time_is_up() {
    let mut case = trial();
    assert_eq!(case.decide(), Ok(()));
    (case.issued, case.now) = (199, 199);
    assert_eq!(case.decide(), Ok(()));
    (case.issued, case.now) = (200, 200);
    assert_eq!(case.decide(), Err(Refusal::NotCurrent));
}

#[test]
fn a_pass_of_an_old_trial_does_not_fit_a_new_trial_of_the_same_version() {
    let mut case = trial();
    case.access = case
        .access
        .start_trial(version("new"), None, at(200), at(100))
        .unwrap();
    assert_eq!(case.decide(), Err(Refusal::NotCurrent));
}

#[test]
fn a_trial_saves_only_the_records_of_its_own_wish() {
    let extra = |name: &str| ExtraRef {
        family: family(name),
        key: ExtraKey::new("step-1").unwrap(),
    };
    let put = |name| Write::PutExtra(extra(name), ExtraValue::try_from(true_json()).unwrap());
    let work = Write::CreateSubmission(NewSubmission {
        assignment: 5.try_into().unwrap(),
        work: Text::new("done").unwrap(),
    });
    let cases = [
        (put("steps-family"), Ok(()), Ok(())),
        (put("parent-family"), Ok(()), Err(Refusal::TrialMayNotSave)),
        (
            put("strange-family"),
            Err(Refusal::OtherWish),
            Err(Refusal::OtherWish),
        ),
        (
            Write::DeleteExtra(extra("strange-family")),
            Err(Refusal::OtherWish),
            Err(Refusal::OtherWish),
        ),
        (work, Ok(()), Err(Refusal::TrialMayNotSave)),
    ];
    for (write, normal, in_trial) in cases {
        for (case, expected) in [(good(), normal), (trial(), in_trial)] {
            let arrived = case.arrive().unwrap();
            let admitted = arrived.admit(&case.access, &case.live, at(100)).unwrap();
            assert_eq!(admitted.may_write(&write), expected, "{write:?}");
        }
    }
    let case = trial();
    let arrived = case.arrive().unwrap();
    let admitted = arrived.admit(&case.access, &case.live, at(100)).unwrap();
    assert_eq!(
        admitted.may_read(&Read::Extra(extra("parent-family"))),
        Ok(())
    );
    assert_eq!(
        admitted.may_read(&Read::Extra(extra("strange-family"))),
        Err(Refusal::OtherWish)
    );
}

fn true_json() -> serde_json::Value {
    serde_json::json!({ "done": true })
}

#[test]
fn a_save_takes_person_and_action_from_the_pass() {
    let arrived = good().arrive().unwrap();
    let write = Write::DeleteExtra(ExtraRef {
        family: family("steps-family"),
        key: ExtraKey::new("a").unwrap(),
    });
    let save = arrived.save(SaveStep::try_from(3).unwrap(), write);
    assert_eq!(save.person, person("ana"));
    assert_eq!(save.action, good().pass.action);
}

#[test]
fn an_ended_trial_never_fits_a_later_one() {
    let start = PersonAccess::new_person();
    let first = start
        .start_trial(version("new"), None, at(200), at(100))
        .unwrap();
    assert_eq!(
        (first.version(), first.epoch()),
        (&AppVersion::Main, epoch(1))
    );
    let ended = first.end_trial(epoch(2)).unwrap();
    assert_eq!(ended.last_epoch(), epoch(2));
    let second = ended
        .start_trial(version("new"), None, at(300), at(100))
        .unwrap();
    assert_eq!(second.trial_at(at(100)).unwrap().epoch, epoch(3));
    assert_eq!(
        second.accept_trial(epoch(2), at(100)),
        Err(AccessError::NoSuchTrial)
    );
    assert_eq!(second.end_trial(epoch(2)), Err(AccessError::NoSuchTrial));
}

#[test]
fn yes_makes_the_trial_current_with_a_new_epoch() {
    let trial = PersonAccess::new_person()
        .start_trial(version("new"), None, at(200), at(100))
        .unwrap();
    let yes = trial.accept_trial(epoch(2), at(199)).unwrap();
    assert_eq!((yes.version(), yes.epoch()), (&wish("new"), epoch(3)));
    assert_eq!(yes.stored_trial(), None);
    assert_eq!(
        trial.accept_trial(epoch(2), at(200)),
        Err(AccessError::TrialOver)
    );
}

#[test]
fn a_running_trial_gives_way_only_to_one_of_the_same_version() {
    let start = |access: &PersonAccess, id: &str, now: u64| {
        access.start_trial(version(id), None, at(now + 100), at(now))
    };
    let first = start(&PersonAccess::new_person(), "new", 100).unwrap();
    assert_eq!(start(&first, "other", 199), Err(AccessError::OtherTrial));
    let again = start(&first, "new", 199).unwrap();
    assert_eq!(again.stored_trial().unwrap().epoch, epoch(3));
    let after = start(&first, "other", 200).unwrap();
    assert_eq!(after.stored_trial().unwrap().version, version("other"));
}

#[test]
fn a_row_that_does_not_fit_together_is_not_read() {
    let row = |current, tried: Option<u64>, last| {
        let trial = tried.map(|number| Trial {
            version: version("new"),
            epoch: epoch(number),
            until: at(200),
            copies: None,
        });
        PersonAccess::from_row(AppVersion::Main, epoch(current), trial, epoch(last)).is_ok()
    };
    assert!(row(1, None, 1));
    assert!(row(1, Some(2), 2));
    assert!(row(5, Some(2), 5));
    assert!(!row(2, None, 1), "the current epoch is over the last one");
    assert!(
        !row(1, Some(3), 2),
        "the trial's epoch is over the last one"
    );
    assert!(!row(2, Some(2), 2), "both have the same epoch");
}

fn ana_on(name: &str, number: u64) -> Serves {
    Serves::Private {
        version: version(name),
        person: person("ana"),
        epoch: epoch(number),
    }
}

/// Where Ana goes at second 100, if the ledger says this about the version.
fn go(address: Address, access: &PersonAccess, is_shared: bool, cannot_start: bool) -> Destination {
    let Wanted::Version(version) = wanted(address, access, at(100)).unwrap() else {
        panic!("a version is wanted")
    };
    let facts = VersionFacts {
        is_shared,
        cannot_start,
    };
    version.destination(&person("ana"), facts, &release("r1"))
}

fn to(serves: Serves, number: u64, notice: Option<Notice>) -> Destination {
    Destination {
        serves,
        epoch: epoch(number),
        notice,
    }
}

const BROKEN: Option<Notice> = Some(Notice::VersionCannotStart);

/// The table of spec 03, "Which machine answers?".
#[test]
fn each_person_goes_to_the_right_machine() {
    let main = PersonAccess::new_person();
    let start = Wanted::Main { epoch: epoch(1) };
    assert_eq!(wanted(Address::App, &main, at(100)), Ok(start));

    let steps = main.move_to(wish("steps")).unwrap();
    let shared = Serves::Shared {
        version: version("steps"),
    };
    let go = |is_shared, cannot_start| go(Address::App, &steps, is_shared, cannot_start);
    assert_eq!(go(true, false), to(shared, 2, None));
    assert_eq!(go(false, false), to(ana_on("steps", 2), 2, None));
    assert_eq!(go(true, true), to(main_app("r1"), 2, BROKEN));
}

#[test]
fn a_person_who_tries_a_version_gets_a_fork_on_the_try_address_only() {
    let steps = PersonAccess::new_person().move_to(wish("steps")).unwrap();
    let trying = steps
        .start_trial(version("new"), None, at(200), at(100))
        .unwrap();
    let fork = to(ana_on("new", 3), 3, None);
    assert_eq!(go(Address::Try, &trying, false, false), fork);
    // Also when the version is shared.
    assert_eq!(go(Address::Try, &trying, true, false), fork);
    // The main app needs the epoch that counts there, or the pass would be refused.
    let main = to(main_app("r1"), 2, BROKEN);
    assert_eq!(go(Address::Try, &trying, false, true), main);

    let normal = to(ana_on("steps", 2), 2, None);
    assert_eq!(go(Address::App, &trying, false, false), normal);

    assert_eq!(wanted(Address::Try, &steps, at(100)), Err(NoTrial));
    assert_eq!(wanted(Address::Try, &trying, at(200)), Err(NoTrial));
}

#[test]
fn a_lease_is_given_back_exactly_once_however_it_ends() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let lease = || {
        let log = log.clone();
        Lease::new(MachineId::new("vm-1").unwrap(), move |how| {
            log.lock().unwrap().push(how)
        })
    };
    lease().finish();
    drop(lease());
    // A cancelled request: its future is dropped while it holds the lease.
    let held = lease();
    let request = async move {
        std::future::pending::<()>().await;
        held.finish();
    };
    drop(request);
    let expected = [
        GivenBack::Finished,
        GivenBack::Abandoned,
        GivenBack::Abandoned,
    ];
    assert_eq!(*log.lock().unwrap(), expected);
}

#[test]
fn a_secret_is_never_printed() {
    let secret = Secret::new("key-123".to_owned());
    assert_eq!(format!("{secret:?} {secret}"), "[hidden] [hidden]");
    assert_eq!(secret.expose(), "key-123");
    let words = Text::<100>::new("my private wish").unwrap();
    assert_eq!(format!("{words:?}"), "Text(15 characters)");
}

#[test]
fn a_machine_only_takes_the_steps_of_its_life() {
    use MachineState::{Draining, Gone, Retiring, Running, Sleeping, Starting, Unknown, Waking};
    let life = [
        Starting, Running, Draining, Sleeping, Waking, Running, Retiring, Gone,
    ];
    for pair in life.windows(2) {
        assert!(pair[0].may_become(pair[1]), "{pair:?}");
    }
    let all = [
        Starting, Running, Draining, Sleeping, Waking, Retiring, Gone, Unknown,
    ];
    for state in all {
        assert!(!Gone.may_become(state), "nothing comes back: {state:?}");
        assert_eq!(Retiring.may_become(state), state == Gone, "{state:?}");
        assert!(state == Retiring || state == Gone || state.may_become(Retiring));
    }
    // A sleeping machine is woken before it answers, and only an idle one goes to sleep.
    assert!(!Sleeping.may_become(Running));
    assert!(!Running.may_become(Sleeping));
}

#[test]
fn both_rules_for_room_must_hold() {
    let room = |free_bytes, declared_bytes, ratio_percent| Room {
        total_bytes: 1000,
        free_bytes,
        declared_bytes,
        ratio_percent,
    };
    assert!(room(100, 900, 100).fits(100));
    assert!(!room(99, 900, 100).fits(100), "not enough free memory");
    assert!(!room(100, 901, 100).fits(100), "over the declared limit");
    assert!(room(100, 1900, 200).fits(100));
    assert!(!room(u64::MAX, u64::MAX, 200).fits(u64::MAX), "no overflow");
}

/// What is left is the largest that fits, whichever of the two rules is the narrower one.
#[test]
fn what_is_left_is_the_largest_size_that_fits() {
    let cases = [
        (100, 700, 100, 100),
        (400, 700, 100, 300),
        (400, 1700, 200, 300),
        (400, 1200, 100, 0),
        (0, 0, 100, 0),
    ];
    for (free_bytes, declared_bytes, ratio_percent, left) in cases {
        let room = Room {
            total_bytes: 1000,
            free_bytes,
            declared_bytes,
            ratio_percent,
        };
        assert_eq!(room.left_bytes(), left, "{room:?}");
        assert!(!room.fits(left + 1), "{room:?}");
        assert!(left == 0 || room.fits(left), "{room:?}");
    }
}

#[test]
fn times_are_written_and_read_as_the_app_does() {
    // Checked with `date -u -d @<seconds>`.
    let cases = [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_798_027_200, "2026-12-23T12:00:00Z"),
        (4_107_542_399, "2100-02-28T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
        (253_402_300_799, "9999-12-31T23:59:59Z"),
    ];
    for (seconds, text) in cases {
        assert_eq!(String::from(TextTime(at(seconds))), text);
        assert_eq!(
            TextTime::try_from(text.to_owned()),
            Ok(TextTime(at(seconds)))
        );
    }
    for wrong in [
        "2026-02-29T00:00:00Z",
        "2026-13-01T00:00:00Z",
        "2026-00-10T00:00:00Z",
        "2026-12-00T00:00:00Z",
        "2026-12-23T24:00:00Z",
        "2026-12-23T12:60:00Z",
        "2026-12-23 12:00:00Z",
        "2026-12-23T12:00:00+01:00",
        "+026-12-23T12:00:00Z",
        "1969-12-31T23:59:59Z",
        "",
        "ăăăăăăăăăă",
    ] {
        assert!(TextTime::try_from(wrong.to_owned()).is_err(), "{wrong}");
    }
}

#[test]
fn ids_take_only_what_the_formats_allow() {
    for good in ["a", "0", "pupil-1", "a_b", &"a".repeat(64)] {
        assert!(PersonId::new(good).is_ok(), "{good}");
    }
    for bad in [
        "",
        "-a",
        "_a",
        "A",
        "a b",
        "a/b",
        "ă",
        "a\n",
        &"a".repeat(65),
    ] {
        assert!(PersonId::new(bad).is_err(), "{bad:?}");
    }
    assert!(VersionId::new("main").is_err(), "that name is the main app");
    assert_eq!(
        AppVersion::try_from("main".to_owned()),
        Ok(AppVersion::Main)
    );
    assert_eq!(AppVersion::try_from("steps".to_owned()), Ok(wish("steps")));
    assert!(Epoch::new(0).is_err());
    assert!(epoch((1 << 53) - 1).next().is_err());
}

#[test]
fn a_small_record_has_a_size_limit_and_safe_numbers() {
    use serde_json::json;
    let fits = |value| ExtraValue::try_from(value).is_ok();
    // The two quotes count too.
    assert!(fits(json!("a".repeat(4094))));
    assert!(!fits(json!("a".repeat(4095))));
    assert!(
        !fits(json!("é".repeat(2048))),
        "bytes count, not characters"
    );
    let nested = |levels| (0..levels).fold(json!([]), |inner, _| json!([inner]));
    assert!(fits(nested(15)));
    assert!(!fits(nested(16)));
    let most = (1_i64 << 53) - 1;
    assert!(fits(json!({ "n": [most, -most, 0] })));
    for wrong in [
        json!(most + 1),
        json!([-most - 1]),
        json!({ "n": 1.5 }),
        json!(1.0),
    ] {
        assert!(!fits(wrong.clone()), "{wrong}");
    }
}

#[test]
fn a_file_hash_is_the_sha_256_of_its_bytes() {
    // As `sha256sum` prints them.
    let cases: [(&[u8], &str); 2] = [
        (
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
    ];
    for (bytes, hash) in cases {
        assert_eq!(Hash::of(bytes), Hash::new(hash).unwrap());
    }
}

#[test]
fn a_key_pattern_makes_the_key_of_a_record() {
    use serde_json::{from_value, json};
    use yours_core::formats::record::{KeyPattern, Parameters};
    let pattern = KeyPattern::new("assignment-{assignment}.step-{n}").unwrap();
    let key = |parameters| {
        let parameters: Parameters = from_value(parameters).unwrap();
        pattern.key(&parameters).map(String::from).ok()
    };
    let right = Some("assignment-5.step-b2".to_owned());
    assert_eq!(key(json!({ "assignment": 5, "n": "b2" })), right);
    assert_eq!(key(json!({ "assignment": 5 })), None, "one is missing");
    let extra = json!({ "assignment": 5, "n": 1, "m": 1 });
    assert_eq!(key(extra), None, "one is too many");

    for good in ["steps", "{n}", "a{b}{c}"] {
        assert!(KeyPattern::new(good).is_ok(), "{good}");
    }
    for bad in [
        "", "-{n}", "{n", "n}", "{}", "{N}", "{n}{n}", "{{n}}", "a/{n}", "a b",
    ] {
        assert!(KeyPattern::new(bad).is_err(), "{bad}");
    }
    let too_long = KeyPattern::new(format!("{}{{n}}", "a".repeat(125))).unwrap();
    let parameters: Parameters = from_value(json!({ "n": "bbbb" })).unwrap();
    assert!(too_long.key(&parameters).is_err());
}

fn step_failed(reason: &str) -> yours_core::ports::versions::StepRun {
    let failure = serde_json::from_value(serde_json::json!({
        "version": 1, "scene": 1, "step": 2, "operation": "follow", "reason": reason,
        "observed": { "path": "/", "status": 200, "text": "", "truncated": false },
    }))
    .unwrap();
    yours_core::ports::versions::StepRun::Failed(failure)
}

#[test]
fn a_check_run_passes_only_if_every_step_does() {
    use yours_core::formats::check::Check;
    use yours_core::ports::versions::{CheckRun, StepRun};
    let scene = serde_json::json!({ "as": "pupil-1", "steps": [{ "open": "/" }] });
    let check: Check = serde_json::from_value(serde_json::json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [scene, scene],
    }))
    .unwrap();
    let passed = |steps| CheckRun { steps }.passed(&check);
    assert!(passed(vec![StepRun::Passed; 2]));
    assert!(!passed(vec![]), "no steps prove nothing");
    assert!(!passed(vec![StepRun::Passed]), "it was cut off");
    assert!(!passed(vec![StepRun::Passed; 3]), "of another check");
    assert!(!passed(vec![StepRun::Passed, StepRun::NotReached]));
    assert!(!passed(vec![StepRun::Passed, step_failed("not_found")]));
    // With the wish, two things that fit are a failure like any other.
    assert!(!passed(vec![
        StepRun::Passed,
        step_failed("ambiguous_target")
    ]));
}

#[test]
fn a_check_is_judged_on_the_version_without_the_wish() {
    use yours_core::formats::check::Check;
    use yours_core::ports::versions::CheckWorth::{Ambiguous, ProvesNothing, Useful};
    use yours_core::ports::versions::{CheckRun, StepRun};
    let check: Check = serde_json::from_value(serde_json::json!({
        "version": 1,
        "names": { "links": ["Steps"], "headings": [], "labels": [], "records": [] },
        "scenes": [
            { "as": "pupil-1", "steps": [
                { "open": "/" }, { "follow": { "link": "Steps" } }, { "expect_status": 200 },
            ]},
            { "as": "pupil-2", "steps": [{ "open": "/" }, { "expect_status": 200 }] },
        ],
    }))
    .unwrap();
    let ok = || StepRun::Passed;
    let judge = |steps| CheckRun { steps }.without_the_wish(&check);
    let missed = |reason| {
        judge(vec![
            ok(),
            step_failed(reason),
            StepRun::NotReached,
            ok(),
            ok(),
        ])
    };

    assert_eq!(judge(vec![ok(), ok(), ok(), ok(), ok()]), ProvesNothing);
    assert_eq!(judge(vec![]), ProvesNothing);
    let expectation = step_failed("expectation_failed");
    assert_eq!(judge(vec![ok(), ok(), expectation, ok(), ok()]), Useful);

    assert_eq!(missed("not_found"), Useful, "the page is behind a new link");
    assert_eq!(missed("request_failed"), ProvesNothing);
    // Only the first scene misses its link. The second one breaks for another reason.
    let two_reasons = vec![
        ok(),
        step_failed("not_found"),
        ok(),
        step_failed("request_failed"),
        StepRun::NotReached,
    ];
    assert_eq!(judge(two_reasons), ProvesNothing);

    assert_eq!(missed("ambiguous_target"), Ambiguous);
    let useful_and_ambiguous = vec![
        ok(),
        step_failed("not_found"),
        StepRun::NotReached,
        ok(),
        step_failed("ambiguous_target"),
    ];
    assert_eq!(judge(useful_and_ambiguous), Ambiguous);
}

#[test]
fn a_release_file_is_checked_with_and_without_a_folder() {
    use yours_core::formats::release::AssetPath;
    let long = format!("{}.sql", "a".repeat(237));
    let good = [
        "migration.sql",
        "migrations/001.sql",
        "app/v1.2/schema.json",
        &long[1..],
    ];
    for path in good {
        assert!(AssetPath::new(path).is_ok(), "{path}");
    }
    let bad = [
        "migration\0.sql",
        "my file.sql",
        "a.b.sql",
        ".sql",
        "sql",
        "",
        "/a.sql",
        "a/../b.sql",
        "a/b\0.sql",
        &long,
    ];
    for path in bad {
        assert!(AssetPath::new(path).is_err(), "{path:?}");
    }
}

#[test]
fn a_data_contract_has_a_version_from_1_to_1000() {
    use yours_core::formats::release::DataContract;
    let read = |version: u32, keeps: u32| {
        serde_json::from_value::<DataContract>(serde_json::json!({
            "name": "class-app", "version": version, "keeps": [keeps],
            "schema": { "path": "schema.json", "sha256": "a".repeat(64) },
        }))
    };
    for (version, keeps, fits) in [
        (2, 1, true),
        (1000, 1000, true),
        (0, 1, false),
        (1001, 1, false),
        (2, 0, false),
        (2, 1001, false),
    ] {
        assert_eq!(read(version, keeps).is_ok(), fits, "{version}, {keeps}");
    }
}

#[test]
fn a_target_says_one_thing_and_only_what_repeats_has_a_place() {
    use serde_json::json;
    use yours_core::formats::check::Step;
    let place = json!({ "item": "Draw its leaves." });
    let good = [
        json!({ "follow": { "link": "Open", "within": place } }),
        json!({ "follow": { "data_id": "assignment-5" } }),
        json!({ "expect_text": { "target": { "label": "Done", "within": place }, "contains": "x" } }),
        json!({ "expect_text": { "target": { "page": true }, "contains": "x" } }),
        json!({ "expect_field": { "label": "Done", "within": { "data_id": "person-ana" }, "value": "" } }),
        json!({ "expect_count": { "in": { "page": true }, "exactly": 1 } }),
        json!({ "expect_order": { "in": { "page": true }, "texts": ["Ana"] } }),
    ];
    for step in good {
        let read: Step = serde_json::from_value(step.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), step);
    }
    let bad = [
        json!({ "follow": { "link": "Open", "data_id": "assignment-5" } }),
        json!({ "follow": { "label": "Open" } }),
        json!({ "follow": { "data_id": "assignment-5", "within": place } }),
        json!({ "submit": { "form": { "heading": "Steps", "within": place }, "fields": [] } }),
        json!({ "follow": { "link": "Open", "within": { "item": " x" } } }),
        json!({ "follow": { "link": "Open", "within": { "item": "x", "data_id": "assignment-5" } } }),
        json!({ "expect_count": { "in": { "page": true }, "items": "rows", "exactly": 1 } }),
        json!({ "expect_order": { "in": { "page": true }, "items": "rows", "texts": ["Ana"] } }),
    ];
    for step in bad {
        assert!(
            serde_json::from_value::<Step>(step.clone()).is_err(),
            "{step}"
        );
    }
}

/// With `null`, a step for one row would become a step for the whole page.
#[test]
fn a_field_that_is_null_is_not_a_field_that_is_missing() {
    use serde_json::{Value, json};
    use yours_core::formats::check::Step;
    let with = |step: Value, place: &str, field: &str| {
        let mut other = step.clone();
        other.pointer_mut(place).unwrap()[field] = Value::Null;
        (step, other)
    };
    let link = json!({ "link": "Open" });
    let done = json!({ "label": "Done" });
    let submit = json!({ "submit": {
        "form": done, "fields": [{ "label": "Done", "value": "on" }],
    }});
    let count = json!({ "expect_count": { "in": { "page": true }, "exactly": 1 } });
    for (missing, null) in [
        with(json!({ "follow": link }), "/follow", "within"),
        with(submit.clone(), "/submit/form", "within"),
        with(submit.clone(), "/submit/fields/0", "within"),
        with(submit, "/submit", "button"),
        with(
            json!({ "expect_text": { "target": link, "contains": "x" } }),
            "/expect_text/target",
            "within",
        ),
        with(
            json!({ "expect_text": { "target": done, "contains": "x" } }),
            "/expect_text/target",
            "within",
        ),
        with(
            json!({ "expect_field": { "label": "Done", "value": "on" } }),
            "/expect_field",
            "within",
        ),
        with(count, "/expect_count", "at_least"),
    ] {
        assert!(serde_json::from_value::<Step>(missing).is_ok());
        assert!(
            serde_json::from_value::<Step>(null.clone()).is_err(),
            "{null}"
        );
    }
}
