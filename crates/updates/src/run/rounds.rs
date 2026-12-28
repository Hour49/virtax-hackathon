//! One round of tests of a new build: everything that has no answer yet, until something fails.

use super::Updates;
use super::asking::{
    Blame, Failed, NoAnswer, Numbered, Question, Says, TOO_SLOW, blame, in_time, numbered,
    without_the_wish,
};
use super::look::Begun;
use super::new_app::{owner_checks, worlds_of_the_owner};
use super::record::{Going, Halt, not_now};
use super::tries::{build_of, made_by};
use super::worlds::{App, Data, NoWorld, Wanted, people_of};
use crate::plan::{Event, VersionEvent, rounds};
use std::collections::BTreeSet;
use yours_core::formats::Route;
use yours_core::formats::check::Check;
use yours_core::ids::{BuildHash, FamilyId, Hash, PersonId, ReleaseId, VersionId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::kept_pages::SideBySide;
use yours_core::ports::updates::{Compared, NewRelease, OnePerson, Worlds};
use yours_core::ports::versions::{CheckError, CheckRun, LastFailure, TEXT_FIELD};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{NotSeen, Part, Try, UpdateRecord, Verdict, VersionRecord};

/// What `plan::work` asks for.
pub(super) struct Round {
    pub version: VersionId,
    pub build: BuildHash,
    pub parts: BTreeSet<Part>,
    pub records_of: BTreeSet<PersonId>,
}

/// The versions that are compared, and what the new one has to pass.
struct Sides {
    release: NewRelease,
    old: VersionRecord,
    new: VersionRecord,
    /// Of the versions that it is built on.
    inherited: Vec<Question>,
}

/// A verdict, and why it is no pass. `Unsure` with a reason: only the tested version gave no answer, and
/// this is where.
type Found = (Verdict, Option<LastFailure>);

/// The comparison has them at the same time, and no piece of an update needs more. `begin` asks for this room.
pub(super) const MOST_WORLDS: usize = 5;

/// It stands in the place of an address that the owner did not write down.
const NOT_IN_THE_LIST: &str = "/a-page-that-is-not-in-the-owners-list";

/// Each wish was written and tested alone, so it may hide what the next check looks for. The owner's checks are written to
/// go together, and the plain new app has passed them so.
fn each_alone<'a>(data: &'a Data<'a>, checks: &'a [Question]) -> Vec<(&'a Data<'a>, Numbered<'a>)> {
    let checks = numbered(checks).into_iter();
    checks.map(|one| (data, vec![one])).collect()
}

/// Most tests run in a copy of the live data, so a page there is about real people: what it showed, and what
/// its address asked for, is not stored and never gets to the AI. The step and the reason stay, and the page
/// if the owner wrote it down: a version chooses its own addresses, and could put a word of a page there.
fn without_page_text(why: LastFailure, known_pages: &BTreeSet<String>) -> LastFailure {
    let LastFailure::CheckFailed(mut failure) = why else {
        return why;
    };
    let seen = &mut failure.observed;
    seen.text = String::new();
    seen.truncated = false;
    let path = seen.path.as_str().split('?').next().unwrap_or_default();
    let is_known = known_pages.contains(path);
    match Route::new(if is_known { path } else { NOT_IN_THE_LIST }) {
        Ok(path) => seen.path = path,
        // It can't happen: both are routes. If it does, the address stays here.
        Err(_) => return other_test(format!("its own check failed: {:?}", failure.reason)),
    }
    LastFailure::CheckFailed(failure)
}

pub(super) fn other_test(why: impl Into<String>) -> LastFailure {
    let why = why.into();
    LastFailure::OtherTest { why }
}

/// "We don't know", if the check can't be used, or if what runs there is a wish: it can keep its own
/// machine from starting. The main app does not do that. A database change that fails here has worked for
/// the plain new app, so it is not the fault of a version either.
pub(super) fn unsure_without(error: NoWorld) -> Result<Found, Halt> {
    match error {
        NoWorld::NobodyThere { .. }
        | NoWorld::CannotStart {
            serves: Serves::Shared { .. } | Serves::Private { .. },
            ..
        }
        | NoWorld::NotReady {
            serves: Serves::Shared { .. } | Serves::Private { .. },
        } => Ok((Verdict::Unsure, None)),
        NoWorld::NotStarted {
            serves: Serves::Shared { .. } | Serves::Private { .. },
            ..
        } => Err(Halt::Unclear(error.to_string())),
        NoWorld::CannotStart { .. }
        | NoWorld::NotReady { .. }
        | NoWorld::NotStarted { .. }
        | NoWorld::DatabaseChange { .. }
        | NoWorld::Ours { .. } => Err(not_now(error)),
    }
}

