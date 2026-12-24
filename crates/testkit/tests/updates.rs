//! The fake of `BuildAgain` against the suite that the real one runs too.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;
use yours_core::files::MadeOf;
use yours_core::formats::change::Block;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{Hash, PointId};
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::updates::{NewParent, TryOrder};
use yours_core::ports::versions::LastFailure;
use yours_core::text::Few;
use yours_core::version::{Build, BuiltOn};
use yours_testkit::build::{built, file, release, school_time, version, wish};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_testkit::suite::build_again::{self, Setup};
use yours_testkit::system::FakeClock;
use yours_testkit::updates::{FakeBuildAgain, Makes};

/// What `steps` stands on in one release: another wish, with a page of its own.
async fn below(fleet: &FakeFleet, id: &str, main: PointId) -> MadeOf {
    let content = "the page of below\n";
    let page = file("pages/below.php", content);
    let new = NewBuild {
        version: version(&format!("below-{id}")),
        parent: main.clone(),
        files: vec![page.clone()],
    };
    let block = Block::New {
        file: page.path.clone(),
        content: content.to_owned(),
    };
    let build = Build {
        release: release(id),
        change: Few::new(vec![block]).unwrap(),
        files: [(page.path, Hash::of(&page.content))].into(),
        clean_point: fleet.publish(&new).await.unwrap(),
        ..built("below").build.unwrap()
    };
    let builds = vec![build];
    MadeOf { main, builds }
}

async fn setup() -> Setup {
    let (platform, ledger) = (Arc::new(FakePlatform::default()), FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let fleet = Arc::new(FakeFleet::new(platform.clone(), Arc::new(ledger), clock));
    let mut sides = Vec::new();
    for (id, letter) in [("release-1", "a"), ("release-2", "b")] {
        let image = format!("class-app@sha256:{}", letter.repeat(64));
        let reference = ImageRef::new(image).unwrap();
        let (app, release) = (AppSource::Image { reference }, release(id));
        let inside = Inside::default();
        fleet.add_app(&app, Arc::new(PlainApp), inside).unwrap();
        let school = fleet.capture_school(&release).await.unwrap();
        let main = fleet.build_base(&release, &app, &school).await.unwrap();
        sides.push(below(&fleet, id, main).await);
    }
    let mut old = built("steps");
    old.parent = wish("below-release-1");
    let published = NewBuild {
        version: old.id.clone(),
        parent: sides[0].builds[0].clean_point.clone(),
        files: vec![file("pages/steps.php", "the page of steps\n")],
    };
    let point = fleet.publish(&published).await.unwrap();
    old.build.as_mut().unwrap().clean_point = point;
    let order = |number: u8| TryOrder {
        old: old.clone(),
        check: old.build.as_ref().unwrap().check.clone(),
        old_parent: Some(sides[0].clone()),
        version: version(&format!("steps-try-{number}")),
        release: release("release-2"),
        parent: NewParent {
            version: wish("below-release-2"),
            on: BuiltOn::Version(sides[1].builds[0].hash.clone()),
            made_of: sides[1].clone(),
        },
        number,
        last_failure: (number > 1).then(|| LastFailure::OtherTest {
            why: "a page that the wish does not touch looks different".to_owned(),
        }),
    };
    let mut other = order(1);
    other.old.id = version("notes");
    other.version = version("notes-try-1");
    let again = FakeBuildAgain::new(fleet.clone());
    again.plan(&old.id, 2, Makes::Rebuilt("another page\n".to_owned()));
    again.plan(&old.id, 3, Makes::NotUsable);
    again.plan(&other.old.id, 1, Makes::NotNow);
    Setup {
        again: Arc::new(again),
        fleet,
        files: platform,
        fits: order(1),
        rebuilt: order(2),
        useless: order(3),
        not_now: other,
    }
}

#[test]
fn the_fake_passes_the_suite_of_a_try() {
    run(build_again::run(setup));
}
