//! Invented wishes and what each update did with them. The same names always give the same page.

use crate::room::{MapRoom, Says, fork, shared, stands, without_build};
use crate::wood::{Came, build_of, by_itself, by_the_ai, failed, without_a_try};
use std::collections::BTreeMap;
use yours_core::machine::MachineState;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::{TestedVersion, UpdateState, VersionRecord, VersionResult as R};
use yours_testkit::build::wish;

pub struct Life {
    words: &'static str,
    /// The release it was made on.
    born: u8,
    /// What each update after that did. `s`: by itself, `1` to `3`: by the AI with this try, `o`: kept the old
    /// version, `d`: the same because a page looks different, `p`: the same because of its parent, `m`: the
    /// normal app, `?`: came along and nobody wrote down how.
    past: String,
    /// The number of the wish that it is built on, or 0.
    parent: usize,
    people: usize,
    /// `a` for each machine that is awake, `z` for each that sleeps.
    machines: &'static str,
}

impl Life {
    pub fn before_any_update(self) -> Self {
        Self {
            past: String::new(),
            ..self
        }
    }
}

fn life(
    words: &'static str,
    (born, past): (u8, &str),
    parent: usize,
    people: usize,
    machines: &'static str,
) -> Life {
    Life {
        words,
        born,
        past: past.to_owned(),
        parent,
        people,
        machines,
    }
}

pub fn film() -> Vec<Life> {
    vec![
        life(
            "Show me who has missed two deadlines in a row",
            (1, "1"),
            0,
            1,
            "a",
        ),
        life(
            "Split long tasks into steps that I can tick off",
            (1, "o"),
            0,
            1,
            "a",
        ),
        life("Bigger letters and more room", (1, "s"), 0, 1, "z"),
    ]
}

pub fn twelve() -> Vec<Life> {
    vec![
        life(
            "Show me who has missed two deadlines in a row",
            (1, "1ss1"),
            0,
            1,
            "a",
        ),
        life(
            "Split long tasks into steps that I can tick off",
            (1, "o2ss"),
            0,
            24,
            "aa",
        ),
        life("Show me only the next step", (3, "ss"), 2, 1, "z"),
        life("Let me add a step of my own", (4, "3"), 2, 1, "a"),
        life(
            "One page with everything for this week",
            (1, "s1ss"),
            0,
            11,
            "a",
        ),
        life("And the same for my other child", (3, "sd"), 5, 1, "z"),
        life("Say \"tomorrow\" and not the date", (2, "sss"), 0, 1, "z"),
        life(
            "Put away the messages I have dealt with",
            (2, "1o2"),
            0,
            1,
            "a",
        ),
        life("Warn me of two deadlines on one day", (3, "1m"), 0, 1, ""),
        life("Start a new task from an old one", (3, "ss"), 0, 1, "z"),
        life("Put what I handed in at the bottom", (4, "s"), 0, 1, "a"),
        life("A page of its own for each pupil", (5, ""), 0, 1, "a"),
    ]
}

/// The worst for the room at the ends of the branches.
pub fn long_words() -> Vec<Life> {
    const LONG: &str = "Whenever somebody in my class hands in something that is late, show me their name, the \
                        task and how many days it took them";
    let long = |one| Life {
        words: LONG,
        people: 24,
        ..one
    };
    twelve().into_iter().map(long).collect()
}

/// `releases`: so many there were. Later wishes are made on later ones, some are shared, and others are built on
/// those.
pub fn many(wishes: usize, releases: u8) -> Vec<Life> {
    let mut seed = 7_u64;
    let mut below = |most: usize| {
        seed = (seed * 16_807) % 2_147_483_647;
        usize::try_from(seed).unwrap() % most
    };
    let mut all: Vec<Life> = vec![];
    for at in 0..wishes {
        let born = 1 + u8::try_from(at * usize::from(releases) / wishes).unwrap();
        let is_shared = at % 23 == 3;
        let roots = all.iter().enumerate();
        let roots = roots.filter(|(_, one)| one.people > 1 && one.born < born);
        let roots: Vec<_> = roots.map(|(at, _)| at).collect();
        let is_twig = !is_shared && !roots.is_empty() && below(100) < 17;
        let parent = is_twig.then(|| roots[below(roots.len())]);
        let past = (born + 1..=releases).map(|release| {
            let of_the_parent = parent.map(|parent| {
                let parent = &all[parent];
                parent.past.as_bytes()[usize::from(release - parent.born - 1)]
            });
            match below(1000) {
                _ if of_the_parent.is_some_and(|way| b"omdp".contains(&way)) => 'p',
                // If it stayed behind alone, the old build of its parent would have to be kept for it.
                860.. if parent.is_some() => 's',
                0..550 => 's',
                550..770 => '1',
                770..860 => '2',
                860..900 => '3',
                900..955 => 'o',
                955..975 => 'd',
                _ => 'm',
            }
        });
        let past: String = past.collect();
        let people = if is_shared { 6 + below(50) } else { 1 };
        let machines = match below(100) {
            _ if is_shared => "a",
            0..30 => "a",
            30..75 => "z",
            _ => "",
        };
        let parent = parent.map_or(0, |parent| parent + 1);
        all.push(life(
            "A wish that somebody made",
            (born, &past),
            parent,
            people,
            machines,
        ));
    }
    all
}

