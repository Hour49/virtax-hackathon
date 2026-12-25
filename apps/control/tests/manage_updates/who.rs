//! Nobody but the owner sees the page or presses a button.

use crate::browser::{APP, MANAGE};
use crate::office::{OWNER, Office, presses};
use crate::stage::{ANA, play};
use control::manage::updates::{
    BEGIN, FINE, FINE_UNSEEN, GO_ON, LOOK, NOT_FINE, RELEASE, STOP, UPDATES, VERSION,
};
use yours_core::version::UpdateState;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_updates::run::Now;

/// Otherwise the answer would tell a pupil that there is such a page.
#[test]
fn for_everybody_else_there_is_no_such_page() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        let mut owner = office.person(OWNER).await;
        let form = owner.open(MANAGE, UPDATES).await.form_id(STOP);
        let mut ana = office.person(ANA).await;
        let unknown = ana.open(MANAGE, "/updates/of-nobody").await;
        assert_eq!(unknown.status, 404);
        // Nothing is read for her, so she can't tell it from an error either.
        let faults = &office.ours.stage.ledger.faults;
        faults.next(LedgerCall::Read, LedgerFault::Fails);
        let page = ana.open(MANAGE, UPDATES).await;
        assert_eq!((page.status, page.text()), (404, unknown.text()));
        let look = ana.open(MANAGE, &format!("{LOOK}?{VERSION}=steps")).await;
        assert_eq!((look.status, look.text()), (404, unknown.text()));
        for button in [BEGIN, STOP, GO_ON, FINE, FINE_UNSEEN, NOT_FINE] {
            let fields = [(RELEASE, "release-2"), (VERSION, "steps")];
            let page = presses(&mut ana, button, &form, &fields).await;
            assert_eq!(
                (page.status, page.text()),
                (404, unknown.text()),
                "{button}"
            );
        }
        assert!(office.said().is_empty());
    });
}

#[test]
fn without_the_setting_nobody_is_the_owner() {
    play(async {
        let office = Office::with(&[], Some(Now::NoUpdate), None).await;
        let page = office.person(OWNER).await.open(MANAGE, UPDATES).await;
        assert_eq!(page.status, 404);
    });
}

#[test]
fn each_of_several_owners_is_one() {
    play(async {
        let office = Office::with(&[ANA, OWNER], Some(Now::NoUpdate), None).await;
        for name in [ANA, OWNER] {
            let page = office.person(name).await.open(MANAGE, UPDATES).await;
            assert_eq!(page.status, 200, "{name}");
        }
    });
}

#[test]
fn whoever_is_not_signed_in_signs_in_first_and_changes_nothing() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        let mut stranger = office.ours.browser();
        let page = stranger.open(MANAGE, UPDATES).await;
        assert_eq!(page.host, APP);
        for button in [BEGIN, STOP, GO_ON, FINE, FINE_UNSEEN, NOT_FINE] {
            let page = presses(&mut stranger, button, "", &[(RELEASE, "release-2")]).await;
            assert_eq!((page.status, page.host.as_str()), (403, MANAGE), "{button}");
        }
        assert!(office.said().is_empty());
    });
}

/// The session ends everywhere, so the page that is still open can do nothing more, and each button says it.
#[test]
fn an_owner_who_has_signed_out_is_nobody() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        let mut owner = office.person(OWNER).await;
        let form = owner.open(MANAGE, UPDATES).await.form_id(STOP);
        owner.submits("/", control::frame::SIGN_OUT, &[]).await;
        for button in [BEGIN, STOP, GO_ON] {
            let page = presses(&mut owner, button, &form, &[(RELEASE, "release-2")]).await;
            assert_eq!((page.status, page.host.as_str()), (403, MANAGE), "{button}");
            assert!(page.text().contains("not signed in"), "{}", page.text());
            assert_eq!(page.all("a", "href"), ["/"]);
        }
        assert!(office.said().is_empty());
    });
}
