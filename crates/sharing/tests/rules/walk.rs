//! Many invented clicks, with who did what picked by a number. The rules are written here a second time, one
//! person at a time, so that a mistake has to be made twice.

use crate::stage::{ALL_STATES, Stage, all_passed, hash, uses, wish_of};
use yours_core::access::PersonAccess;
use yours_core::ids::PersonId;
use yours_core::serves::AppVersion;
use yours_core::sharing::{FactoryPart, Outcome};
use yours_core::version::{Sharing, VersionRecord};
use yours_testkit::build::{at, family, person, version, wish};

const PEOPLE: [&str; 5] = ["ana", "ben", "cleo", "olga", "otto"];
const VERSIONS: [&str; 7] = ["steps", "plan", "list", "steps-2", "layer", "twin", "main"];
const BUILDS: [&str; 3] = ["steps", "steps-2", "plan"];

/// The same number gives the same walk.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % count
    }

    fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn one_of<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

fn invented(dice: &mut Dice) -> Stage {
    let mut stage = Stage::waiting();
    stage.owners = PEOPLE.map(person).to_vec();
    stage.owners.retain(|_| !dice.one_in(4));
    for number in 0..stage.versions.len() {
        let author = person(dice.one_of(&PEOPLE));
        stage.versions[number].author = author.clone();
        stage.wish.wishes[number].author = author;
    }
    stage.wish.wishes.truncate(2 + dice.below(2));
    if dice.one_in(2) {
        stage.is_built_again();
        stage.row("steps-2").sharing = dice.one_of(&ALL_STATES);
        stage.row("steps-2").author = person(dice.one_of(&PEOPLE));
    }
    if dice.one_in(3) {
        let parent = wish(dice.one_of(&["steps", "steps-2", "plan"]));
        let layer = wish_of("layer", dice.one_of(&PEOPLE));
        stage.versions.push(VersionRecord { parent, ..layer });
    }
    if dice.one_in(3) {
        let mut twin = wish_of("twin", dice.one_of(&PEOPLE));
        twin.build = wish_of(dice.one_of(&BUILDS), "ana").build;
        stage.versions.push(twin);
    }
    if dice.one_in(3) {
        stage.row("steps").sharing = dice.one_of(&ALL_STATES);
    }
    stage.everyone.clear();
    for name in PEOPLE {
        if dice.one_in(6) {
            stage.wish.joined.insert(person(name));
        }
        let id = if dice.one_in(3) {
            dice.one_of(&VERSIONS)
        } else {
            "main"
        };
        stage.everyone.push(uses(name, id));
    }
    let mut report = all_passed(hash(dice.one_of(&BUILDS[..2])));
    if dice.one_in(6) {
        let outcome = dice.one_of(&[Outcome::Failed, Outcome::Unsure]);
        report.found.insert(dice.one_of(&FactoryPart::ALL), outcome);
    }
    stage.wish.factory = Some(report);
    if dice.one_in(3) {
        stage.is_approved_by("otto");
        let approval = stage.approval.as_mut().unwrap();
        approval.taken_back = dice.one_in(2).then(|| at(1_500));
    }
    stage
}

/// Is it a version of the shared wish, or built on one? `None`: we can't say.
fn belongs(stage: &Stage, used: &PersonAccess) -> Option<bool> {
    let mut next = used.version().clone();
    loop {
        let AppVersion::Wish(id) = next else {
            return Some(false);
        };
        let row = stage.versions.iter().find(|row| row.id == id)?;
        if row.family == family("steps") {
            return Some(true);
        }
        next = row.parent.clone();
    }
}

/// Does this person's wish or yes stand behind the build? Read from the rows, not from `involved`.
fn has_a_part(stage: &Stage, who: &PersonId, build: &str) -> bool {
    let wrote = stage.versions.iter().any(|row| {
        let is_it = row.build.as_ref().is_some_and(|it| it.hash == hash(build));
        row.author == *who && (is_it || row.family == family("steps"))
    });
    let was_named = stage.wish.wishes.iter().any(|wish| wish.author == *who);
    let row = stage.everyone.iter().find(|(person, _)| person == who);
    let is_on_it = row.is_some_and(|(_, used)| belongs(stage, used) != Some(false));
    wrote || was_named || is_on_it || stage.wish.joined.contains(who)
}

/// Nobody approves a build that contains their own wish or yes. And whoever may approve can.
#[test]
fn nobody_approves_a_build_with_their_own_wish_or_yes() {
    let (mut approved, mut only_their_own) = (0, 0);
    for number in 0..20_000 {
        let mut dice = Dice(number);
        let stage = invented(&mut dice);
        let (name, build) = (dice.one_of(&PEOPLE), dice.one_of(&BUILDS));
        let who = person(name);

        let newest = |id: &str| stage.versions.iter().find(|row| row.id == version(id));
        let is_public = |row: &&VersionRecord| row.sharing != Sharing::Private;
        let row = newest("steps-2").filter(is_public);
        let row = row.or_else(|| newest("steps").filter(is_public));
        let is_current = row.is_some_and(|row| row.id == version(build));
        let is_covered = stage
            .approval
            .as_ref()
            .is_some_and(|yes| build == "steps" && yes.taken_back.is_none());
        let can_answer = row.is_some_and(|row| match row.sharing {
            Sharing::WaitingForOwner | Sharing::OwnerRefused => true,
            Sharing::Shared => !is_covered,
            Sharing::Private | Sharing::Candidate | Sharing::InFactory | Sharing::FactoryFailed => {
                false
            }
        });
        let report = stage.wish.factory.as_ref().unwrap();
        let is_tested = report.build == hash(build)
            && report.found.values().all(|found| *found == Outcome::Passed);
        let all_else = stage.owners.contains(&who) && is_current && can_answer && is_tested;
        let has_a_part = has_a_part(&stage, &who, build);

        let answer = stage.approve(name, build);
        let expected = all_else && !has_a_part;
        assert_eq!(
            answer.is_ok(),
            expected,
            "{number}: {name}, {build}: {answer:?}\n{stage:#?}"
        );
        approved += usize::from(expected);
        only_their_own += usize::from(all_else && has_a_part);
    }
    // Without enough of both, the test would prove nothing.
    assert!(approved > 200, "{approved} approved");
    assert!(
        only_their_own > 200,
        "{only_their_own} refused for this alone"
    );
}
