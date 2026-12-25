//! A wish that somebody uses, and a new release that it has to come along to.

use crate::apply::{Files, apply};
use crate::outside::{App, Broken, Lies, Outside};
use serde_json::json;
use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::files::MadeOf;
use yours_core::formats::change::{Block, Change, FilePath, SourceFile};
use yours_core::formats::check::SavedCheck;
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
/// The page that the wish in the middle makes in `Story::on_a_busy_wish`.
pub const MORE: &str = "pages/more.php";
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

pub fn sources(files: Files) -> Vec<SourceFile> {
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
    /// How many other wishes it stands on. Each of them is a hostile version too, on both sides.
    pub below: usize,
    /// What the second one of them makes on the old side and on the new one. `None`: a page of its own.
    pub middle: Option<[Files; 2]>,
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
            below: 0,
            middle: None,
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
        Self { below: 1, ..self }
    }

    /// The wish is the third one on top of each other. The first one and this one change the same page.
    pub fn on_two_wishes(self) -> Self {
        Self { below: 2, ..self }
    }

    /// The same, and all three work on one page. The second one takes a line of the first away, puts another one in the
    /// place of the next, and makes a page. This one changes both pages again.
    pub fn on_a_busy_wish() -> Self {
        let middle = |first: &str| {
            let home = format!("{first}\nHello\nTasks\nGood night\n");
            files(&[(HOME, &home), (MORE, "More\n")])
        };
        Self {
            middle: Some([middle("Home"), middle("Welcome")]),
            wish: files(&[
                (HOME, "Home\nHello\nTasks\nMy notes\nGood night\n"),
                (MORE, "More\nMine\n"),
            ]),
            ..Self::fits().on_two_wishes()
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

/// The change that makes these files. A page that is there already is one block with all of its old lines, so it
/// fits no page in which the release has changed anything.
fn change(before: &Files, made: &Files) -> Change {
    let text = |content: &Vec<u8>| String::from_utf8(content.clone()).unwrap();
    let blocks = made.iter().map(|(file, content)| match before.get(file) {
        Some(old) => Block::Edit {
            file: file.clone(),
            find: Text::new(text(old)).unwrap(),
            replace: text(content),
        },
        None => Block::New {
            file: file.clone(),
            content: text(content),
        },
    });
    Few::new(blocks.collect()).unwrap()
}

fn check() -> SavedCheck {
    let check = json!({
        "version": 1,
        "names": { "links": ["My notes"], "headings": ["Notes"], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/notes" },
            { "expect_text": { "target": { "page": true }, "contains": "The notes" } },
            // A label of the app, so no name of the wish.
            { "expect_field": { "label": "Colour", "value": "" } },
        ] }],
    });
    serde_json::from_value(check).unwrap()
}

/// What the wish stands on in one release.
struct Side {
    release: &'static str,
    version: AppVersion,
    on: BuiltOn,
    made_of: MadeOf,
    /// All of its files.
    app: Files,
}

