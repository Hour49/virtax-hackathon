//! A wish that somebody uses, and a new release that it has to come along to.

use crate::apply::{Files, apply};
use crate::outside::{App, Broken, Outside};
use serde_json::json;
use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::formats::change::{Block, Change, FilePath, SourceFile};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{BuildHash, Hash, PointId, VersionId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild, Retire};
use yours_core::ports::guest::Workspace;
use yours_core::ports::updates::{BuildAgain, BuiltAgain, NewParent, NoBuild, TryOrder};
use yours_core::ports::versions::{LastFailure, RebuildOrder, Rebuilt};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::{Few, Text};
use yours_core::version::{Build, BuiltOn, MadeBy, VersionRecord};
use yours_testkit::build::{built, family, point, release, school_time, version, wish};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::system::FakeClock;
use yours_updates::rebuild::{Ports, Rebuilder};

pub const HOME: &str = "pages/home.php";
pub const NOTES: &str = "pages/notes.php";
/// Every app has it. The release changes it, and so does each answer of the AI. The wish never did.
pub const STYLE: &str = "public/style.css";
const OLD_STYLE: &str = "h1 { color: black }\n";
pub const NEW_STYLE: &str = "h1 { color: green }\n";
pub const NOTHING: [&str; 0] = [];

pub fn files(all: &[(&str, &str)]) -> Files {
    let all = all.iter();
    all.map(|(path, text)| (FilePath::new(*path).unwrap(), text.as_bytes().to_vec()))
        .collect()
}

fn sources(files: Files) -> Vec<SourceFile> {
    let all = files.into_iter();
    all.map(|(path, content)| SourceFile { path, content })
        .collect()
}

fn hashes(files: &Files) -> BTreeMap<FilePath, Hash> {
    let all = files.iter();
    all.map(|(path, content)| (path.clone(), Hash::of(content)))
        .collect()
}

/// The files of the apps, without `STYLE`.
#[derive(Clone)]
pub struct Story {
    pub old: Files,
    /// What the wish made or changed, as its build says.
    pub wish: Files,
    /// What is in its machine besides that, or instead of it. Nobody has checked these.
    pub hidden: Files,
    pub new: Files,
    /// It was built on another wish, so what it has to be on now is a hostile version too.
    pub on_a_wish: bool,
}

impl Story {
    /// The wish and the release change different lines of the same page.
    pub fn fits() -> Self {
        Self {
            old: files(&[(HOME, "Home\nHello\nTasks\nHelp\nBye\n")]),
            wish: files(&[
                (HOME, "Home\nHello\nTasks\nMy notes\nHelp\nBye\n"),
                (NOTES, "The notes\n"),
            ]),
            hidden: Files::new(),
            new: files(&[(HOME, "Welcome\nHello\nTasks\nHelp\nBye\n")]),
            on_a_wish: false,
        }
    }

    /// Both put a line at the same place.
    pub fn does_not_fit() -> Self {
        Self {
            new: files(&[(HOME, "Home\nHello\nTasks\nNews\nHelp\nBye\n")]),
            ..Self::fits()
        }
    }

    pub fn on_a_wish(self) -> Self {
        Self {
            on_a_wish: true,
            ..self
        }
    }
}

/// The clean point of a release whose main app has these files.
async fn base(fleet: &FakeFleet, id: &str, files: Files) -> PointId {
    let image = format!("app@sha256:{}", Hash::of(id.as_bytes()));
    let reference = ImageRef::new(image).unwrap();
    let (source, release) = (AppSource::Image { reference }, release(id));
    let inside = Inside {
        files,
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(PlainApp), inside).unwrap();
    let school = fleet.capture_school(&release).await.unwrap();
    let base = fleet.build_base(&release, &source, &school).await;
    base.unwrap()
}

async fn publish(fleet: &FakeFleet, id: &str, parent: PointId, files: Files) -> PointId {
    let build = NewBuild {
        version: version(id),
        parent,
        files: sources(files),
    };
    fleet.publish(&build).await.unwrap()
}

