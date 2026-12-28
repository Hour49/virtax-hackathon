//! The whole way: Ana offers it, the owner opens it, Nico tries and keeps it.

use crate::stage::{OTHER_OWNER, OWNER, Stage, WISHES, click, hash};
use crate::town::{
    ANA, NICO, goes_home, is_offered, is_taken_back, joins, no, offered, open_of, opened, openings,
    start, steps, uses_steps, yes,
};
use serde_json::json;
use yours_core::choice::Address;
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::Epoch;
use yours_core::machine::Purpose;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::{Serves, World};
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_sharing::joins::{LONGEST_TRIAL, Stands};
use yours_sharing::opening::{NotOffered, NotOpened, Standing};
use yours_sharing::openings::{Openings, Problem};
use yours_testkit::build::{Visitor, extra, family, person, put, release, step, version, wish};
use yours_testkit::fleet::private;
use yours_testkit::run;

fn standing(stage: &Stage) -> Option<Standing> {
    run(openings(stage).standing(&person(ANA), &steps())).unwrap()
}

/// **Rule 7.** Whatever has happened: nothing here opens a machine for several people.
fn no_machine_is_shared(stage: &Stage) {
    for (id, _) in WISHES {
        assert_eq!(stage.sharing(id), Sharing::Private, "{id}");
        assert_eq!(stage.approval(id), None, "{id}");
        assert!(!stage.is_shared(id), "{id}");
    }
    for machine in run(stage.ledger.machines()).unwrap() {
        let is_shared = matches!(machine.purpose, Purpose::App(Serves::Shared { .. }));
        assert!(!is_shared, "{machine:?}");
    }
}

fn page(stage: &Stage, name: &str, epoch: Epoch) -> Visitor {
    let page = Visitor::new(name).on("steps", "steps", epoch);
    page.at(stage.clock.now())
}

fn sees(stage: &Stage, page: &Visitor, key: &str) -> bool {
    let read = Read::Extra(extra("steps", key));
    let answer = run(stage.live.read(&page.arrive(), &read, page.now));
    answer.unwrap()["found"].as_bool().unwrap()
}

fn saves(stage: &Stage, page: &Visitor, key: &str) {
    let page = page.clone().sends(key);
    let tick = put("steps", key, json!(true));
    run(stage.live.save(&page.arrive(), step(1), &tick, page.now)).unwrap();
}

#[test]
fn each_of_them_has_a_machine_and_ticks_of_their_own() {
    let stage = opened();
    let trying = start(&stage, NICO).unwrap();
    assert_eq!((&trying.version, &trying.author), (&steps(), &person(ANA)));
    let tried = stage.machine_of(Address::Try, NICO);
    let own = private(&steps(), &person(NICO), trying.epoch);
    assert_eq!(tried.purpose, Purpose::App(own));
    // Ana has saved "real". Nothing of it is there for Nico, before or after the yes.
    assert!(!sees(&stage, &page(&stage, NICO, trying.epoch), "real"));
    assert_eq!(yes(&stage, NICO, trying.epoch), Ok(Stands::Joined));
    assert!(stage.wish("steps").unwrap().joined.contains(&person(NICO)));

    let machines = [ANA, NICO].map(|name| stage.machine_of(Address::App, name));
    assert_ne!(machines[0].id, machines[1].id);
    for (name, machine) in [ANA, NICO].into_iter().zip(&machines) {
        let own = private(&steps(), &person(name), stage.access(name).epoch());
        assert_eq!(machine.purpose, Purpose::App(own));
    }
    let [ana, nico] = [ANA, NICO].map(|name| page(&stage, name, stage.access(name).epoch()));
    saves(&stage, &nico, "theirs");
    assert!(sees(&stage, &nico, "theirs") && !sees(&stage, &nico, "real"));
    assert!(sees(&stage, &ana, "real") && !sees(&stage, &ana, "theirs"));
    let anas = run(stage
        .live
        .records(&World::Live, &person(ANA), &family("steps")));
    assert_eq!(anas.unwrap().len(), 1);
    no_machine_is_shared(&stage);
}

/// Whoever hasn't asked for anything is where they were.
#[test]
fn nobody_else_notices_anything() {
    let stage = Stage::new();
    let others = ["pupil-2", "pupil-3", "pupil-5", "parent-1", "teacher-1"];
    let before = others.map(|name| stage.access(name));
    run(openings(&stage).share(&person(ANA), &steps())).unwrap();
    let yes = click(OWNER, "steps");
    run(openings(&stage).open(&yes, &family("steps"))).unwrap();
    joins(&stage, NICO);
    assert_eq!(others.map(|name| stage.access(name)), before);
}

