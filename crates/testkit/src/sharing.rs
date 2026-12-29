//! The fake of `Factory`. The test decides what it finds.

use crate::fault::Faults;
use crate::lock;
use std::sync::Mutex;
use yours_core::Answer;
use yours_core::ids::{BuildHash, VersionId};
use yours_core::ports::sharing::{Factory, FactoryNotNow};
use yours_core::sharing::{FactoryPart, FactoryReport, Outcome};
use yours_core::version::VersionRecord;

type Judge = Box<dyn Fn(&VersionRecord, FactoryPart) -> Option<Outcome> + Send + Sync>;

pub struct FakeFactory {
    judge: Judge,
    seen: Mutex<Vec<VersionId>>,
    /// The next call fails like this.
    pub faults: Faults<(), FactoryNotNow>,
    /// The next report is about this build and not about the one that was asked for.
    pub mixes_up: Faults<(), BuildHash>,
}

impl FakeFactory {
    /// `None`: this part did not run.
    pub fn new(
        judge: impl Fn(&VersionRecord, FactoryPart) -> Option<Outcome> + Send + Sync + 'static,
    ) -> Self {
        Self {
            judge: Box::new(judge),
            seen: Mutex::default(),
            faults: Faults::default(),
            mixes_up: Faults::default(),
        }
    }

    /// Every version that came in, in order.
    pub fn seen(&self) -> Vec<VersionId> {
        lock(&self.seen).clone()
    }
}

impl Factory for FakeFactory {
    fn inspect<'a>(
        &'a self,
        version: &'a VersionRecord,
    ) -> Answer<'a, FactoryReport, FactoryNotNow> {
        Box::pin(async move {
            lock(&self.seen).push(version.id.clone());
            if let Some(error) = self.faults.take(&()) {
                return Err(error);
            }
            let build = version.build.as_ref().map(|build| build.hash.clone());
            let build = self.mixes_up.take(&()).or(build);
            let build = build.ok_or_else(|| FactoryNotNow {
                why: "a version without a build came into the factory".to_owned(),
            })?;
            let parts = FactoryPart::ALL.into_iter();
            let found = parts.filter_map(|part| Some((part, (self.judge)(version, part)?)));
            Ok(FactoryReport {
                build,
                found: found.collect(),
            })
        })
    }
}