/// What the wish was built on, and what it has to be on now.
async fn parents(fleet: &FakeFleet, story: &Story) -> (PointId, NewParent) {
    let with = |app: &Files, style| {
        let mut app = app.clone();
        app.extend(files(&[(STYLE, style)]));
        app
    };
    let (old, new) = (with(&story.old, OLD_STYLE), with(&story.new, NEW_STYLE));
    if !story.on_a_wish {
        let old = base(fleet, "release-1", old).await;
        let main_app = NewParent {
            version: AppVersion::Main,
            on: BuiltOn::Release(release("release-2")),
            point: base(fleet, "release-2", new).await,
        };
        return (old, main_app);
    }
    // The main app is empty, so nobody can take it for the other wish.
    let old_main = base(fleet, "release-1", Files::new()).await;
    let new_main = base(fleet, "release-2", Files::new()).await;
    let old = publish(fleet, "top", old_main, old).await;
    let top_again = NewParent {
        version: wish("top-again"),
        on: BuiltOn::Version(BuildHash(Hash::of(b"top-again"))),
        point: publish(fleet, "top-again", new_main, new).await,
    };
    (old, top_again)
}

/// The version as it runs now. Its first block names a line that the release changes.
async fn the_wish(fleet: &FakeFleet, story: &Story, old_parent: PointId) -> VersionRecord {
    let mut machine = story.wish.clone();
    machine.extend(story.hidden.clone());
    let clean_point = publish(fleet, "notes", old_parent, machine).await;
    let [home, notes] = [HOME, NOTES].map(|path| FilePath::new(path).unwrap());
    let blocks = vec![
        Block::Edit {
            file: home,
            find: Text::new("Home\nHello\nTasks\n").unwrap(),
            replace: "Home\nHello\nTasks\nMy notes\n".to_owned(),
        },
        Block::New {
            file: notes,
            content: "The notes\n".to_owned(),
        },
    ];
    let check = json!({
        "version": 1,
        "names": { "links": ["My notes"], "headings": ["Notes"], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/notes" },
            { "expect_text": { "target": { "page": true }, "contains": "The notes" } },
        ] }],
    });
    VersionRecord {
        parent: if story.on_a_wish {
            wish("top")
        } else {
            AppVersion::Main
        },
        family: family("f7c2"),
        words: Text::new("Let me keep notes.").unwrap(),
        build: Some(Build {
            hash: BuildHash(Hash::of(b"notes")),
            release: release("release-1"),
            change: Few::new(blocks).unwrap(),
            files: hashes(&story.wish),
            check: serde_json::from_value(check).unwrap(),
            clean_point,
            made_by: MadeBy {
                model: "the-model-of-then".to_owned(),
                prompt_version: "wish-code-2".to_owned(),
            },
        }),
        ..built("notes")
    }
}

/// Runs a call until it is done, or until the program has ended in it. The fakes never wait by themselves.
pub fn until_it_ends<T>(call: impl Future<Output = T>) -> Option<T> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(call).poll(&mut context) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// The same build, whatever its clean point is called.
pub fn same(mut made: BuiltAgain) -> BuiltAgain {
    made.build.clean_point = point("any");
    made
}

pub struct Stage {
    pub outside: Arc<Outside>,
    pub again: Rebuilder,
    pub old: VersionRecord,
    old_parent: PointId,
    parent: NewParent,
    /// All files of what the wish has to be on now.
    new_app: Files,
    /// All that there was before the first try.
    before: Vec<String>,
}

fn rebuilder(outside: &Arc<Outside>) -> Rebuilder {
    Rebuilder::new(Ports {
        fleet: outside.clone(),
        workspace: outside.clone(),
        rebuild: outside.clone(),
    })
}

impl Stage {
    pub fn new(story: &Story) -> Self {
        Self::with(story, Places::default())
    }

    /// The program ends at this place.
    pub fn ending_at(story: &Story, place: usize) -> Self {
        Self::with(story, Places::ending_at(place))
    }

