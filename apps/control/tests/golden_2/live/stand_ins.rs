//! What stands in for the sides of an update that `control` does not have yet. Take each away when its real
//! one is there: `BuildAgain` (#41) and `FourWay` (#47). `OpenYeses` (#147) is `stage::NobodySaidYes`, which is
//! true here: nobody tries a wish during the run.

use crate::steps::Steps;
use crate::wishes::{MISSED, PUT_AWAY, app_files, hashes, wish_of};
use control::wiring::system::SystemClock;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::ids::BuildHash;
use yours_core::ports::fleet::{Fleet, NewBuild, TestWorld};
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, How, NoBuild, TryOrder, Worlds,
};
use yours_core::ports::versions::{CheckError, Observations, VisitError};
use yours_core::version::{Build, Verdict};
use yours_updates::crawl::{Shows, look_around};
use yours_wishes::change::apply;

/// Gives the answers that the AI gave in first test 2, in the same order, and the first one again when no
/// other is left. The files, the clean point and
/// the hash are made as the real one has to make them. There is no merge and no call to an AI.
pub struct Recorded {
    pub fleet: Arc<dyn Fleet>,
    pub wishes: PathBuf,
    pub steps: Steps,
}

impl BuildAgain for Recorded {
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(async move {
            let unusable = |why: String| NoBuild::NotUsable { why };
            let wish = wish_of(order.old.id.as_str());
            let begun = Instant::now();
            let change = wish.answer(&self.wishes, order.number);
            let change = change.or_else(|| wish.answer(&self.wishes, 1));
            let change =
                change.ok_or_else(|| unusable("there is no recorded answer".to_owned()))?;
            let files = apply(&app_files("class-app-v2"), change.as_slice());
            let files = files.map_err(|error| unusable(error.to_string()))?;
            let old = order.old.build.as_ref().unwrap();
            let (hashes, check) = (hashes(&files), old.check.clone());
            let hash = BuildHash::of(&order.parent.on, &hashes, &check).unwrap();
            let new = NewBuild {
                version: order.version.clone(),
                parent: order.parent.point.clone(),
                files,
            };
            let point = self.fleet.publish(&new).await;
            let clean_point = point.map_err(|error| NoBuild::NotNow {
                why: error.to_string(),
            })?;
            let build = Build {
                hash,
                release: order.release.clone(),
                change,
                files: hashes,
                check,
                clean_point,
                made_by: old.made_by.clone(),
            };
            let what = format!("build {} for try {}", wish.id, order.number);
            self.steps.write(begun, &what);
            Ok(BuiltAgain {
                build,
                how: How::Rebuilt,
            })
        })
    }
}

/// Opens every page of the five worlds, and then says what it was told before: this run does not show
/// that two versions of a page are compared. While all five worlds are there, it waits until the script
/// has measured the memory.
pub struct Told {
    pub observations: Arc<dyn Observations>,
    pub work: PathBuf,
    pub steps: Steps,
}

impl Told {
    async fn looks(&self, name: &str, worlds: &Worlds<'_>, one: &TestWorld) -> String {
        let person = &worlds.check.scenes.as_slice()[0].person;
        let begun = Instant::now();
        let look = look_around(&*self.observations, &SystemClock, &one.app, person).await;
        self.steps.write(begun, &format!("look around in {name}"));
        match look {
            Ok(look) => {
                let good = |shows: &Shows| matches!(shows, Shows::Page { status: 200, .. });
                let good = look.pages.iter().filter(|page| good(&page.shows)).count();
                format!("{name}: {good} of {} pages", look.pages.len())
            }
            Err(error) => format!("{name}: {error}"),
        }
    }

    async fn is_measured(&self, says: &str) -> Result<(), std::io::Error> {
        let (holds, goes_on) = (self.work.join("holds"), self.work.join("goes-on"));
        let _ = std::fs::remove_file(&goes_on);
        // The script sees a whole file or none.
        let unfinished = self.work.join("holds.new");
        std::fs::write(&unfinished, says)?;
        std::fs::rename(&unfinished, &holds)?;
        while !goes_on.exists() {
            sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }
}

/// The code of a wish does not say which one it is, but the pages that its check opens do.
fn verdict(worlds: &Worlds<'_>) -> Verdict {
    let links = serde_json::to_string(&worlds.check.names).unwrap();
    if links.contains("Missed deadlines") {
        Verdict::Passed
    } else if links.contains("Messages to deal with") {
        Verdict::LooksDifferent
    } else {
        panic!("only {} and {} get as far as this", MISSED.id, PUT_AWAY.id)
    }
}

impl FourWay for Told {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            let mut said = Vec::new();
            for (name, one) in [
                ("old", worlds.old),
                ("old again", worlds.old_again),
                ("old with the wish", worlds.old_with_wish),
                ("new", worlds.new),
                ("new with the wish", worlds.new_with_wish),
            ] {
                said.push(self.looks(name, worlds, one).await);
            }
            let verdict = verdict(worlds);
            said.push(format!("the stand-in was told to say {verdict:?}"));
            let held = self.is_measured(&said.join(", ")).await;
            held.map_err(|error| {
                CheckError::Visit(VisitError::Store(
                    yours_core::ports::live::StoreError::Failed {
                        why: error.to_string(),
                    },
                ))
            })?;
            Ok(Compared {
                verdict,
                failure: None,
            })
        })
    }
}