/// All builds of a wish by its place and the release, as they are given out.
type Builds = BTreeMap<(usize, u8), String>;

/// `live`: this release is live. `next`: how each wish stands in the update to the one after it: `.` waits, `t`
/// is tested, `u` is unsure, and the rest as in `past`. `people` use the normal app.
pub async fn room(all: &[Life], live: u8, next: Option<&str>, people: usize) -> MapRoom {
    let room = MapRoom::new().await;
    let mut builds = Builds::new();
    let mut updates = BTreeMap::<u8, Vec<(String, TestedVersion)>>::new();
    for (at, one) in (1..).zip(all) {
        for row in lives(at, one, &mut builds, &mut updates) {
            room.adds(&row).await;
        }
    }
    for to in 2..=live {
        let rows = updates.remove(&to).unwrap_or_default();
        let rows = rows.iter().map(|(old, row)| (old.as_str(), row.clone()));
        room.went_to(to, rows.collect()).await;
    }
    room.is_live(format!("release-{live}").leak());
    let mut uses = vec![(AppVersion::Main, people)];
    for (at, one) in (1..).zip(all) {
        let id = &builds[&(at, live)];
        uses.push((wish(id), one.people));
        for (nth, machine) in one.machines.chars().enumerate() {
            let state = if machine == 'a' {
                MachineState::Running
            } else {
                MachineState::Sleeping
            };
            let make = if one.people > 1 { shared } else { fork };
            room.adds_machine(&make(&format!("m-{id}-{nth}"), id, state))
                .await;
        }
    }
    *room.script.people.lock().unwrap() = Says::This(uses);
    if let Some(next) = next {
        let now = (1..=all.len()).map(|at| builds[&(at, live)].as_str());
        grows(&room, now.zip(next.chars()), live + 1).await;
    }
    room
}

/// The rows of one wish, and what each update wrote down about it.
fn lives(
    at: usize,
    one: &Life,
    builds: &mut Builds,
    updates: &mut BTreeMap<u8, Vec<(String, TestedVersion)>>,
) -> Vec<VersionRecord> {
    let first = format!("w{at}");
    let row = |id: &str, release: u8, builds: &Builds| VersionRecord {
        words: Text::new(one.words).unwrap(),
        parent: match one.parent {
            0 => AppVersion::Main,
            parent => wish(&builds[&(parent, release)]),
        },
        ..build_of(&first, id, &format!("release-{release}"))
    };
    let mut rows = vec![row(&first, one.born, builds)];
    builds.insert((at, one.born), first.clone());
    for (release, way) in (one.born + 1..).zip(one.past.chars()) {
        let old = builds[&(at, release - 1)].clone();
        let new = format!("{first}r{release}");
        let on = (one.parent > 0).then(|| &*builds[&(one.parent, release)].clone().leak());
        let came = match way {
            's' => Some(by_itself()),
            '1'..='3' => Some(by_the_ai(way as u8 - b'0')),
            '?' => Some(Came {
                how: None,
                ..by_itself()
            }),
            'o' => Some(failed(true)),
            'm' => Some(failed(false)),
            'd' => Some(Came {
                but: vec![("comparison", "looks_different")],
                old_is_safe: Some(true),
                ..by_itself()
            }),
            _ => None,
        };
        let tested = match came {
            Some(came) => Came { on, ..came }.row(&old, &new),
            None => without_a_try(&old, true),
        };
        updates
            .entry(release)
            .or_default()
            .push((old.clone(), tested));
        let now = if "s123?".contains(way) {
            rows = rows.iter().map(without_build).collect();
            rows.push(row(&new, release, builds));
            new
        } else {
            old
        };
        builds.insert((at, release), now);
    }
    rows
}

/// An update to this release is going on.
async fn grows(room: &MapRoom, wishes: impl Iterator<Item = (&str, char)>, to: u8) {
    let (mut results, mut rows) = (vec![], vec![]);
    for (id, way) in wishes {
        let (result, tries) = match way {
            's' => (Some(R::Passed), 1),
            '1'..='3' => (Some(R::Passed), way as u8 - b'0'),
            'o' => (Some(R::Failed), 3),
            'd' => (Some(R::NeedsPerson), 1),
            'p' => (Some(R::ParentFailed), 0),
            'u' => (Some(R::Unsure), 1),
            't' => (None, 1),
            _ => (None, 0),
        };
        results.push(stands(id, result, tries));
        let came = match way {
            's' => by_itself(),
            '1'..='3' => by_the_ai(tries),
            _ => continue,
        };
        rows.push((id, came.row(id, &format!("{id}-next"))));
    }
    *room.script.results.lock().unwrap() = Says::This(results);
    room.went(to, UpdateState::Migrated, false, rows).await;
}
