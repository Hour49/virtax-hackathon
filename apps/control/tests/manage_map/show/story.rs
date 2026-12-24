//! What happens in the invented school, second by second. The same second always gives the same map.

use crate::room::{
    MapRoom, Says, again, fork, main_machine, on, row, server, shared, stands, test_world,
};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::Room;
use yours_core::serves::{Serves, World};
use yours_core::text::Text;
use yours_core::version::{
    Sharing, UpdateRecord, UpdateState, VersionRecord, VersionResult, WishState,
};
use yours_testkit::build::{built, release, update, version, wish};
use yours_updates::plan::new_update;
use yours_updates::run::Stands;

const WORDS: [&str; 12] = [
    "Show me the next step first",
    "Put the homework of this week on top",
    "Bigger letters and more room",
    "Remind me one day before each test",
    "Hide what I have handed in",
    "One page for both of my children",
    "Sort the messages by class",
    "Count how many tasks are left",
    "Dark pages in the evening",
    "Show who has not handed in yet",
    "A list that I can print",
    "Colours for each subject",
];
/// When each state of the update begins.
const UPDATE: [(u64, UpdateState); 7] = [
    (6, UpdateState::Planned),
    (10, UpdateState::Copied),
    (15, UpdateState::Migrated),
    (46, UpdateState::VersionsTested),
    (50, UpdateState::Ready),
    (53, UpdateState::Switching),
    (57, UpdateState::Done),
];
/// The tests of the first wish begin, and those of the last one.
const TESTS: (u64, u64) = (17, 40);
/// So long a wish is tested.
const ONE_TEST: u64 = 5;
const CLEARED_UP: u64 = 66;

pub struct Story {
    wishes: u64,
    /// The fake clock is here.
    second: u64,
}

impl Story {
    pub fn new(wishes: u64) -> Self {
        Self { wishes, second: 0 }
    }

    /// Writes all rows as they are at this second.
    pub async fn goes_to(&mut self, room: &MapRoom, second: u64) {
        room.ours
            .stage
            .clock
            .pass(second.saturating_sub(self.second));
        self.second = self.second.max(second);
        let state = UPDATE.iter().rfind(|(from, _)| *from <= second);
        let state = state.map(|(_, state)| *state);
        let is_done = state == Some(UpdateState::Done);
        room.is_live(if is_done { "release-2" } else { "release-1" });
        for one in 1..=self.wishes {
            self.wish(room, one, second).await;
        }
        for machine in ours(second) {
            room.adds_machine(&machine).await;
        }
        if let Some(state) = state {
            let results = match state {
                UpdateState::Planned | UpdateState::Copied => vec![],
                UpdateState::Migrated
                | UpdateState::VersionsTested
                | UpdateState::Ready
                | UpdateState::Switching
                | UpdateState::Done
                | UpdateState::Stopped => (1..=self.wishes)
                    .map(|one| self.stands(one, second))
                    .collect(),
            };
            let record = UpdateRecord {
                state,
                cleared_up: second >= CLEARED_UP,
                ..new_update(update("first"), release("release-1"), release("release-2"))
            };
            room.ledger.save_update(&record).await.unwrap();
            *room.script.results.lock().unwrap() = Says::This(results);
        }
        let testing = (15..CLEARED_UP).contains(&second);
        let used: u64 = if testing { 9 } else { 7 } << 29;
        let total_bytes = 30 << 30;
        *room.script.room.lock().unwrap() = Says::This(Room {
            total_bytes,
            free_bytes: total_bytes - (8 << 30) - used,
            ..server()
        });
    }

    async fn wish(&self, room: &MapRoom, one: u64, second: u64) {
        let old = first(one);
        let result = self.stands(one, second).result;
        let is_over = second >= CLEARED_UP;
        let has_moved = second >= 57 && result == Some(VersionResult::Passed);
        let build = old.build.clone().filter(|_| !(is_over && has_moved));
        room.adds(&VersionRecord {
            build,
            ..old.clone()
        })
        .await;

        // The new build is there from its test on, also if it failed.
        if second > self.begins(one) {
            let mut new = again(&old, &format!("w-{one}-2"));
            if let Some(parent) = parent(one) {
                new.parent = wish(&format!("w-{parent}-2"));
            }
            if is_over && !has_moved {
                new.build = None;
            }
            room.adds(&new).await;
            let ends = self.begins(one) + ONE_TEST;
            let state = match second {
                second if second >= ends => MachineState::Gone,
                second if second + 2 >= ends => MachineState::Running,
                _ => MachineState::Starting,
            };
            let test = Purpose::App(Serves::Shared { version: new.id });
            let machine = row(&format!("test-{one}"), test_world(), test, state);
            room.adds_machine(&machine).await;
        }
        for machine in forks(one, second, has_moved) {
            room.adds_machine(&machine).await;
        }
    }

