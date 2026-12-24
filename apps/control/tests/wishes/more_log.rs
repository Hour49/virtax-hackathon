//! What the log says when somebody has to act. The owner hears of it only here, and so does whoever runs this when a
//! store is silent.

use crate::stage::{BEN, play};
use crate::town::{CLOCK, STEPS, Town};
use crate::{Log, REASON, WHY};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::ports::model::ModelError;
use yours_core::version::WishState;
use yours_testkit::build::file;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_wishes::accept::Problem;
use yours_wishes::build::{End, Look, No};

/// Two wishes that end because something is wrong on our side: the AI can't get the app, and the new version doesn't
/// start. The second one also has to wait twice: for the AI, and for room. The answer: the ID of each, and why it ended.
async fn ends_for_the_owner(town: &Town) -> [(String, String); 2] {
    let _works = town.works();
    let mut ben = town.signs_in(BEN).await;
    let bad = file("pages/home.php", "a line without an end");
    town.outside.lie_about(bad);
    let page = ben.opens("/").await;
    ben.sends(&page, STEPS).await;
    sleep(Duration::from_secs(1)).await;

    let good = file("pages/home.php", "<h1>Home</h1>\n");
    town.outside.lie_about(good);
    let why = WHY.to_owned();
    town.model.faults.next((), ModelError::Refused { why });
    let fleet = &town.stage().fleet.faults;
    fleet.next(FleetCall::Publish, FleetFault::Full);
    fleet.next(FleetCall::Publish, FleetFault::CannotStart);
    let page = ben.opens("/").await;
    ben.sends(&page, CLOCK).await;
    sleep(Duration::from_secs(60)).await;
    assert_eq!(fleet.left(), 0);

    let made = town.made().await;
    let states: Vec<_> = made.iter().map(|wish| wish.state).collect();
    assert_eq!(states, [WishState::NotBuilt, WishState::NotBuilt]);
    let (builder, trials) =
        town.program(|program| (program.builder.clone(), program.trials.clone()));
    let not_read = match builder.look(&made[0].id).await {
        Ok(Look::Ended(End::No(No::Owner { why, .. }))) => why,
        other => panic!("{other:?}"),
    };
    let not_started = match trials.look(&made[1].author, &made[1].id).await {
        Err(Problem::Owner { why, .. }) => why,
        other => panic!("{other:?}"),
    };
    [
        (made[0].id.to_string(), not_read),
        (made[1].id.to_string(), not_started),
    ]
}

/// The program starts while the stores are silent, and then it can't read which wishes are open.
async fn starts_in_trouble(town: &Town) {
    let stage = town.stage();
    let (live, ledger) = (&stage.live.faults, &stage.ledger.faults);
    live.next(LiveCall::Everyone, LiveFault::Fails);
    town.starts_with(|_| {}).await;
    ledger.next(LedgerCall::ReadOperation, LedgerFault::Fails);
    let _works = town.works();
    sleep(Duration::from_secs(1)).await;
    assert_eq!(live.left() + ledger.left(), 0);
}

/// One warning for each, without the text of an error: it can repeat a row, or lines that the AI wrote. What kind of
/// trouble it was, the log does say.
#[test]
fn whoever_has_to_act_hears_of_it_once() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let ended = tracing::subscriber::with_default(subscriber, || {
        play(async {
            let town = Town::new().await;
            let ended = ends_for_the_owner(&town).await;
            starts_in_trouble(&town).await;
            ended
        })
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let warnings: Vec<_> = log.lines().filter(|line| line.contains("WARN")).collect();
    let [(first, _), (second, _)] = &ended;
    for (about, says) in [
        (first.as_str(), "the owner has to look at it"),
        (second, "the owner has to look at it"),
        // The step says what it was, and then whoever goes on with the wish says that it waits.
        (second, "kind=\"AI: refused the question\""),
        (second, "kind=\"it can't be built now\" seconds="),
        (second, "step=\"publish\" kind=\"fleet: no room\""),
        (second, "kind=\"fleet: no room\" seconds="),
        ("no answer from the stores", "an open yes"),
        ("wishing", "no list of the open wishes"),
    ] {
        let is_it = |line: &&&str| line.contains(about) && line.contains(says);
        let lines = warnings.iter().filter(is_it).count();
        assert_eq!(lines, 1, "{about}, {says}:\n{log}");
    }
    let reasons = ended.iter().map(|(_, why)| why.as_str());
    for why in reasons.chain([REASON, WHY]) {
        assert!(why.len() >= 6, "{why:?} says nothing");
        assert!(!log.contains(why), "{why:?} is in the log:\n{log}");
    }
}