/// The words of the check runner are for the owner, in the log. The next try gets a sentence that is always
/// the same.
fn not_typed(why: &str) -> LastFailure {
    tracing::info!(
        why,
        "a check had to type into something that is no text field"
    );
    other_test(TEXT_FIELD)
}

fn found_by(error: CheckError) -> Result<Found, Halt> {
    // The look at the plain new app doesn't ask for the same, so it would find nothing and blame the version.
    if let CheckError::NotBegun(error) = error {
        return Err(not_now(error));
    }
    match blame(error) {
        Blame::TheCode { why } => Ok((Verdict::Failed, Some(not_typed(&why)))),
        Blame::Nobody { .. } | Blame::TheCheck { .. } => Ok((Verdict::Unsure, None)),
        Blame::Us { why } => Err(Halt::Unclear(why)),
    }
}

fn name_of(part: Part) -> &'static str {
    match part {
        Part::OwnCheck => "its own check",
        Part::ParentChecks => "the check of a wish that it is built on",
        Part::OwnerChecks | Part::Comparison => "the owner's check",
    }
}

fn why_silent(part: Part, silent: NoAnswer) -> LastFailure {
    if part == Part::OwnCheck {
        return LastFailure::CheckFailed(silent.failure);
    }
    let (what, place) = (name_of(part), silent.place());
    other_test(format!("{what} got no answer: {place}"))
}

fn why_failed(part: Part, failed: Failed) -> LastFailure {
    let what = name_of(part);
    match failed {
        Failed::AtStep { failure, .. } if part == Part::OwnCheck => {
            LastFailure::CheckFailed(failure)
        }
        // What the page showed is only for the wish whose check it is.
        Failed::AtStep { failure, .. } => {
            other_test(format!("{what} failed: {:?}", failure.reason))
        }
        Failed::NotTyped { why } => not_typed(&why),
    }
}

fn found_in(going: &Going, id: &VersionId, part: Part) -> Option<Verdict> {
    let tries = going.record.versions.get(id)?.tries.as_ref()?;
    match &tries.last {
        Try::Built(new) => new.found.get(&part).copied(),
        Try::Running | Try::NotUsable => None,
    }
}

fn app_of(row: &VersionRecord) -> Result<App, Halt> {
    Ok(App {
        point: build_of(row)?.clean_point.clone(),
        serves: Serves::Shared {
            version: row.id.clone(),
        },
    })
}

impl Updates {
    pub(super) async fn round(&self, going: &mut Going, round: &Round) -> Result<(), Halt> {
        let number = rounds(&going.record, &round.version, &round.build) + 1;
        let ended = self.tests(going, round, number).await;
        let begun = Begun {
            version: &round.version,
            made: None,
            given_back: VersionEvent::RoundGivenBack {
                build: round.build.clone(),
                round: number,
            },
        };
        self.settle(going, begun, ended).await
    }

    async fn tests(&self, going: &mut Going, round: &Round, number: u8) -> Result<(), Halt> {
        let begins = VersionEvent::TestsBegin {
            build: round.build.clone(),
            round: number,
        };
        let begins = Event::Version(round.version.clone(), begins);
        self.tell(going, &[begins]).await.map_err(not_now)?;

        let sides = self.sides(going, &round.version).await?;
        let goes_on = self.checks(going, round, &sides).await?;
        let goes_on = goes_on && self.comparison(going, round, &sides).await?;
        if goes_on {
            self.records(going, round, &sides).await?;
        }
        Ok(())
    }

    async fn sides(&self, going: &Going, id: &VersionId) -> Result<Sides, Halt> {
        let new = going.record.versions.get(id);
        let tries = new.and_then(|row| row.tries.as_ref());
        let tries = tries.ok_or_else(|| Halt::NotNow("no try has begun".to_owned()))?;
        let new = made_by(&going.record.id, id, tries).map_err(not_now)?;
        let (old, new) = (self.row(id).await?, self.row(&new).await?);
        // Up the new versions: the check of each one fits the new release.
        let (mut inherited, mut above) = (Vec::new(), new.parent.clone());
        while let AppVersion::Wish(id) = above {
            let row = self.row(&id).await?;
            inherited.push(Question {
                check: build_of(&row)?.check.to_run().clone(),
                wish: Some(row.family),
            });
            above = row.parent;
        }
        Ok(Sides {
            release: self.release(&going.record.to).await?,
            new,
            old,
            inherited,
        })
    }