/// The words and the name are Ana's. The offer has them, so that somebody can decide.
#[test]
fn before_both_yeses_nobody_is_offered_anything() {
    let stage = Stage::new();
    assert_eq!(standing(&stage), Some(Standing::NotOffered));
    assert!(!is_offered(&stage, NICO));
    run(openings(&stage).share(&person(ANA), &steps())).unwrap();
    assert_eq!(standing(&stage), Some(Standing::Waiting));
    assert!(!is_offered(&stage, NICO));
    let not_open = Err(Problem::NotOffered(NotOffered::NotOpen));
    assert_eq!(start(&stage, NICO), not_open);

    let yes = click(OWNER, "steps");
    run(openings(&stage).open(&yes, &family("steps"))).unwrap();
    assert_eq!(standing(&stage), Some(Standing::Open));
    let offers = run(openings(&stage).offers(&person(NICO))).unwrap();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].author, person(ANA));
    assert_eq!(offers[0].words, stage.row("steps").words);
    no_machine_is_shared(&stage);
}

/// Only the author may show their name and their sentence. For anybody else it isn't there, also for the owner.
#[test]
fn only_the_author_offers_it() {
    let stage = Stage::new();
    for name in [NICO, "pupil-2", OWNER] {
        let who = person(name);
        let answer = run(openings(&stage).share(&who, &steps()));
        assert_eq!(answer, Err(Problem::NoSuchVersion), "{name}");
        assert_eq!(run(openings(&stage).standing(&who, &steps())), Ok(None));
    }
    assert_eq!(stage.wish("steps"), None);
    let stage = opened();
    for name in [NICO, OWNER] {
        let answer = run(openings(&stage).stop(&person(name), &steps()));
        assert_eq!(answer, Err(Problem::NoSuchVersion), "{name}");
    }
    assert_eq!(standing(&stage), Some(Standing::Open));
}

