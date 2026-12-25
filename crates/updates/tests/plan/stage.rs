//! An update, and short ways to make things happen in it.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{BuildHash, Hash, PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{
    How, OldVersionSafety, OwnerAnswer, Part, Try, UpdateRecord, UpdateState, Verdict,
    VersionResult,
};
use yours_testkit::build::{operation, person, release, update, version, wish};
use yours_updates::plan::{
    Decision, Event, GoesTo, InUse, Refused, Versions, Work, apply, cannot_start, decision,
    new_update, people, result, work,
};

pub const PARTS: [Part; 4] = [
    Part::OwnCheck,
    Part::ParentChecks,
    Part::OwnerChecks,
    Part::Comparison,
];

pub use yours_updates::plan::VersionEvent as V;

pub fn hash(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

/// The build that people use before the update.
pub fn old(id: &str) -> BuildHash {
    hash(&format!("{id}, old"))
}

/// The build that a try makes.
pub fn new(id: &str, number: u8) -> BuildHash {
    hash(&format!("{id}, try {number}"))
}

/// The version that a try makes.
pub fn next_id(id: &str, number: u8) -> VersionId {
    version(&format!("{id}-{number}"))
}

/// `(version, parent, people)`. The parent `main` is the main app.
pub type Row<'a> = (&'a str, &'a str, &'a [&'a str]);

pub fn in_use(rows: &[Row<'_>]) -> BTreeMap<VersionId, InUse> {
    let rows = rows.iter().map(|(id, parent, people)| {
        let parent = match *parent {
            "main" => AppVersion::Main,
            parent => wish(parent),
        };
        let row = InUse {
            parent,
            build: old(id),
            people: people.iter().map(|name| person(name)).collect(),
        };
        (version(id), row)
    });
    rows.collect()
}

#[derive(Clone)]
pub struct Stage {
    pub record: UpdateRecord,
    pub versions: Versions,
}

impl Stage {
    pub fn planned(rows: &[Row<'_>]) -> Self {
        Self {
            record: new_update(
                update("update-1"),
                release("release-1"),
                release("release-2"),
            ),
            versions: Versions::new(in_use(rows)).unwrap(),
        }
    }

    /// The copy is migrated and the new main app is fine, so the versions can be built.
    pub fn new(rows: &[Row<'_>]) -> Self {
        let mut stage = Self::planned(rows);
        stage.happens(Event::Copied);
        let new_app = Verdict::Passed;
        stage.happens(Event::Migrated { new_app });
        stage
    }

    /// Every step in every test is also a restart: the record is written, read back, and the step
    /// comes a second time. That must change nothing.
    pub fn try_event(&mut self, event: &Event) -> Result<(), Refused> {
        let next = apply(&self.record, &self.versions, event)?;
        let stored = serde_json::to_string(&next).unwrap();
        let read: UpdateRecord = serde_json::from_str(&stored).unwrap();
        assert_eq!(read, next, "{event:?}");
        let again = apply(&read, &self.versions, event);
        assert_eq!(again.as_ref(), Ok(&next), "a second {event:?}");
        self.record = next;
        Ok(())
    }

    #[track_caller]
    pub fn happens(&mut self, event: Event) {
        let done = self.try_event(&event);
        assert_eq!(done, Ok(()), "{event:?}");
    }

    #[track_caller]
    pub fn refuses(&self, event: &Event, why: &Refused) {
        let refused = apply(&self.record, &self.versions, event);
        assert_eq!(refused.as_ref(), Err(why), "{event:?}");
    }

    #[track_caller]
    pub fn of(&mut self, id: &str, event: V) {
        self.happens(Event::Version(version(id), event));
    }

    #[track_caller]
    pub fn refuses_of(&self, id: &str, event: V, why: &Refused) {
        self.refuses(&Event::Version(version(id), event), why);
    }

    /// The newest build of the parent, as the record has it.
    pub fn parent_build(&self, id: &str) -> Option<BuildHash> {
        match &self.versions.get(&version(id)).unwrap().parent {
            AppVersion::Main => None,
            AppVersion::Wish(parent) => Some(self.build(parent.as_str())),
        }
    }

    pub fn build(&self, id: &str) -> BuildHash {
        let tries = self.record.versions[&version(id)].tries.as_ref().unwrap();
        match &tries.last {
            Try::Built(candidate) => candidate.build.clone(),
            other @ (Try::Running | Try::NotUsable) => panic!("{id} has no build: {other:?}"),
        }
    }

    pub fn begins(&mut self, id: &str, number: u8) {
        let parent = self.parent_build(id);
        self.of(id, V::TryBegins { parent, number });
    }

    pub fn is_built(&mut self, id: &str, number: u8) {
        self.begins(id, number);
        self.of(id, built(id, number));
    }

    #[track_caller]
    pub fn finds(&mut self, id: &str, part: Part, verdict: Verdict) {
        let build = self.build(id);
        self.of(
            id,
            V::Found {
                build,
                part,
                verdict,
            },
        );
    }

    /// Every part of its tests but this one passes, for all its people.
    pub fn all_pass_but(&mut self, id: &str, but: Option<Part>) {
        for part in parts_of(&self.versions.get(&version(id)).unwrap().parent) {
            if Some(part) != but {
                self.finds(id, part, Verdict::Passed);
            }
        }
        let build = self.build(id);
        let people = self.versions.get(&version(id)).unwrap().people.clone();
        for person in people {
            self.of(id, records(&build, person.as_str(), Verdict::Passed));
        }
    }

    pub fn passes(&mut self, id: &str, number: u8) {
        self.is_built(id, number);
        self.all_pass_but(id, None);
    }

    pub fn fails(&mut self, id: &str, number: u8) {
        self.is_built(id, number);
        self.finds(id, Part::OwnCheck, Verdict::Failed);
    }

    /// All else fits, and a page of the wish looks different.
    pub fn looks_different(&mut self, id: &str, number: u8) {
        self.is_built(id, number);
        self.all_pass_but(id, Some(Part::Comparison));
        self.finds(id, Part::Comparison, Verdict::LooksDifferent);
    }

    pub fn owner_says(&mut self, id: &str, is_fine: bool) {
        let build = self.build(id);
        self.of(id, owner(&build, is_fine));
    }

    pub fn old_is(&mut self, id: &str, safety: OldVersionSafety) {
        let build = old(id);
        self.of(id, V::OldVersion { build, safety });
    }

    pub fn result(&self, id: &str) -> Option<VersionResult> {
        result(&self.record, &self.versions, &version(id))
    }

    pub fn decision(&self, id: &str) -> Decision {
        decision(&self.record, &self.versions, &version(id))
    }

    pub fn goes_to(&self, id: &str) -> GoesTo {
        self.decision(id).goes_to
    }

    pub fn work(&self) -> Vec<Work> {
        work(&self.record, &self.versions)
    }

    /// The versions that the ledger marks with `cannot_start`.
    pub fn impossible(&self) -> Vec<String> {
        let ids = cannot_start(&self.record, &self.versions);
        ids.iter().map(|id| id.as_str().to_owned()).collect()
    }

    /// Where this person goes who uses this version.
    pub fn sends(&self, name: &str, uses: &AppVersion) -> AppVersion {
        let row = [(person(name), uses.clone())];
        let mut to = people(&self.record, &self.versions, &row);
        assert_eq!(to.len(), 1);
        let (who, to) = to.remove(0);
        assert_eq!(who, person(name));
        to
    }

    /// Goes on from the tests to this state, without waiting for the owner.
    pub fn goes_on_to(&mut self, state: UpdateState) {
        use UpdateState::{Done, Ready, Switching, VersionsTested};
        let steps = [
            (
                VersionsTested,
                Event::Tested {
                    without_the_owner: true,
                },
            ),
            (Ready, Event::Prepared),
            (Switching, Event::SwitchBegins(operation("the-switch"))),
            (Done, Event::Switched(operation("the-switch"))),
        ];
        for (reached, event) in steps {
            if self.record.state == state {
                return;
            }
            self.happens(event);
            assert_eq!(self.record.state, reached);
        }
    }
}

/// What a version on this parent has to pass.
pub fn parts_of(parent: &AppVersion) -> BTreeSet<Part> {
    let mut parts = BTreeSet::from(PARTS);
    if *parent == AppVersion::Main {
        parts.remove(&Part::ParentChecks);
    }
    parts
}

pub fn built(id: &str, number: u8) -> V {
    V::Built {
        number,
        version: next_id(id, number),
        build: new(id, number),
        how: How::Rebuilt,
    }
}

pub fn records(build: &BuildHash, name: &str, verdict: Verdict) -> V {
    V::RecordsOf {
        build: build.clone(),
        person: person(name),
        verdict,
    }
}

pub fn owner(build: &BuildHash, is_fine: bool) -> V {
    V::OwnerSays {
        build: build.clone(),
        answer: OwnerAnswer {
            by: person("owner-1"),
            is_fine,
            also_unseen: false,
        },
    }
}

pub fn build_work(id: &str, parent: Option<BuildHash>, number: u8) -> Work {
    Work::Build {
        version: version(id),
        parent,
        number,
    }
}

pub fn test_work(id: &str, number: u8, parts: &[Part], names: &[&str]) -> Work {
    let names: BTreeSet<PersonId> = names.iter().map(|name| person(name)).collect();
    Work::Test {
        version: version(id),
        build: new(id, number),
        parts: parts.iter().copied().collect(),
        records_of: names,
    }
}

pub fn old_work(id: &str) -> Work {
    Work::TestOldVersion {
        version: version(id),
        build: old(id),
    }
}

pub fn ask_work(id: &str, number: u8) -> Work {
    Work::AskOwner {
        version: version(id),
        build: new(id, number),
    }
}
