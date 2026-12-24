//! The recording of a watched page, which a visit to a test world asks for.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod support;

use support::*;
use yours_access::{Access, Error, Operation, Output, Watched};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::Read;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::*;
use yours_testkit::run;

/// The page of the rig is open and watched.
fn watched(rig: &Rig, most: usize) -> Access {
    let (ledger, live) = (rig.ledger.clone(), rig.live.clone());
    let access = Access::new(key(), rig.clock.clone(), ledger, live, vec![]);
    access.open_watched(rig.pages[0].clone(), most).unwrap();
    access
}

fn ask(access: &Access, rig: &Rig, read: Read) -> Result<Output, Error> {
    let operation = Operation::Read(read);
    run(access.execute(&rig.caller, rig.wire.as_ref(), &operation))
}

fn end(access: &Access, rig: &Rig) -> Option<Watched> {
    access.end_watched(&rig.pass.request)
}

fn allowed(watched: &Watched) -> Vec<bool> {
    watched.operations.iter().map(|one| one.allowed).collect()
}

#[test]
fn the_recording_ends_with_its_page() {
    let rig = Rig::current();
    let access = watched(&rig, 10);
    ask(&access, &rig, Read::Me).unwrap();
    assert_eq!(allowed(&end(&access, &rig).unwrap()), [true]);
    assert_eq!(end(&access, &rig), None);
    ask(&access, &rig, Read::Me).unwrap_err();
    assert_eq!(end(&access, &rig), None);
}

/// "Nobody wrote anything down" is not the same as "it asked for nothing".
#[test]
fn a_page_that_nobody_watches_has_no_recording() {
    let rig = Rig::current();
    let live = rig.live.clone();
    let pages = rig.pages.clone();
    let access = Access::new(key(), rig.clock.clone(), rig.ledger.clone(), live, pages);
    ask(&access, &rig, Read::Me).unwrap();
    assert_eq!(end(&access, &rig), None);
}

#[test]
fn a_full_list_says_so_and_the_app_notices_nothing() {
    let rig = Rig::current();
    let access = watched(&rig, 1);
    ask(&access, &rig, Read::Me).unwrap();
    ask(&access, &rig, Read::Me).unwrap();
    let watched = end(&access, &rig).unwrap();
    assert!(watched.too_many && watched.failure.is_none());
    assert_eq!(watched.operations.len(), 1);
}

/// The limit of requests at once refuses it before anything else looks at it.
#[test]
fn a_request_over_the_limit_at_once_is_written_down_too() {
    let rig = Rig::current();
    let access = watched(&rig, 10).with_most_running(0);
    let refused = ask(&access, &rig, Read::Me);
    assert_eq!(refused, Err(Error::TooManyRequests));
    let watched = end(&access, &rig).unwrap();
    assert_eq!(allowed(&watched), [false]);
    assert_eq!(watched.failure, None);
}

/// It worked when the page was opened, so the version can do nothing about it.
#[test]
fn a_right_that_ends_during_the_page_is_our_failure_and_another_wish_is_not() {
    let rig = Rig::current();
    let access = watched(&rig, 10);
    let others = Read::Extra(extra("another-wish", "a"));
    let refused = |why| Err(Error::Refused(why));
    assert_eq!(ask(&access, &rig, others), refused(Refusal::OtherWish));
    let back = AccessChange::MoveTo(AppVersion::Main);
    let (person, now) = (&rig.pass.person, rig.clock.now());
    run(rig.live.change_access(&World::Live, person, &back, now)).unwrap();
    assert_eq!(ask(&access, &rig, Read::Me), refused(Refusal::NotCurrent));
    let watched = end(&access, &rig).unwrap();
    assert_eq!(watched.failure, Some(Error::Refused(Refusal::NotCurrent)));
    assert_eq!(allowed(&watched), [false, false]);

    let access = self::watched(&Rig::current(), 10);
    let rig = Rig::current();
    let others = Read::Extra(extra("another-wish", "a"));
    ask(&access, &rig, others).unwrap_err();
    assert_eq!(end(&access, &rig).unwrap().failure, None);
}

/// It has our signature and the ID of the open page, and is still not the pass that the page got.
#[test]
fn another_pass_with_the_same_page_puts_nothing_into_the_list() {
    let mut rig = Rig::current();
    let access = watched(&rig, 10);
    let mut other = rig.pass.clone();
    other.person = person("pupil-2");
    rig.wire = Some(signed(&claims(&other)));
    ask(&access, &rig, Read::Me).unwrap_err();
    assert_eq!(end(&access, &rig).unwrap().operations, []);
}