    /// `false`: it failed, and nothing else is asked.
    async fn note(
        &self,
        going: &mut Going,
        round: &Round,
        events: impl IntoIterator<Item = VersionEvent>,
        why: Option<LastFailure>,
    ) -> Result<bool, Halt> {
        let id = &round.version;
        let events = events.into_iter();
        let mut events: Vec<_> = events
            .map(|event| Event::Version(id.clone(), event))
            .collect();
        let tries = going.record.versions.get(id);
        let number = tries.and_then(|row| Some(row.tries.as_ref()?.number));
        let fails = why.is_some();
        if let (Some(number), Some(why)) = (number, why) {
            let failed = VersionEvent::TryFails { number, why };
            events.push(Event::Version(id.clone(), failed));
        }
        self.tell(going, &events).await.map_err(not_now)?;
        Ok(!fails)
    }

    async fn found(
        &self,
        going: &mut Going,
        round: &Round,
        part: Part,
        (verdict, why): Found,
    ) -> Result<bool, Halt> {
        if verdict == Verdict::Unsure {
            self.server_is_quick(going).await?;
        }
        let why = why.map(|why| without_page_text(why, &self.parts.known_pages));
        let build = round.build.clone();
        if let (Verdict::Unsure, Some(why)) = (verdict, &why) {
            let why = why.clone();
            let silent = VersionEvent::Silent { build, part, why };
            self.note(going, round, [silent], None).await?;
            // The plan knows whether an earlier round ended in the same place.
            return Ok(found_in(going, &round.version, part) != Some(Verdict::Failed));
        }
        let event = VersionEvent::Found {
            build,
            part,
            verdict,
        };
        self.note(going, round, [event], why).await
    }

