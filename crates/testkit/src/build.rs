//! Short ways to make test data. They panic on a value that does not fit, as test code does.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::json;
use yours_core::access::{Arrival, Arrived, Wishes, check_arrival};
use yours_core::formats::change::{Block, FilePath, SourceFile};
use yours_core::formats::check::SavedCheck;
use yours_core::formats::class_app_v1::{ExtraRef, ExtraValue, Write};
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::formats::release::{LabelRename, Migration};
use yours_core::ids::{
    ActionId, BuildHash, DiskId, Epoch, ExtraKey, FamilyId, Hash, MachineId, NetworkId,
    OperationId, PersonId, PointId, ReleaseId, RequestId, RowId, SaveStep, UpdateId, VersionId,
};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::{Few, Text};
use yours_core::time::Time;
use yours_core::version::{Approval, Build, MadeBy, Sharing, VersionRecord, WishState};

const CHANGE: &str = include_str!("../../adapters/postgres/src/v2/change.sql");

macro_rules! ids {
    ($($name:ident $kind:ident;)*) => {$(
        pub fn $name(id: &str) -> $kind {
            $kind::new(id).unwrap()
        }
    )*};
}
ids! {
    person PersonId;
    version VersionId;
    release ReleaseId;
    family FamilyId;
    machine MachineId;
    operation OperationId;
    update UpdateId;
    point PointId;
}

pub fn wish(id: &str) -> AppVersion {
    AppVersion::Wish(version(id))
}

pub fn epoch(number: u64) -> Epoch {
    Epoch::new(number).unwrap()
}

pub fn step(number: u16) -> SaveStep {
    number.try_into().unwrap()
}

pub fn row(number: u64) -> RowId {
    number.try_into().unwrap()
}

/// The main app of a release.
pub fn main_app(release_id: &str) -> Serves {
    let release = release(release_id);
    Serves::Everyone { release }
}

/// Seconds since 1970.
pub fn at(seconds: u64) -> Time {
    Time::from_seconds(seconds).unwrap()
}

/// What the invented school calls now: 23 December 2026, 12:00 UTC.
pub fn school_time() -> Time {
    at(1_798_027_200)
}

/// An action for each word: the same word is the same form sent again.
pub fn action(word: &str) -> ActionId {
    ActionId(Hash::of(word.as_bytes()))
}

pub fn extra(family_id: &str, key: &str) -> ExtraRef {
    ExtraRef {
        family: family(family_id),
        key: ExtraKey::new(key).unwrap(),
    }
}

pub fn put(family_id: &str, key: &str, value: serde_json::Value) -> Write {
    let value = ExtraValue::try_from(value).unwrap();
    Write::PutExtra(extra(family_id, key), value)
}

/// The database changes from `release-1` to `release-2`, as a release names them.
pub fn contract_2() -> Migration {
    let hash = Hash::of(CHANGE.as_bytes());
    let fields = json!({ "id": "contract-2", "path": "migrations/002.sql", "sha256": hash });
    serde_json::from_value(fields).unwrap()
}

/// A file of the app.
pub fn file(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: FilePath::new(path).unwrap(),
        content: content.as_bytes().to_vec(),
    }
}

/// A wish of `pupil-1` on the main app that was just asked for. Its family has the name of the
/// version.
pub fn asked(id: &str) -> VersionRecord {
    VersionRecord {
        id: version(id),
        parent: AppVersion::Main,
        family: family(id),
        author: person("pupil-1"),
        words: Text::new("Show me the next step first.").unwrap(),
        state: WishState::Asked,
        sharing: Sharing::Private,
        cannot_start: false,
        build: None,
    }
}

/// The same wish, built on `release-1` and accepted.
pub fn built(id: &str) -> VersionRecord {
    let content = format!("the page of {id}\n");
    let page = file("pages/steps.php", &content);
    let change = Block::New {
        file: page.path.clone(),
        content,
    };
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [{ "open": "/steps" }, { "expect_status": 200 }] }],
    });
    let build = Build {
        hash: BuildHash(Hash::of(id.as_bytes())),
        release: release("release-1"),
        change: Few::new(vec![change]).unwrap(),
        files: [(page.path, Hash::of(&page.content))].into(),
        check: serde_json::from_value(check).unwrap(),
        clean_point: point(&format!("point-of-{id}")),
        made_by: MadeBy {
            model: "a-model".to_owned(),
            prompt_version: "1".to_owned(),
        },
    };
    VersionRecord {
        state: WishState::Accepted,
        build: Some(build),
        ..asked(id)
    }
}

