//! Whoever waits for a wish sees how it goes on, without a click, and is in nobody's way.

use crate::stage::{BEN, play, settle};
use crate::town::{STEPS, Town, is, reads};
use yours_testkit::build::person;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_wishes::build::End;

/// The page is loaded again and again while somebody works on the wish. If a page worked on it, too, one of the
/// two would hear that it is running already.
#[test]
fn each_step_is_told() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        reads(&ben.sends(&page, STEPS).await, "in line, it is next");
        // The table says that they sent it 4 minutes ago.
        town.stage().clock.pass(240);
        let wish = town.made().await[0].id.clone();
        let turns = &town.porter.turns;
        turns.hold(true);
        let builder = town.program(|program| program.builder.clone());
        let work = tokio::spawn({
            let wish = wish.clone();
            async move { builder.go_on(&wish).await }
        });
        for shows in ["the test is written", "it is built"] {
            settle().await;
            assert_eq!(turns.waiting(), [STEPS], "{shows}");
            for _ in 0..3 {
                reads(&ben.opens("/").await, shows);
            }
            turns.let_go(0);
        }
        let end = work.await.unwrap();
        assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
        reads(&ben.opens("/").await, "it gets ready");
        let trials = town.program(|program| program.trials.clone());
        trials.start(&person(BEN), &wish).await.unwrap();
        is(&ben.opens("/").await, "ready");
    });
}

/// Until they stop that, or until there is something to type or to decide.
#[test]
fn a_page_loads_itself_again_only_while_they_wait() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        assert_eq!(town.loads_again(&ben, "/").await, "");
        ben.sends(&page, STEPS).await;
        assert_eq!(town.loads_again(&ben, "/").await, "10");
        assert_eq!(town.loads_again(&ben, "/?still").await, "");
        // Trouble goes away by itself, too.
        let faults = &town.stage().ledger.faults;
        faults.next(LedgerCall::Read, LedgerFault::Fails);
        assert_eq!(town.loads_again(&ben, "/").await, "10");
        assert_eq!(faults.left(), 0);
        town.builds().await;
        assert_eq!(town.loads_again(&ben, "/").await, "");
    });
}
