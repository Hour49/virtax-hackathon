//! Yes and no. Both only ask, and only the form behind the question changes something, for exactly the wish
//! that the page showed.

use crate::stage::{BEN, play};
use crate::town::{CLOCK, Person, Rows, STEPS, Town, fields, is};
use control::manage::wishes::places::unsure;
use control::manage::wishes::words::VERSION;
use serde_json::json;
use yours_core::access::Wishes;
use yours_core::formats::class_app_v1::Write;
use yours_core::ids::VersionId;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::serves::{AppVersion, World};
use yours_core::version::WishState;
use yours_testkit::build::{Visitor, extra, person, put, step};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::orders::in_every_order;

const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";

/// Ben tries `STEPS`.
async fn tried() -> (Town, Person, VersionId) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let wish = wishes(&town, &mut ben, STEPS).await;
    (town, ben, wish)
}

/// Another wish, up to its trial.
async fn wishes(town: &Town, who: &mut Person, words: &str) -> VersionId {
    let page = who.opens("/").await;
    who.sends(&page, words).await;
    town.builds().await;
    town.made().await.pop().unwrap().id
}

/// The first page says "Ready", so somebody can come to a decision, and nothing has happened yet.
#[test]
fn only_the_form_decides() {
    play(async {
        for (question, asks, then) in [
            (YES, "yes?", "their own app"),
            (NO, "no?", "the trial is over"),
        ] {
            let (town, mut ben, wish) = tried().await;
            let before = town.rows().await;
            is(&ben.opens("/").await, "ready");
            let again = format!("/?again={wish}");
            let paths = ["/?still", "/?app", &again, "/wish", "/use", YES, NO];
            for path in paths {
                ben.opens(path).await;
                assert_eq!(town.rows().await, before, "{path}");
            }
            let page = ben.opens(question).await;
            is(&page, asks);
            is(&ben.presses(&page, question).await, then);
            let row = town.row(BEN).await;
            let (uses, state) = match question {
                YES => (AppVersion::Wish(wish.clone()), WishState::Accepted),
                _ => (AppVersion::Main, WishState::Refused),
            };
            assert_eq!((row.version(), row.stored_trial()), (&uses, None));
            assert_eq!(town.version(&wish).await.state, state);
        }
    });
}

/// The page was open since yesterday. In another tab they said no, and now they try something else.
#[test]
fn an_old_page_decides_nothing_newer() {
    play(async {
        for old in [YES, NO] {
            let (town, mut ben, _) = tried().await;
            let page = ben.opens(old).await;
            let no = ben.opens(NO).await;
            ben.presses(&no, NO).await;
            let newer = wishes(&town, &mut ben, CLOCK).await;
            let before = town.rows().await;
            // The page then shows what is true.
            is(&ben.presses(&page, old).await, "ready");
            assert_eq!(town.rows().await, before, "{old}");
            // The field for the deed names the wish, so another one in the form is no way around it.
            let mut fields = fields(&page, old, None);
            for (_, value) in fields.iter_mut().filter(|(name, _)| name == VERSION) {
                newer.as_str().clone_into(value);
            }
            let request = ben.form(old, &fields);
            assert_eq!(ben.browser.send(request).await.status, 403, "{old}");
            assert_eq!(town.rows().await, before, "{old}");
        }
    });
}

#[test]
fn the_first_answer_counts() {
    play(async {
        for (first, second, shows) in [
            (YES, NO, "their own app"),
            (NO, YES, "the trial is over"),
            (YES, YES, "their own app"),
            (NO, NO, "the trial is over"),
        ] {
            let (town, mut ben, _) = tried().await;
            let pages = [ben.opens(first).await, ben.opens(second).await];
            is(&ben.presses(&pages[0], first).await, shows);
            let decided = town.rows().await;
            is(&ben.presses(&pages[1], second).await, shows);
            assert_eq!(town.rows().await, decided, "{first}, then {second}");
        }
    });
}

/// Two tabs, and both answers are on their way.
#[test]
fn yes_and_no_at_the_same_time_give_one_answer() {
    in_every_order(|order| {
        play(async {
            let (town, mut ben, wish) = tried().await;
            let mut requests = Vec::new();
            for answer in [YES, NO] {
                let page = ben.opens(answer).await;
                requests.push(ben.form(answer, &fields(&page, answer, None)));
            }
            let both = requests.try_into().unwrap();
            let answers = town.both(order, both).await;
            assert_eq!(answers.map(|page| page.status), [303, 303]);
            let shows = if *town.row(BEN).await.version() == AppVersion::Main {
                "the trial is over"
            } else {
                "their own app"
            };
            is(&ben.opens("/").await, shows);
            let state = town.version(&wish).await.state;
            let expected = match shows {
                "their own app" => WishState::Accepted,
                _ => WishState::Refused,
            };
            assert_eq!(state, expected);
        });
    });
}