    fn begins(&self, one: u64) -> u64 {
        TESTS.0 + (one - 1) * (TESTS.1 - TESTS.0) / self.wishes.max(2).saturating_sub(1)
    }

    fn stands(&self, one: u64, second: u64) -> Stands {
        let begins = self.begins(one);
        let result = match one % 23 {
            8 => VersionResult::Failed,
            11 => VersionResult::NeedsPerson,
            17 => VersionResult::Unsure,
            _ => VersionResult::Passed,
        };
        let parent = parent(one).map(|parent| self.stands(parent, u64::MAX / 2).result);
        let result = match parent {
            Some(Some(parent)) if parent != VersionResult::Passed => VersionResult::ParentFailed,
            _ => result,
        };
        let result = (second >= begins + ONE_TEST).then_some(result);
        let tries = if result == Some(VersionResult::Failed) {
            3
        } else {
            1
        };
        let tries = if second >= begins { tries } else { 0 };
        stands(&format!("w-{one}"), result, tries)
    }
}

/// Every sixth or so is built on an earlier one.
fn parent(one: u64) -> Option<u64> {
    (one > 3 && matches!(one % 13, 4 | 9)).then_some(one / 4 + 2)
}

fn first(one: u64) -> VersionRecord {
    let id = format!("w-{one}");
    let words = WORDS[usize::try_from(one - 1).unwrap() % WORDS.len()];
    VersionRecord {
        words: Text::new(words).unwrap(),
        sharing: if one % 9 == 5 {
            Sharing::Shared
        } else {
            Sharing::Private
        },
        ..parent(one).map_or_else(|| built(&id), |parent| on(&id, &format!("w-{parent}")))
    }
}

/// Some sleep, some are awake, and now and then one wakes up or falls asleep. Some wishes have none.
fn forks(one: u64, second: u64, has_moved: bool) -> Vec<MachineRecord> {
    let turn = (second + one * 7) % 48;
    let state = match (one * 5 % 12, turn) {
        (0 | 7, _) => return vec![],
        (1..=4, 0..3) => MachineState::Waking,
        (1..=4, 3..30) => MachineState::Running,
        (1..=4, 30..33) => MachineState::Draining,
        (5 | 6, _) => MachineState::Running,
        _ => MachineState::Sleeping,
    };
    let make = if one % 9 == 5 { shared } else { fork };
    let old = make(&format!("fork-{one}"), &format!("w-{one}"), state);
    if !has_moved {
        return vec![old];
    }
    // A new machine for the new build, and the old one goes.
    let new = make(&format!("fork-{one}-2"), &format!("w-{one}-2"), state);
    let state = if second < 61 {
        MachineState::Retiring
    } else {
        MachineState::Gone
    };
    vec![MachineRecord { state, ..old }, new]
}

/// The main app, its database, and those of the new release.
fn ours(second: u64) -> Vec<MachineRecord> {
    let new = match second {
        0..15 => None,
        15..18 => Some(MachineState::Starting),
        _ => Some(MachineState::Running),
    };
    let old = match second {
        0..57 => MachineState::Running,
        57..61 => MachineState::Retiring,
        _ => MachineState::Gone,
    };
    let database = |id, world, state| row(id, world, Purpose::Database, state);
    let tests = if second < CLEARED_UP {
        new
    } else {
        Some(MachineState::Gone)
    };
    let mut all = vec![
        main_machine("main-1", "release-1", old),
        database("database", World::Live, MachineState::Running),
    ];
    all.extend(new.map(|state| main_machine("main-2", "release-2", state)));
    all.extend(tests.map(|state| database("test-database", test_world(), state)));
    all
}
