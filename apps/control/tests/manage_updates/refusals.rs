//! The run says no, or nobody knows what became of it. The owner hears which of the two.

use crate::browser::{MANAGE, NASTY, Shown};
use crate::office::{OWNER, Office, presses};
use crate::stage::play;
use control::manage::updates::{BEGIN, RELEASE, STOP, UPDATES};
use std::collections::BTreeSet;
use std::time::Duration;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::ReleaseError;
use yours_core::version::UpdateState;
use yours_testkit::build::{release, update};
use yours_updates::plan::Refused;
use yours_updates::run::{NotBegun, NotDone};

fn why() -> String {
    format!("the reason {NASTY}")
}

/// It is for the log: it can name files and addresses of ours.
fn assert_no_reason(page: &Shown) {
    assert!(!page.text().contains("the reason"), "{}", page.html);
}

async fn begins(refusal: NotBegun) -> Shown {
    let office = Office::new().await;
    *office.script.begins.lock().unwrap() = Some(refusal);
    let mut owner = office.person(OWNER).await;
    let form = owner.open(MANAGE, UPDATES).await.form_id(BEGIN);
    presses(&mut owner, BEGIN, &form, &[(RELEASE, "release-2")]).await
}

async fn stops(refusal: NotDone) -> Shown {
    let office = Office::during(UpdateState::Migrated, None).await;
    *office.script.refuses.lock().unwrap() = Some(refusal);
    let mut owner = office.person(OWNER).await;
    let form = owner.open(MANAGE, UPDATES).await.form_id(STOP);
    presses(&mut owner, STOP, &form, &[]).await
}

#[test]
fn an_update_that_has_not_begun_says_why() {
    play(async {
        let refusals = [
            NotBegun::Busy,
            NotBegun::OtherUpdate(update("other")),
            NotBegun::AlreadyLive,
            NotBegun::Follows {
                previous: release("release-1"),
                live: release("release-7"),
            },
            NotBegun::FollowsNone {
                live: release("release-7"),
            },
            NotBegun::NoRoom {
                needs_mib: 3840,
                there_mib: 2304,
            },
            NotBegun::Release(ReleaseError::Missing),
            NotBegun::Release(ReleaseError::Damaged { why: why() }),
        ];
        let mut texts = BTreeSet::new();
        for refusal in refusals {
            let is_damaged = matches!(refusal, NotBegun::Release(ReleaseError::Damaged { .. }));
            let page = begins(refusal.clone()).await;
            assert_eq!(page.status, 409, "{refusal:?}");
            // Only this one is about the owner's own files.
            assert_eq!(page.text().contains("the reason"), is_damaged);
            // The owner has to know which release would fit.
            let follows = matches!(refusal, NotBegun::Follows { .. });
            let live = follows || matches!(refusal, NotBegun::FollowsNone { .. });
            assert_eq!(page.text().contains("release-1"), follows, "{refusal:?}");
            assert_eq!(page.text().contains("release-7"), live, "{refusal:?}");
            let is_full = matches!(refusal, NotBegun::NoRoom { .. });
            for number in ["3840 MiB", "2304 MiB"] {
                assert_eq!(page.text().contains(number), is_full, "{refusal:?}");
            }
            assert!(!page.all("a", "href").is_empty(), "no way back");
            assert!(texts.insert(page.text()), "{refusal:?}: {}", page.text());
        }
    });
}

#[test]
fn a_stop_that_was_refused_says_why() {
    play(async {
        let refusals = [
            NotDone::Busy,
            NotDone::NoUpdate,
            NotDone::Refused(Refused::WrongState(UpdateState::Done)),
        ];
        let mut texts = BTreeSet::new();
        for refusal in refusals {
            let page = stops(refusal.clone()).await;
            assert_eq!(page.status, 409, "{refusal:?}");
            assert!(texts.insert(page.text()), "{refusal:?}: {}", page.text());
        }
    });
}

/// The row can be stored although the answer says that it failed.
#[test]
fn a_failure_of_ours_never_says_that_it_was_not_done() {
    play(async {
        let ledger = LedgerError::Failed { why: why() };
        let store = StoreError::Unknown { why: why() };
        let unreadable = ReleaseError::Failed { why: why() };
        let pages = [
            begins(NotBegun::Ledger(ledger.clone())).await,
            begins(NotBegun::Store(store.clone())).await,
            stops(NotDone::Ledger(ledger)).await,
            stops(NotDone::Store(store)).await,
        ];
        for page in &pages {
            assert_eq!(page.status, 502);
            assert!(page.text().contains("We don't know"), "{}", page.text());
            assert_no_reason(page);
        }
        // These come before anything is written.
        let platform = PlatformError::Refused { why: why() };
        let no_answer = NotBegun::Fleet(platform.into());
        for before in [NotBegun::Release(unreadable), no_answer] {
            let page = begins(before).await;
            assert_eq!(page.status, 502);
            assert!(page.text().contains("no update has begun"));
            assert_no_reason(&page);
        }
    });
}

#[test]
fn while_the_program_ends_nobody_says_that_it_has_stopped() {
    play(async {
        let mut office = Office::during(UpdateState::Migrated, None).await;
        let mut owner = office.person(OWNER).await;
        let form = owner.open(MANAGE, UPDATES).await.form_id(STOP);
        let background = office.background.take().unwrap();
        background.stop(Duration::ZERO).await;
        let page = presses(&mut owner, STOP, &form, &[]).await;
        assert_eq!(page.status, 503);
        assert!(page.text().contains("We don't know"), "{}", page.text());
    });
}