#[test]
fn a_wish_on_a_wish_and_one_that_cannot_start_stay_private() {
    type Change = fn(&mut VersionRecord);
    let changes: [Change; 4] = [
        |row| row.parent = wish("plan"),
        |row| row.cannot_start = true,
        |row| row.state = WishState::Trying,
        |row| {
            let old = release("release-0");
            row.build.as_mut().unwrap().release = old;
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let stage = Stage::new();
        stage.change("steps", change);
        let answer = run(openings(&stage).share(&person(ANA), &steps()));
        assert_eq!(answer, Err(Problem::CannotBeOffered), "{number}");
        assert_eq!(stage.wish("steps"), None, "{number}");
    }
}

/// The author, whoever uses it, and whoever once did can't give the owner's yes, also if they own the app.
#[test]
fn nobody_opens_their_own() {
    let owned_by = |stage: &Stage, name: &str| {
        let ports = stage.for_people(&Default::default(), &Default::default());
        Openings::new(ports, vec![person(name)])
    };
    let refused = |stage: &Stage, name: &str, why: NotOpened| {
        let before = open_of(stage);
        let answer = owned_by(stage, name).open(&click(name, "steps"), &family("steps"));
        assert_eq!(run(answer), Err(why.into()), "{name}");
        assert_eq!(open_of(stage), before);
    };
    let stage = offered();
    refused(&stage, ANA, NotOpened::OwnWish);

    let stage = opened();
    joins(&stage, NICO);
    // The author stops and offers it again, and the build has changed, so it waits once more.
    let is_built_again = |stage: &Stage| {
        stage.change("steps", |row| {
            row.build.as_mut().unwrap().hash = hash("again");
        });
    };
    is_built_again(&stage);
    let again = |stage: &Stage, name: &str| {
        let answer = owned_by(stage, name).open(&click(name, "again"), &family("steps"));
        run(answer)
    };
    assert_eq!(again(&stage, NICO), Err(NotOpened::OwnWish.into()));
    goes_home(&stage, NICO);
    assert_eq!(
        again(&stage, NICO),
        Err(NotOpened::OwnWish.into()),
        "they once did"
    );
    assert_eq!(again(&stage, OTHER_OWNER), Ok(()));
}

#[test]
fn only_an_owner_opens_it_and_only_the_build_that_they_saw() {
    let stage = offered();
    let open =
        |name: &str, build: &str| run(openings(&stage).open(&click(name, build), &family("steps")));
    assert_eq!(open(NICO, "steps"), Err(NotOpened::NotAnOwner.into()));
    assert_eq!(open(OWNER, "another"), Err(NotOpened::OtherBuild.into()));
    assert_eq!(standing(&stage), Some(Standing::Waiting));
    assert_eq!(open(OWNER, "steps"), Ok(()));
    assert_eq!(open(OWNER, "steps"), Err(NotOpened::NotWaiting.into()));
    let nobody = run(openings(&stage).open(&click(OWNER, "plan"), &family("plan")));
    assert_eq!(nobody, Err(Problem::NoSuchVersion), "nobody offered it");
}

/// The author stops: nobody new, and whoever uses it keeps it.
#[test]
fn the_author_can_stop_it_and_offer_it_again() {
    let stage = opened();
    joins(&stage, NICO);
    let author = person(ANA);
    assert_eq!(run(openings(&stage).stop(&author, &steps())), Ok(()));
    assert_eq!(standing(&stage), Some(Standing::NotOffered));
    assert!(!is_offered(&stage, "pupil-5"));
    assert!(uses_steps(&stage, NICO));
    // The owner has read this build already.
    assert_eq!(run(openings(&stage).share(&author, &steps())), Ok(()));
    assert_eq!(standing(&stage), Some(Standing::Open));
    assert!(is_offered(&stage, "pupil-5"));
}

/// Also for somebody who owns the app and made the wish themselves: a no gives nobody anything.
#[test]
fn an_owners_no_is_for_ever() {
    let stage = opened();
    let trying = start(&stage, NICO).unwrap();
    let take_back = |name: &str| run(openings(&stage).take_back(&person(name), &family("steps")));
    assert_eq!(take_back(NICO), Err(NotOpened::NotAnOwner.into()));
    assert_eq!(standing(&stage), Some(Standing::Open));
    assert_eq!(take_back(OTHER_OWNER), Ok(()));
    assert_eq!(take_back(OWNER), Ok(()), "a second click changes nothing");
    let who = open_of(&stage).taken_back.unwrap().by;
    assert_eq!(who, person(OTHER_OWNER));

    assert_eq!(standing(&stage), Some(Standing::TakenBack));
    let not_open = Err(Problem::NotOffered(NotOffered::NotOpen));
    assert_eq!(yes(&stage, NICO, trying.epoch), not_open);
    assert!(!uses_steps(&stage, NICO));
    assert_eq!(no(&stage, NICO, trying.epoch), Ok(Stands::Ended));
    let author = person(ANA);
    let again = run(openings(&stage).share(&author, &steps()));
    assert_eq!(again, Err(Problem::TakenBack));
    let again = run(openings(&stage).open(&click(OWNER, "steps"), &family("steps")));
    assert_eq!(again, Err(NotOpened::NotWaiting.into()));
    assert!(uses_steps(&stage, ANA), "the author keeps it");
    no_machine_is_shared(&stage);
}

#[test]
fn an_answer_is_for_the_trial_that_the_page_showed() {
    let stage = opened();
    let old = start(&stage, NICO).unwrap();
    assert_eq!(start(&stage, NICO).unwrap(), old, "a second click");
    assert_eq!(no(&stage, NICO, old.epoch), Ok(Stands::Ended));
    let new = start(&stage, NICO).unwrap();
    assert_ne!(new.epoch, old.epoch);
    assert_eq!(yes(&stage, NICO, old.epoch), Ok(Stands::Ended));
    assert!(!uses_steps(&stage, NICO));
    let told = run(openings(&stage).trying(&person(NICO)));
    assert_eq!(told, Ok(Some(new.clone())));
    // After the time, a yes counts as none.
    stage.clock.pass(LONGEST_TRIAL);
    assert_eq!(yes(&stage, NICO, new.epoch), Ok(Stands::Ended));
    assert!(!uses_steps(&stage, NICO));
}

/// Another trial that runs is not lost. And after an owner's no they can still say no to what they try.
#[test]
fn a_trial_is_never_lost_and_can_always_be_ended() {
    let stage = opened();
    let other = AccessChange::StartTrial {
        version: version("plan"),
        until: stage.clock.now().plus(60),
        copies: None,
    };
    let now = stage.clock.now();
    run(stage
        .live
        .change_access(&World::Live, &person(NICO), &other, now))
    .unwrap();
    assert_eq!(start(&stage, NICO), Err(Problem::OtherTrial));
    assert_eq!(run(openings(&stage).trying(&person(ANA))), Ok(None));
    stage.clock.pass(60);
    let trying = start(&stage, NICO).unwrap();
    is_taken_back(&stage);
    let told = run(openings(&stage).trying(&person(NICO))).unwrap();
    assert_eq!(told.unwrap().epoch, trying.epoch);
    assert_eq!(no(&stage, NICO, trying.epoch), Ok(Stands::Ended));
}

/// What the owner reads: who, the words, the code, and how many use it.
#[test]
fn the_owner_has_a_list() {
    let stage = opened();
    joins(&stage, NICO);
    let list = |name: &str| run(openings(&stage).list(&person(name)));
    assert_eq!(list(NICO), Err(NotOpened::NotAnOwner.into()));
    let entries = list(OWNER).unwrap();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.version, Some(stage.row("steps")));
    assert_eq!(entry.standing, Standing::Open);
    assert_eq!(
        (entry.used_by, entry.unread_by),
        (1, 0),
        "without the author"
    );
    // As after an update: whoever came along runs a build that no owner has read.
    stage.change("steps", |row| {
        row.build.as_mut().unwrap().hash = hash("again");
    });
    let entry = list(OWNER).unwrap().remove(0);
    assert_eq!(entry.standing, Standing::Waiting);
    assert_eq!((entry.used_by, entry.unread_by), (1, 1));
}
