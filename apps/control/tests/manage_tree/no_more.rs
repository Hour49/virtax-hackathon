//! The tree never says more than the ledger. What it tells about an update is compared with what the switch did
//! with the people (`plan::people`), on the same row.

use crate::room::{MapRoom, Says, says, stands, wish_says};
use crate::stage::play;
use crate::wood::{Came, branches, build_of, by_itself, hash};
use yours_core::ports::ledger::Ledger;
use yours_core::serves::AppVersion;
use yours_core::version::{
    TestedVersion, Try, UpdateRecord, UpdateState, UsedBefore, VersionResult,
};
use yours_testkit::build::{built, epoch, person, release, update, version, wish};
use yours_updates::plan::{InUse, MOST_ROUNDS, Versions, new_update, people};

/// The author of `built(..)`. The update looks for their records too, also if they use the normal app.
const AUTHOR: &str = "pupil-1";
const FRIEND: &str = "pupil-2";

struct Switched {
    row: TestedVersion,
    /// Who used wish `a` when the switch began.
    used: &'static [&'static str],
    /// Whose records the update looked for: `used`, and the author if they are still in the school.
    asked: &'static [&'static str],
}

impl Switched {
    fn record(&self) -> UpdateRecord {
        let before = |name: &&str| {
            let version = version("a");
            let last_epoch = epoch(1);
            let before = UsedBefore {
                version,
                last_epoch,
            };
            (person(name), before)
        };
        let id = update("update-2");
        UpdateRecord {
            state: UpdateState::Done,
            cleared_up: true,
            versions: [(version("a"), self.row.clone())].into(),
            used_before: self.used.iter().map(before).collect(),
            ..new_update(id, release("release-1"), release("release-2"))
        }
    }

    /// Where the switch sent them.
    fn went(&self) -> Vec<AppVersion> {
        let a = InUse {
            parent: AppVersion::Main,
            build: hash("a"),
            people: self.asked.iter().map(|name| person(name)).collect(),
        };
        let versions = Versions::new([(version("a"), a)].into()).unwrap();
        let rows: Vec<_> = self
            .used
            .iter()
            .map(|who| (person(who), wish("a")))
            .collect();
        let went = people(&self.record(), &versions, &rows).into_iter();
        went.map(|(_, to)| to).collect()
    }

    /// What the tree says of the update, in the picture and in words.
    async fn told(&self) -> (String, String) {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.adds(&build_of("a", "a-2", "release-2")).await;
        room.ledger.save_update(&self.record()).await.unwrap();
        room.is_live("release-2");
        let page = room.tree().await;
        let past = branches(&page)[&1].past();
        let way = past.strip_prefix("release-1 made, release-2 ").unwrap();
        (way.to_owned(), wish_says(&page, 1))
    }
}

/// Every part of the test passed, and this many rounds have begun. `answers`: about whose records there is one.
fn passed(old_is_safe: bool, answers: &[(&str, &str)], rounds: u8) -> TestedVersion {
    let came = Came {
        old_is_safe: Some(old_is_safe),
        ..by_itself()
    };
    let mut row = came.row("a", "a-2");
    let last = row.tries.as_mut().map(|tries| &mut tries.last);
    let Some(Try::Built(new)) = last else {
        panic!("it has a build")
    };
    let verdict = |said: &str| serde_json::from_value(said.into()).unwrap();
    let answers = answers.iter();
    new.records_of = answers
        .map(|(who, said)| (person(who), verdict(said)))
        .collect();
    row.rounds = [(new.build.clone(), rounds)].into();
    row
}

/// The look for their records came to no end three times, so the switch left them where they were.
#[test]
fn people_without_an_answer_about_their_records_did_not_come_along() {
    play(async {
        let both: &[_] = &[AUTHOR, FRIEND];
        let one: &[_] = &[(AUTHOR, "passed")];
        for (used, answers) in [(&[AUTHOR] as &[_], &[] as &[_]), (both, one)] {
            for (is_safe, to, way) in [(true, wish("a"), "old"), (false, AppVersion::Main, "main")]
            {
                let switched = Switched {
                    row: passed(is_safe, answers, MOST_ROUNDS),
                    used,
                    asked: used,
                };
                assert_eq!(switched.went(), vec![to; used.len()]);
                let (told, words) = switched.told().await;
                assert_eq!(told, way);
                assert!(words.contains("we could not test it completely"), "{words}");
            }
        }
    });
}

/// The author can come back to the wish, so without an answer about them nobody goes.
#[test]
fn an_author_without_an_answer_counts_too_although_they_use_the_normal_app() {
    play(async {
        let switched = Switched {
            row: passed(true, &[(FRIEND, "passed")], MOST_ROUNDS),
            used: &[FRIEND],
            asked: &[AUTHOR, FRIEND],
        };
        assert_eq!(switched.went(), [wish("a")]);
        assert_eq!(switched.told().await.0, "old");
    });
}

/// Rounds are left, so nobody waited for an answer about them.
#[test]
fn an_author_who_has_left_the_school_keeps_nobody_back() {
    play(async {
        let switched = Switched {
            row: passed(true, &[(FRIEND, "passed")], 1),
            used: &[FRIEND],
            asked: &[FRIEND],
        };
        assert_eq!(switched.went(), [wish("a-2")]);
        assert_eq!(switched.told().await.0, "self");
    });
}

#[test]
fn somebody_who_left_the_wish_before_the_switch_keeps_nobody_back() {
    play(async {
        let answers = [(AUTHOR, "passed"), (FRIEND, "unsure")];
        let switched = Switched {
            row: passed(true, &answers, MOST_ROUNDS),
            used: &[AUTHOR],
            asked: &[AUTHOR],
        };
        assert_eq!(switched.went(), [wish("a-2")]);
        assert_eq!(switched.told().await.0, "self");
    });
}

/// Only the live database knows whether the switch has happened.
#[test]
fn during_the_switch_nobody_says_who_has_moved_unless_the_live_database_does() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let all = vec![stands("a", Some(VersionResult::Passed), 1)];
        room.updates(UpdateState::Switching, all).await;
        for (live, knows) in [
            (Says::This("release-1"), true),
            (Says::Fails, false),
            (Says::Hangs, false),
        ] {
            *room.script.live.lock().unwrap() = live;
            let page = room.tree().await;
            let lead = says(&page, ".lead").unwrap();
            let main = says(&page, "#main-app").unwrap();
            assert_eq!(lead.contains("Nobody has moved yet"), knows, "{lead}");
            assert_eq!(page.text().contains("on a copy"), knows, "{lead}");
            for text in [lead, main] {
                let begun = text.contains("The switch to release-2 has begun.");
                assert_eq!(begun, !knows, "{text}");
                assert_eq!(text.contains("unknown right now"), !knows, "{text}");
            }
        }
    });
}
