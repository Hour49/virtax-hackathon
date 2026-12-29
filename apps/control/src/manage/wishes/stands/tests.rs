//! What `tests/wishes/stands.rs` leaves open: answers that don't fit together, because one of the stores was
//! read a moment earlier than the other.

use super::{Answers, At, Became, Built, Choice, Facts, NotHere, Now, Unclear};
use yours_core::access::PersonAccess;
use yours_core::serves::AppVersion;
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, WishState};
use yours_testkit::build::{asked, built, person, release, school_time, update, version, wish};
use yours_wishes::accept::{Problem, Stands, Trying};
use yours_wishes::build::Doing;

fn at(id: &str, state: WishState) -> VersionRecord {
    VersionRecord { state, ..built(id) }
}

fn facts(uses: AppVersion, versions: Vec<VersionRecord>) -> Facts {
    Facts {
        person: person("pupil-1"),
        access: PersonAccess::new_person().move_to(uses).unwrap(),
        versions,
        updates: vec![],
    }
}

fn answers(built: Built, tried: Result<Option<Stands>, Problem>) -> Answers {
    Answers {
        built,
        tried,
        waits: false,
        before: 0,
        asks_if_okay: true,
    }
}

fn trying(id: &str) -> Stands {
    Stands::Trying(Box::new(Trying {
        wish: version(id),
        until: school_time().plus(60),
        says: "It ticks two steps.".to_owned(),
        not_noticed: vec![],
        not_looked_at: vec![],
        cards: vec![],
        owner_checks: yours_wishes::build::OwnerChecks::Passed,
    }))
}

/// The page about the only wish of somebody who uses the normal app.
fn now(state: WishState, answers: &Answers) -> Result<Now, Unclear> {
    let facts = facts(AppVersion::Main, vec![at("steps", state)]);
    facts.page(Some(answers)).map(|page| page.now)
}

/// The words of one wish above the button for another one: that would be a yes that nobody meant.
#[test]
fn a_trial_of_another_wish_is_not_shown() {
    let shows = |id| {
        now(
            WishState::Trying,
            &answers(Built::Checked, Ok(Some(trying(id)))),
        )
    };
    assert!(matches!(shows("steps"), Ok(Now::Ready { .. })));
    assert!(shows("clock").is_err());
}

/// The ledger says `Trying` before the trial has begun, because the clean point comes first.
#[test]
fn a_trial_that_has_not_begun_is_not_ready() {
    let shows = now(WishState::Trying, &answers(Built::Checked, Ok(None)));
    let Ok(Now::Working { at, since, .. }) = shows else {
        panic!("{shows:?}");
    };
    assert_eq!((at, since), (At::GetsReady, None));
}

/// Whoever waits hears that the trial has begun only at the next look. The person can already try it.
#[test]
fn a_trial_that_runs_does_not_wait() {
    let waits = |tried| Answers {
        waits: true,
        ..answers(Built::Checked, tried)
    };
    let shows = now(WishState::Trying, &waits(Ok(Some(trying("steps")))));
    assert!(matches!(shows, Ok(Now::Ready { .. })), "{shows:?}");
    let ended = now(WishState::Checking, &waits(Err(Problem::Changed)));
    assert!(matches!(ended, Ok(Now::OutOfDate { .. })), "{ended:?}");
}

/// It is in no store why, or what they use now: a sentence about it would be a guess.
#[test]
fn stores_that_contradict_each_other_are_no_answer() {
    let still_at_it = Built::Working {
        since: school_time(),
        doing: Doing::RunsTest,
        try_number: 1,
    };
    for (state, built, tried, who) in [
        (WishState::NotBuilt, still_at_it, Ok(None), "the builder"),
        (
            WishState::NotBuilt,
            Built::NotAWish,
            Ok(None),
            "the builder",
        ),
        (WishState::NotBuilt, Built::Checked, Ok(None), "the trials"),
        (
            WishState::Trying,
            Built::Checked,
            Ok(Some(Stands::Accepted)),
            "the live database",
        ),
    ] {
        let error = now(state, &answers(built, tried)).unwrap_err();
        assert!(error.0.contains(who), "{error}");
    }
}

/// A yes stands in the person's row first. Until the ledger follows, the page must not forget their app.
#[test]
fn an_app_in_use_is_theirs_before_the_ledger_knows() {
    let facts = facts(wish("steps"), vec![at("steps", WishState::Trying)]);
    let page = facts.page_of_the_app();
    let lines: Vec<_> = page.apps.iter().map(|app| app.is).collect();
    assert_eq!(lines, [Choice::Possible, Choice::InUse]);
    assert_eq!(page.earlier, []);
}