/// A yes to something that nobody has tested would be a yes to a promise that we didn't make.
#[test]
fn a_yes_comes_after_what_was_not_tested() {
    play(async {
        let (town, mut ben, wish) = tried().await;
        let trials = town.program(|program| program.trials.clone());
        let trying = trials.trying(&person(BEN)).await.unwrap().unwrap();
        let change = town.version(&wish).await.build.unwrap().change;
        let missed = unsure(&change, &trying);
        assert_eq!(trying.not_noticed.len(), 1);
        let (first, question) = (ben.opens("/").await, ben.opens(YES).await);
        for page in [&first, &question] {
            let text = page.text();
            assert!(!missed.places.is_empty() && !missed.parts.is_empty());
            for told in missed.places.iter().chain(&missed.parts) {
                assert!(text.contains(told), "{told:?} is not in {text}");
            }
        }
        // What the AI says about its own test is no reason for a yes, so only the first page has it.
        assert!(first.text().contains(&trying.says), "{}", first.text());
        assert!(!question.text().contains(&trying.says));
        // The first page leads to the question, and never past it.
        let forms = format!("form[action=\"{YES}\"]");
        assert_eq!(first.all(&forms, "method"), [""; 0]);
        assert_eq!(first.all(&format!("a[href=\"{YES}\"]"), "href").len(), 1);
    });
}

/// Something stands in the way, and then it is gone. The question stays, so nobody has to look for it again.
#[test]
fn trouble_is_said_above_the_question() {
    type Act = fn(&Town);
    let closes: Act = |town| {
        yours_testkit::run(town.stage().live.close_gate(&World::Live)).unwrap();
    };
    let opens: Act = |town| {
        yours_testkit::run(town.stage().live.open_gate(&World::Live)).unwrap();
    };
    let fails: Act = |town| {
        let faults = &town.stage().live.faults;
        faults.next(LiveCall::ChangeAccess, LiveFault::Fails);
    };
    let nothing: Act = |_| {};
    play(async {
        for (answer, begins, says, ends, then) in [
            (YES, closes, "yes, but an update", opens, "their own app"),
            (YES, fails, "yes, but trouble", nothing, "their own app"),
            (NO, closes, "no, but an update", opens, "the trial is over"),
            (NO, fails, "no, but trouble", nothing, "the trial is over"),
        ] {
            let (town, mut ben, _) = tried().await;
            let question = ben.opens(answer).await;
            let before = town.rows().await;
            begins(&town);
            let page = ben.presses(&question, answer).await;
            is(&page, says);
            assert_eq!(town.rows().await, before, "{says}");
            ends(&town);
            is(&ben.presses(&page, answer).await, then);
        }
    });
}

/// 1,000 records for each wish. They can make room in the trial and say yes again.
#[test]
fn too_many_records_are_told_and_the_trial_goes_on() {
    play(async {
        let (town, mut ben, wish) = tried().await;
        let live = &town.stage().live;
        let family = town.version(&wish).await.family.to_string();
        let save = async |visitor: Visitor, write: Write, form: &str| {
            let visitor = visitor.sends(form);
            let arrived = visitor.arrive();
            let saved = live.save(&arrived, step(1), &write, visitor.now).await;
            saved.unwrap();
        };
        // The app that they use now goes on saving for the same wish, as one that was built again does.
        let wishes = Wishes {
            own: Some(yours_testkit::build::family(&family)),
            inherited: vec![],
        };
        let now = Visitor {
            wishes,
            ..Visitor::new(BEN)
        };
        for number in 0..999 {
            let key = format!("old-{number}");
            save(now.clone(), put(&family, &key, json!(true)), &key).await;
        }
        let epoch = town.row(BEN).await.stored_trial().unwrap().epoch;
        let trial = Visitor::new(BEN).on(wish.as_str(), &family, epoch);
        // Each of the two finds room. A yes would put both together.
        save(trial.clone(), put(&family, "new", json!(true)), "new").await;
        save(now, put(&family, "meanwhile", json!(true)), "meanwhile").await;

        let question = ben.opens(YES).await;
        let before = town.rows().await;
        let page = ben.presses(&question, YES).await;
        is(&page, "yes, but too many records");
        assert_eq!(town.rows().await, before);
        save(trial, Write::DeleteExtra(extra(&family, "new")), "less").await;
        is(&ben.presses(&page, YES).await, "their own app");
    });
}

#[test]
fn without_a_trial_there_is_nothing_to_decide() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let nothing: Rows = town.rows().await;
        for question in [YES, NO] {
            is(&ben.opens(question).await, "no wish, a pupil");
        }
        let page = ben.opens("/").await;
        is(&ben.sends(&page, STEPS).await, "in line, it is next");
        for question in [YES, NO] {
            is(&ben.opens(question).await, "in line, it is next");
        }
        assert_eq!(town.rows().await.people, nothing.people);
        // "There is no trial" would be a guess.
        town.builds().await;
        for question in [YES, NO] {
            for call in [LedgerCall::Read, LedgerCall::ReadOperation] {
                let faults = &town.stage().ledger.faults;
                faults.next(call, LedgerFault::Fails);
                let page = ben.opens(question).await;
                is(&page, "no answer from the stores");
                assert_eq!(faults.left(), 0, "{call:?}");
            }
        }
    });
}