impl Side {
    /// `STYLE` is always a file of the main app. If other wishes are below ours, the first of them has made the rest
    /// of the app, so nobody can take the main app for it. Each further one has made a page of its own.
    async fn new(
        fleet: &FakeFleet,
        (release_id, style): (&'static str, &str),
        app: &Files,
        below: usize,
        middle: Option<&Files>,
    ) -> Self {
        let mut all = files(&[(STYLE, style)]);
        if below == 0 {
            all.extend(app.clone());
        }
        let mut side = Self {
            release: release_id,
            version: AppVersion::Main,
            on: BuiltOn::Release(release(release_id)),
            made_of: MadeOf {
                main: base(fleet, release_id, all.clone()).await,
                builds: vec![],
            },
            app: all,
        };
        let again = if release_id == "release-1" {
            ""
        } else {
            "-again"
        };
        for number in 1..=below {
            let made = match (number, middle) {
                (1, _) => app.clone(),
                (2, Some(middle)) => middle.clone(),
                _ => files(&[(&format!("pages/below-{number}.php"), "A page of its own\n")]),
            };
            let name = if number == below {
                "top".to_owned()
            } else {
                format!("below-{number}")
            };
            let id = name + again;
            let build = side.build(fleet, &id, &made, &Files::new()).await;
            side.app.extend(made);
            side.version = wish(&id);
            side.on = BuiltOn::Version(build.hash.clone());
            side.made_of.builds.push(build);
        }
        side
    }

    fn point(&self) -> &PointId {
        let top = self.made_of.builds.last();
        top.map_or(&self.made_of.main, |build| &build.clean_point)
    }

    /// A version on this side that makes these files. The hidden ones are in its machine too, or instead.
    async fn build(&self, fleet: &FakeFleet, id: &str, made: &Files, hidden: &Files) -> Build {
        let mut machine = made.clone();
        machine.extend(hidden.clone());
        let (files, check) = (hashes(made), check());
        Build {
            hash: BuildHash::of(&self.on, &files, &check).unwrap(),
            release: release(self.release),
            change: change(&self.app, made),
            files,
            check,
            clean_point: publish(fleet, id, self.point().clone(), machine).await,
            made_by: MadeBy {
                model: "the-model-of-then".to_owned(),
                prompt_version: "wish-code-2".to_owned(),
            },
        }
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
    old_parent: MadeOf,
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
        let middle = |side: usize| story.middle.as_ref().map(|both| &both[side]);
        let side = |of, app, middle| run(Side::new(&fleet, of, app, story.below, middle));
        let old_side = side(("release-1", OLD_STYLE), &story.old, middle(0));
        let new_side = side(("release-2", NEW_STYLE), &story.new, middle(1));
        let build = run(old_side.build(&fleet, "notes", &story.wish, &story.hidden));
        let before = platform.everything();
        let outside = Arc::new(Outside {
            fleet,
            platform,
            rebuild: Arc::default(),
            points: vec![
                (old_side.made_of.main.clone(), App::OldMain),
                (old_side.point().clone(), App::OldParent),
                (build.clean_point.clone(), App::WithWish),
                (new_side.made_of.main.clone(), App::NewMain),
                (new_side.point().clone(), App::NewParent),
            ],
            places,
            broken: Mutex::default(),
            lies: Mutex::default(),
            started: Mutex::default(),
            asked_for_files: Mutex::default(),
            published: Mutex::default(),
        });
        let stage = Self {
            again: rebuilder(&outside),
            outside,
            old: VersionRecord {
                parent: old_side.version,
                family: family("f7c2"),
                words: Text::new("Let me keep notes.").unwrap(),
                build: Some(build),
                ..built("notes")
            },
            old_parent: old_side.made_of,
            parent: NewParent {
                version: new_side.version,
                on: new_side.on,
                made_of: new_side.made_of,
            },
            new_app: new_side.app,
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
            check: self.old.build.as_ref().unwrap().check.clone(),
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
        Rebuilt {
            change: Few::new(blocks).unwrap(),
            made_by: MadeBy {
                model: "the-model-of-now".to_owned(),
                prompt_version: "wish-code-3".to_owned(),
            },
        }
    }

    pub fn breaks(&self, broken: Broken) {
        *self.outside.broken.lock().unwrap() = broken;
    }

    pub fn lies(&self, lies: Lies) {
        *self.outside.lies.lock().unwrap() = lies;
    }

    pub fn point_of(&self, app: App) -> PointId {
        let mut points = self.outside.points.iter();
        points.find(|(_, its)| *its == app).unwrap().0.clone()
    }

    /// The clean points whose fresh machines were asked for files, sorted.
    pub fn asked_for_files(&self) -> Vec<PointId> {
        let asked = self.outside.asked_for_files.lock().unwrap().clone();
        let points = asked.into_iter().map(|point| match point {
            Some(point) => point,
            None => panic!("a machine was asked that people can have used"),
        });
        let mut points: Vec<_> = points.collect();
        points.sort();
        points
    }

    /// What the fleet has published so far, each time with its files in the order of their paths.
    pub fn published(&self) -> Vec<NewBuild> {
        let mut all = self.outside.published.lock().unwrap().clone();
        for one in &mut all {
            one.files.sort_by(|one, other| one.path.cmp(&other.path));
        }
        all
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
        assert_eq!(build.release, order.release);
        assert_eq!(build.check, order.check, "the check of the new build");

        let changed = apply(&self.new_app, &build.change).unwrap();
        assert_eq!(build.files, hashes(&changed));
        let hash = BuildHash::of(&order.parent.on, &build.files, &order.check);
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