    fn with(story: &Story, places: Places) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = Arc::new(FakeFleet::new(platform.clone(), ledger, clock));
        let (old_parent, parent) = run(parents(&fleet, story));
        let old = run(the_wish(&fleet, story, old_parent.clone()));
        let with_wish = old.build.as_ref().unwrap().clean_point.clone();
        let mut new_app = story.new.clone();
        new_app.extend(files(&[(STYLE, NEW_STYLE)]));
        let before = platform.everything();
        let outside = Arc::new(Outside {
            fleet,
            platform,
            rebuild: Arc::default(),
            points: [
                (old_parent.clone(), App::OldParent),
                (with_wish, App::WithWish),
                (parent.point.clone(), App::NewParent),
            ],
            places,
            broken: Mutex::default(),
            started: Mutex::default(),
        });
        let stage = Self {
            again: rebuilder(&outside),
            outside,
            old,
            old_parent,
            parent,
            new_app,
            before,
        };
        for number in 1..=3 {
            let answer = Ok(stage.answer(number));
            stage.outside.rebuild.answer(&stage.old.id, number, answer);
        }
        stage
    }

    /// The program starts again. Nothing is broken any more.
    pub fn restarts(self) -> Self {
        let outside = Arc::new(self.outside.restarted());
        Self {
            again: rebuilder(&outside),
            outside,
            ..self
        }
    }

    pub fn order(&self, number: u8) -> TryOrder {
        let why = "a page that the wish does not touch looks different".to_owned();
        TryOrder {
            old: self.old.clone(),
            old_parent: Some(self.old_parent.clone()),
            version: version(&format!("notes-try-{number}")),
            release: release("release-2"),
            parent: self.parent.clone(),
            number,
            last_failure: (number > 1).then_some(LastFailure::OtherTest { why }),
        }
    }

    /// What the AI says in this try: more in a file that the new app has too, and a page of its own.
    pub fn answer(&self, number: u8) -> Rebuilt {
        let blocks = vec![
            Block::Edit {
                file: FilePath::new(STYLE).unwrap(),
                find: Text::new(NEW_STYLE).unwrap(),
                replace: format!("{NEW_STYLE}h2 {{ color: red }}\n"),
            },
            Block::New {
                file: FilePath::new("pages/again.php").unwrap(),
                content: format!("The notes, try {number}\n"),
            },
        ];
        let change: Change = Few::new(blocks).unwrap();
        Rebuilt {
            files: sources(apply(&self.new_app, &change).unwrap()),
            change,
            made_by: MadeBy {
                model: "the-model-of-now".to_owned(),
                prompt_version: "wish-code-3".to_owned(),
            },
        }
    }

    pub fn breaks(&self, broken: Broken) {
        *self.outside.broken.lock().unwrap() = broken;
    }

    /// Every question to the AI so far.
    pub fn asked(&self) -> Vec<RebuildOrder> {
        self.outside.rebuild.orders()
    }

    pub fn tries(&self, order: &TryOrder) -> Result<BuiltAgain, NoBuild> {
        run(self.again.one_try(order))
    }

    /// A try that has to make a build. Whoever wrote it: the change, the hashes and the clean point say the
    /// same, and the clean point is all that is new.
    pub fn good(&self, order: &TryOrder) -> BuiltAgain {
        let made = self.tries(order).unwrap();
        let build = &made.build;
        assert_eq!(self.left(), [build.clean_point.as_str()]);
        let old = order.old.build.as_ref().unwrap();
        assert_eq!((&build.release, &build.check), (&order.release, &old.check));

        let changed = apply(&self.new_app, &build.change).unwrap();
        assert_eq!(build.files, hashes(&changed));
        let hash = BuildHash::of(&order.parent.on, &build.files, &build.check);
        assert_eq!(build.hash, hash.unwrap());
        let mut app = self.new_app.clone();
        app.extend(changed);
        assert_eq!(self.files_of(&build.clean_point), app);
        made
    }

    /// What the run of the update does before the same order comes again.
    pub fn retire(&self, id: &VersionId) {
        let what = Retire::Version(id.clone());
        run(self.outside.fleet.retire(&what)).unwrap();
    }

    /// What is there now, and was not before the first try. All that was there has to be there still: the
    /// version that people use now, above all.
    pub fn left(&self) -> Vec<String> {
        let mut now = self.outside.platform.everything();
        for one in &self.before {
            assert!(now.contains(one), "{one} is gone");
        }
        now.retain(|one| !self.before.contains(one));
        now
    }

    pub fn files_of(&self, point: &PointId) -> Files {
        let lease = run(self.outside.fleet.workspace(point)).unwrap();
        self.files_in(&lease)
    }

    /// The app that people of this version get. `NotBuilt`: no clean point has it.
    pub fn app_of(&self, id: &VersionId) -> Result<Files, FleetError> {
        let version = id.clone();
        let serves = Serves::Shared { version };
        let lease = run(self.outside.fleet.lease(&World::Live, &serves))?;
        Ok(self.files_in(&lease))
    }

    fn files_in(&self, lease: &Lease) -> Files {
        let files = run(self.outside.platform.read_all(lease.machine())).unwrap();
        let files = files.into_iter().map(|file| (file.path, file.content));
        files.collect()
    }
}