    /// Its own check, also without the wish, then those of the versions that it is built on, then the owner's. Each
    /// answer is stored at once, so nothing is asked twice.
    async fn checks(&self, going: &mut Going, round: &Round, sides: &Sides) -> Result<bool, Halt> {
        let own = vec![Question {
            check: build_of(&sides.new)?.check.to_run().clone(),
            wish: Some(sides.new.family.clone()),
        }];
        let owners = owner_checks(&sides.release);
        // The checks of wishes were frozen on the invented school. On live data, somebody else's task can fail them.
        let school = Data::School(self.school(&going.record.to).await?);
        let live = Data::Changed(&sides.release);
        for (part, worlds) in [
            (Part::OwnCheck, each_alone(&school, &own)),
            (Part::ParentChecks, each_alone(&school, &sides.inherited)),
            (
                Part::OwnerChecks,
                worlds_of_the_owner(&school, &live, &owners),
            ),
        ] {
            if !round.parts.contains(&part) {
                continue;
            }
            let mut says = Says::Passed;
            for (data, asked) in &worlds {
                let next = self.in_a_fresh_world(going, sides, data, asked);
                says = says.and(next.await?);
                if matches!(says, Says::Failed(_)) {
                    break;
                }
            }
            let found = match says {
                Says::Passed if part == Part::OwnCheck => {
                    (self.its_check_proves_something(going, sides).await?, None)
                }
                Says::Passed => (Verdict::Passed, None),
                Says::Silent(silent) => (Verdict::Unsure, Some(why_silent(part, silent))),
                Says::TooSlow => {
                    let why = other_test(format!("{} {TOO_SLOW}", name_of(part)));
                    (Verdict::Unsure, Some(why))
                }
                Says::NoCheck { .. } | Says::Unsure { .. } => (Verdict::Unsure, None),
                Says::Failed(failed) => (Verdict::Failed, Some(why_failed(part, failed))),
            };
            if !self.found(going, round, part, found).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn in_a_fresh_world(
        &self,
        going: &Going,
        sides: &Sides,
        data: &Data<'_>,
        asked: &[(usize, &Question)],
    ) -> Result<Says, Halt> {
        let wanted = Wanted {
            app: app_of(&sides.new)?,
            people: people_of(asked.iter().map(|(_, one)| &one.check)),
            data: data.clone(),
        };
        let world = match self.world(&going.record, &wanted).await {
            Ok(world) => world,
            Err(error) => {
                let why = error.to_string();
                unsure_without(error)?;
                return Ok(Says::Unsure { why });
            }
        };
        let says = self.ask(&world, asked).await;
        self.drop_worlds(&[world]).await.map_err(not_now)?;
        says.map_err(Halt::Unclear)
    }

    /// Its own check has passed. In the app that it is built on, the same check has to fail: the release can do
    /// by itself now what the check looks for. No answer there says nothing about the version, so no try fails
    /// for it.
    async fn its_check_proves_something(
        &self,
        going: &Going,
        sides: &Sides,
    ) -> Result<Verdict, Halt> {
        let check = build_of(&sides.new)?.check.to_run();
        let asked = (check, &sides.new.family);
        let ran = self.run_without(&going.record, &sides.new.parent, asked);
        let ran = ran.await?;
        Ok(ran.map_or(Verdict::Unsure, |run| without_the_wish(&run, check)))
    }

    /// The check of a wish in the new app that its version is built on, so without the wish, in a world of its own with the
    /// invented school. Before a try and after the build it is asked in the same place. `None`: no clear answer, also if the
    /// time was over.
    pub(super) async fn run_without(
        &self,
        record: &UpdateRecord,
        parent: &AppVersion,
        (check, wish): (&Check, &FamilyId),
    ) -> Result<Option<CheckRun>, Halt> {
        let wanted = Wanted {
            app: self.app_without(parent, &record.to).await?,
            people: people_of([check]),
            data: Data::School(self.school(&record.to).await?),
        };
        let world = match self.world(record, &wanted).await {
            Ok(world) => world,
            Err(error) => return unsure_without(error).map(|_| None),
        };
        let run = self.parts.checks.run(check, Some(wish), &world);
        let ran = in_time(&*self.parts.clock, run).await;
        self.drop_worlds(&[world]).await.map_err(not_now)?;
        let Some(ran) = ran else {
            return Ok(None);
        };
        match ran.map_err(blame) {
            Ok(run) => Ok(Some(run)),
            Err(Blame::TheCode { .. } | Blame::Nobody { .. } | Blame::TheCheck { .. }) => Ok(None),
            Err(Blame::Us { why }) => Err(match parent {
                // Only the plain new app ran there.
                AppVersion::Main => Halt::NotNow(why),
                AppVersion::Wish(_) => Halt::Unclear(why),
            }),
        }
    }

    /// The app that a version is built on, before and after the update.
    async fn app_without(&self, parent: &AppVersion, release: &ReleaseId) -> Result<App, Halt> {
        match parent {
            AppVersion::Wish(parent) => app_of(&self.row(parent).await?),
            AppVersion::Main => {
                let point = self.base(release).await?;
                let missing = || Halt::NotNow(format!("the release {release} has no base"));
                Ok(App {
                    point: point.ok_or_else(missing)?,
                    serves: Serves::Everyone {
                        release: release.clone(),
                    },
                })
            }
        }
    }

    async fn comparison(
        &self,
        going: &mut Going,
        round: &Round,
        sides: &Sides,
    ) -> Result<bool, Halt> {
        if !round.parts.contains(&Part::Comparison) {
            return Ok(true);
        }
        // A step of the one is the same step of the other, by the same person. Only its labels can differ.
        let checks =
            [&sides.old, &sides.new].map(|row| build_of(row).map(|build| build.check.to_run()));
        let [old_check, new_check] = checks;
        let checks = [old_check?, new_check?];
        let mut people = people_of(checks);
        let author = &sides.old.author;
        // Somebody who has left can't use it, and no version needs its author.
        let access = self.parts.live.access(&World::Live, author).await;
        if access.map_err(not_now)?.is_some() && !people.contains(author) {
            people.push(author.clone());
            people.sort();
        }
        let wanted = |app, data| Wanted {
            app,
            people: people.clone(),
            data,
        };
        let changed = Data::Changed(&sides.release);
        let old = self.app_without(&sides.old.parent, &going.record.from);
        let old = old.await?;
        let new = self.app_without(&sides.new.parent, &going.record.to);
        let new = new.await?;
        let all: [_; MOST_WORLDS] = [
            wanted(old.clone(), Data::Live),
            wanted(old, Data::Live),
            wanted(app_of(&sides.old)?, Data::Live),
            wanted(new, changed.clone()),
            wanted(app_of(&sides.new)?, changed),
        ];
        let worlds = match self.worlds(&going.record, &all).await {
            Ok(worlds) => worlds,
            Err(error) => {
                let unknown = unsure_without(error)?;
                return self.found(going, round, Part::Comparison, unknown).await;
            }
        };
        let compared = self.compare(checks, &people, &sides.release, &worlds).await;
        let dropped = self.drop_worlds(&worlds).await;
        let goes_on = self.judged(going, round, compared?).await?;
        dropped.map_err(not_now)?;
        Ok(goes_on)
    }

    /// The pages for the owner are stored before the verdict. In the other order, a crash between the two would
    /// leave a question without them: a comparison that has an answer does not come again.
    async fn judged(
        &self,
        going: &mut Going,
        round: &Round,
        compared: Compared,
    ) -> Result<bool, Halt> {
        let verdict = compared.verdict;
        let differs = || other_test("the pages differ from those of the old release");
        let why = match verdict {
            Verdict::Failed => Some(compared.failure.unwrap_or_else(differs)),
            Verdict::Unsure => compared.failure,
            Verdict::Passed | Verdict::LooksDifferent => {
                if let Some(differs) = compared.differs {
                    let pages = SideBySide {
                        update: going.record.id.clone(),
                        version: round.version.clone(),
                        build: round.build.clone(),
                        differs,
                    };
                    self.parts.kept.keep(&pages).await.map_err(not_now)?;
                }
                let build = round.build.clone();
                let not_seen = VersionEvent::NotSeen {
                    build: build.clone(),
                    not_seen: compared.not_seen,
                };
                let found = VersionEvent::Found {
                    build,
                    part: Part::Comparison,
                    verdict,
                };
                return self.note(going, round, [not_seen, found], None).await;
            }
        };
        self.found(going, round, Part::Comparison, (verdict, why))
            .await
    }

    async fn compare(
        &self,
        [old_check, new_check]: [&Check; 2],
        people: &[PersonId],
        release: &NewRelease,
        worlds: &[TestWorld],
    ) -> Result<Compared, Halt> {
        let [old, old_again, old_with_wish, new, new_with_wish] = worlds else {
            return Err(Halt::NotNow("the comparison needs five worlds".to_owned()));
        };
        let worlds = Worlds {
            old_check,
            new_check,
            people,
            release,
            old,
            old_again,
            old_with_wish,
            new,
            new_with_wish,
        };
        match self.parts.four_way.compare(&worlds).await {
            Ok(compared) => Ok(compared),
            Err(error) => {
                let (verdict, failure) = found_by(error)?;
                Ok(Compared {
                    verdict,
                    failure,
                    differs: None,
                    not_seen: NotSeen::default(),
                })
            }
        }
    }

    /// One person after the other, each in a copy of their own.
    async fn records(&self, going: &mut Going, round: &Round, sides: &Sides) -> Result<(), Halt> {
        for person in &round.records_of {
            let wanted = |app, data| Wanted {
                app,
                people: vec![person.clone()],
                data,
            };
            let all = [
                wanted(app_of(&sides.old)?, Data::Live),
                wanted(app_of(&sides.new)?, Data::Changed(&sides.release)),
            ];
            let (found, dropped) = match self.worlds(&going.record, &all).await {
                Ok(worlds) => {
                    let found = self.look_for(person, sides, &worlds).await;
                    (found, self.drop_worlds(&worlds).await)
                }
                Err(error) => (unsure_without(error).map(|found| (None, found)), Ok(())),
            };
            let (had, (verdict, why)) = found?;
            // A failure too: a slow moment of ours can break the same page in both looks.
            if verdict != Verdict::Passed {
                self.server_is_quick(going).await?;
            }
            let had = had.map(|had| VersionEvent::HadInTheCopy {
                build: round.build.clone(),
                person: person.clone(),
                had,
            });
            let answer = VersionEvent::RecordsOf {
                build: round.build.clone(),
                person: person.clone(),
                verdict,
            };
            let events = had.into_iter().chain([answer]);
            let goes_on = self.note(going, round, events, why).await?;
            dropped.map_err(not_now)?;
            if !goes_on {
                return Ok(());
            }
        }
        Ok(())
    }

    /// With what they had in the copy. It is asked first, because a page can change it.
    async fn look_for(
        &self,
        person: &PersonId,
        sides: &Sides,
        worlds: &[TestWorld],
    ) -> Result<(Option<Hash>, Found), Halt> {
        let [old_with_wish, new_with_wish] = worlds else {
            return Err(Halt::NotNow("this test needs two worlds".to_owned()));
        };
        let world = World::Test(old_with_wish.id.clone());
        let had = self.hash_of_records(&world, person, &sides.old.family);
        let had = had.await.map_err(not_now)?;
        let one = OnePerson {
            person,
            family: &sides.old.family,
            endless_pages: &sides.release.endless_pages,
            old_with_wish,
            new_with_wish,
        };
        let found = match self.parts.records.are_found(&one).await {
            Ok(verdict) => {
                // It goes to the AI, so it says nothing about the person.
                let lost = || other_test("small records that somebody has saved are not found");
                (verdict, (verdict == Verdict::Failed).then(lost))
            }
            Err(error) => found_by(error)?,
        };
        Ok((Some(had), found))
    }
}