/// This check with one step more, which looks for this label of the app.
pub fn looks_for(check: &SavedCheck, label: &str) -> SavedCheck {
    let mut check = json!(check);
    let steps = check.pointer_mut("/scenes/0/steps").unwrap();
    let step = json!({ "expect_field": { "label": label, "value": "" } });
    steps.as_array_mut().unwrap().push(step);
    serde_json::from_value(check).unwrap()
}

/// The release calls this label something else now. The texts of a test are invented, because a real entry has the
/// name of the person who has read it.
pub fn label_rename(from: &str, to: &str) -> LabelRename {
    let entry = json!({
        "from": from, "to": to, "reviewed_by": "owner-1", "reviewed_at": "2026-12-23T12:00:00Z",
    });
    serde_json::from_value(entry).unwrap()
}

/// This check one update later, with a release that has this entry.
pub fn renamed(check: &SavedCheck, from: &str, to: &str) -> SavedCheck {
    let new = check.for_release(&[label_rename(from, to)]).unwrap();
    assert_ne!(new, *check, "no step looks for the label {from}");
    new
}

/// The owner's "yes" to this version, if it is built.
pub fn approved(version: &VersionRecord) -> Option<Approval> {
    let build = version.build.as_ref()?;
    Some(Approval {
        build: build.hash.clone(),
        by: person("owner-1"),
        at: school_time(),
        taken_back: None,
    })
}

/// A person who opens a page. It makes everything that the data service wants to see: a running
/// machine for this version, and a pass that fits.
#[derive(Debug, Clone)]
pub struct Visitor {
    pub person: PersonId,
    pub version: AppVersion,
    pub epoch: Epoch,
    pub release: ReleaseId,
    pub world: World,
    pub wishes: Wishes,
    pub action: ActionId,
    pub now: Time,
}

impl Visitor {
    /// On the main app, with the first epoch, on `release-1` of the live world.
    pub fn new(name: &str) -> Self {
        Self {
            person: person(name),
            version: AppVersion::Main,
            epoch: Epoch::FIRST,
            release: release("release-1"),
            world: World::Live,
            wishes: Wishes::default(),
            action: action("a form"),
            now: school_time(),
        }
    }

    /// On a version with this wish.
    pub fn on(mut self, version: &str, family_id: &str, epoch: Epoch) -> Self {
        self.version = wish(version);
        self.wishes.own = Some(family(family_id));
        self.epoch = epoch;
        self
    }

    /// The version is built on one with this wish.
    pub fn built_on(mut self, family_id: &str) -> Self {
        self.wishes.inherited.push(family(family_id));
        self
    }

    pub fn sends(mut self, form: &str) -> Self {
        self.action = action(form);
        self
    }

    pub fn in_world(mut self, world: &World) -> Self {
        self.world = world.clone();
        self
    }

    pub fn at(mut self, now: Time) -> Self {
        self.now = now;
        self
    }

    /// The machine as the ledger has it: the main app for everyone, or the person's own fork.
    pub fn machine(&self) -> MachineRecord {
        let serves = match &self.version {
            AppVersion::Main => main_app(self.release.as_str()),
            AppVersion::Wish(version) => Serves::Private {
                version: version.clone(),
                person: self.person.clone(),
                epoch: self.epoch,
            },
        };
        MachineRecord {
            id: machine("machine-1"),
            world: self.world.clone(),
            purpose: Purpose::App(serves),
            state: MachineState::Running,
            operation: operation("operation-1"),
            disk: DiskId::new("disk-1").unwrap(),
            network: NetworkId::new("network-1").unwrap(),
            last_used: self.now,
            sleeps: 0,
        }
    }

    pub fn pass(&self) -> Pass {
        let about = PassFor {
            person: self.person.clone(),
            app_version: self.version.clone(),
            epoch: self.epoch,
            release: self.release.clone(),
            machine: machine("machine-1"),
            action: self.action.clone(),
            request: RequestId::new("request-1").unwrap(),
        };
        Pass::new(about, self.now)
    }

    /// The request after lines 1 to 4 of the access decision.
    pub fn arrive(&self) -> Arrived {
        let arrival = Arrival {
            machine: Some(&self.machine()),
            pass: Some(&self.pass()),
            page_is_open: true,
            wishes: &self.wishes,
        };
        match check_arrival(arrival, self.now) {
            Ok(arrived) => arrived,
            Err(refusal) => panic!("a visitor always arrives: {refusal}"),
        }
    }
}
