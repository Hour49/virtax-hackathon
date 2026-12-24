//! A first build on top of other wishes. What the app below it is comes from the ledger: the files of the main app, and
//! then the change of each build on the way. Nobody asks the machine of another wish, because it can say anything.

use super::code::{CODE, checked, code_says};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app, as_part, part};
use crate::build::{End, NewWish, No};
use crate::versions::{GONE, WRONG};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::serves::AppVersion;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{operation, release, version, wish as version_of};
use yours_testkit::run;

/// The first wish has changed a page of the main app, and the second one has made a page. The new one changes the page of
/// the first again: whoever looks only at the main app or at the build of the parent has another page there.
const FIRST: &str = "CHANGE 1\nFILE pages/home.php\nSEARCH\nhome\nREPLACE\nhome\nfirst\nEND\nDONE";
const SECOND: &str = "CHANGE 1\nNEW pages/second.php\nCONTENT\nsecond\nEND\nDONE";
/// It has what `CHECK` looks for.
const THIRD: &str =
    "CHANGE 1\nFILE pages/home.php\nSEARCH\nfirst\nREPLACE\nfirst\nMy notes\nHello\nEND\nDONE";

/// Somebody uses `second`, which stands on `first`.
pub fn on_two_wishes() -> Setup {
    on_two_wishes_with(THIRD)
}

/// The same, and this change is the answer about the code of the third one.
pub fn on_two_wishes_with(change: &str) -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, change)];
    let mut setup = Setup::new(app(), answers, honest);
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", FIRST);
    machines.add_version("second", version_of("first"), "release-1", SECOND);
    setup.fakes.nothing_is_ours();
    setup
}

pub fn third() -> NewWish {
    NewWish {
        parent: version_of("second"),
        ..wish()
    }
}

/// Every machine lies that can, each time in another way. The questions, the version and what the ledger keeps of them
/// stay the same to the letter.
#[test]
fn a_first_build_is_the_same_whatever_the_machines_say() {
    let builds = |they_lie: bool| {
        let setup = on_two_wishes();
        setup.fakes.machines.lie(they_lie);
        let made = checked(setup.start_with(third()));
        let kept = run(setup.fakes.ledger.operation(&operation("notes"))).unwrap();
        let base = run(setup.fakes.ledger.base(&release("release-1"))).unwrap();
        let asked = setup.fakes.machines.asked_for_files();
        assert_eq!(asked, [base.unwrap().point], "they lie: {they_lie}");
        (made, setup.questions(), kept)
    };
    let (made, questions, kept) = builds(false);
    // The check, the code, and what the AI decided.
    assert_eq!(questions.len(), 3);
    for question in &questions {
        let page = |name: &str| part(question, &format!("THE APP: pages/{name}.php"));
        assert_eq!(page("home"), as_part("home\nfirst\n"));
        assert_eq!(page("second"), as_part("second\n"));
        assert_eq!(page("tasks"), as_part("one\ntwo\n"));
    }
    assert_eq!(builds(true), (made, questions, kept));
}

/// The ledger says the same tomorrow, so the wish ends at once, and nobody pays for a question.
#[test]
fn a_first_build_whose_app_cannot_be_made_again_pays_for_nothing() {
    let ends = |id: &str, change: &dyn Fn(&mut VersionRecord)| {
        let setup = on_two_wishes();
        setup.fakes.machines.change_version(id, change);
        let end = setup.start_with(third());
        assert_eq!(setup.asked(), NOTHING, "{end:?}");
        assert_eq!(
            setup.record(&wish().version).state,
            WishState::NotBuilt,
            "{end:?}"
        );
        assert_eq!(setup.fakes.left(), NOTHING, "{end:?}");
        match end {
            Ok(End::No(no)) => no,
            other => panic!("{other:?}"),
        }
    };
    // An update has built the parent again. Nobody can say that of the one below it.
    assert_eq!(ends("second", &|row| row.build = None), No::Updated);
    for (what, goes) in GONE {
        let no = ends("first", &goes);
        assert!(matches!(no, No::Owner { .. }), "{what}: {no:?}");
    }
    for (what, breaks) in WRONG {
        for id in ["first", "second"] {
            let build = on_two_wishes().record(&version(id)).build.unwrap();
            let no = ends(id, &|row| breaks(row.build.as_mut().unwrap()));
            let No::Owner { why, .. } = no else {
                panic!("{what}, {id}: {no:?}")
            };
            // Nothing else says which one it is.
            assert!(why.contains(build.hash.0.as_str()), "{what}, {id}: {why}");
            assert!(!why.contains("secret"), "{what}, {id}: {why}");
        }
    }
}

/// An update tests each version with the checks of all that it stands on, each in a world of its own. So a chain has to
/// end somewhere, and it ends before anybody pays.
#[test]
fn thirty_two_wishes_can_stand_on_each_other() {
    let on = |below: usize| {
        let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
        let mut setup = Setup::new(app(), answers, honest);
        let mut parent = AppVersion::Main;
        for number in 1..=below {
            let id = format!("below-{number}");
            let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\n{id}\nEND\nDONE");
            let machines = &setup.fakes.machines;
            machines.add_version(&id, parent, "release-1", &page);
            parent = version_of(&id);
        }
        setup.fakes.nothing_is_ours();
        let end = setup.start_with(NewWish { parent, ..wish() });
        assert_eq!(setup.fakes.left(), NOTHING);
        (end, setup.asked())
    };
    let (last, _) = on(31);
    assert!(matches!(last, Ok(End::Checked(_))), "{last:?}");
    let (one_more, asked) = on(32);
    let is_for_the_owner = matches!(one_more, Ok(End::No(No::Owner { .. })));
    assert!(is_for_the_owner, "{one_more:?}");
    assert_eq!(asked, NOTHING);
}