/// For up to a minute, the ledger calls a trial open that is over. The new wish is the one to follow.
#[test]
fn a_new_wish_is_not_hidden_by_a_trial_that_is_over() {
    let made = vec![at("steps", WishState::Trying), asked("clock")];
    let facts = facts(AppVersion::Main, made);
    let about = facts.wish().map(|wish| wish.id.clone());
    assert_eq!(about, Some(version("clock")));
}

/// Nobody can build on the wish of somebody else yet, nor on a version that the ledger doesn't know.
#[test]
fn only_the_normal_app_and_their_own_can_get_a_wish() {
    let theirs = built("steps");
    let other = VersionRecord {
        author: person("pupil-2"),
        ..built("clock")
    };
    let versions = vec![theirs, other];
    let refused = |uses| facts(uses, versions.clone()).not_here();
    let taken = [AppVersion::Main, wish("steps")].map(refused);
    assert_eq!(taken, [None, None]);
    let refused = [wish("clock"), wish("nowhere")].map(refused);
    assert_eq!(refused, [Some(NotHere::AnothersWish); 2]);
}

/// The time of the older one is up, and nobody has tidied up yet. "What you saved while you tried it" would be about
/// the wrong wish.
#[test]
fn a_new_wish_does_not_have_the_trial_of_an_older_one() {
    let (old, new) = (at("steps", WishState::Trying), asked("clock"));
    let mut facts = facts(AppVersion::Main, vec![old.clone(), new.clone()]);
    let row = facts
        .access
        .start_trial(old.id.clone(), None, school_time(), school_time());
    facts.access = row.unwrap();
    assert!(facts.is_tried(&old) && !facts.is_tried(&new));
}

/// An old version keeps its build while another app is built on it. Nobody tried it with the data of now, so
/// going back to it is refused, and a button would only lead to a no.
#[test]
fn an_app_for_an_older_release_is_no_choice() {
    let old = at("one", WishState::Accepted);
    let mut broken = VersionRecord {
        family: old.family.clone(),
        cannot_start: true,
        ..at("one-again", WishState::Accepted)
    };
    broken.build.as_mut().unwrap().release = release("release-2");
    let after = |updates: Vec<UpdateRecord>| {
        let versions = vec![old.clone(), broken.clone()];
        let facts = Facts {
            updates,
            ..facts(AppVersion::Main, versions)
        };
        let apps = facts.page_of_the_app().apps;
        apps.iter().map(|app| app.is).collect::<Vec<_>>()
    };
    let update = |to: &str| UpdateRecord {
        id: update(to),
        from: release("release-0"),
        to: release(to),
        state: UpdateState::Done,
        switch: None,
        versions: [].into(),
        used_before: [].into(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: true,
    };
    // The build of `one` is for `release-1`.
    let first = update("release-1");
    assert_eq!(after(vec![]), [Choice::InUse, Choice::Possible]);
    assert_eq!(
        after(vec![first.clone()]),
        [Choice::InUse, Choice::Possible]
    );
    let both = vec![first, update("release-2")];
    assert_eq!(after(both), [Choice::InUse, Choice::LeftBehind]);
}

/// Somebody who never made a wish, and uses the app of somebody else (#50).
#[test]
fn without_a_wish_the_page_is_about_the_app() {
    let bens = VersionRecord {
        author: person("pupil-2"),
        ..built("bens")
    };
    let page = |uses| facts(uses, vec![bens.clone()]).page(None).unwrap();
    assert_eq!(page(wish("bens")).now, Now::Own { words: None });
    let nobodys = page(AppVersion::Main);
    assert_eq!((nobodys.now, nobodys.apps.len()), (Now::NoWish, 0));
}

/// "Ask again" would send a wish twice that is still at work.
#[test]
fn an_open_wish_is_not_among_the_earlier_ones() {
    let made = vec![at("one", WishState::Refused), asked("two")];
    let facts = facts(AppVersion::Main, made);
    let earlier = facts.page_of_the_app().earlier;
    let earlier: Vec<_> = earlier
        .iter()
        .map(|one| (one.wish.as_str(), one.became))
        .collect();
    assert_eq!(earlier, [("one", Became::NotKept)]);
}

/// Their own older wish can still be at work, although it is for another app. "Of somebody else" would be wrong.
#[test]
fn only_wishes_of_other_people_come_first() {
    let bens = VersionRecord {
        author: person("pupil-2"),
        ..asked("bens")
    };
    let made = vec![asked("one"), bens, asked("two"), asked("three")];
    let facts = facts(AppVersion::Main, made.clone());
    let open: Vec<_> = made.iter().map(|wish| wish.id.clone()).collect();
    let before = |number: usize| facts.before(&made[number], &open);
    assert_eq!([before(0), before(2), before(3)], [0, 1, 1]);
}
