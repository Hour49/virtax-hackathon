//! The sides of an update that are not built yet. None of them does anything, and no update can begin
//! while one is missing. Take a name away together with its `impl` when its real side is there.

use std::collections::BTreeSet;
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId, UpdateId};
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, Itself, NewRelease, NoBuild, OldWithNew, OnePerson,
    OpenYeses, RecordsOfPeople, ReleaseError, Releases, TryOrder, Twice, Worlds, YesNotWritten,
};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::{OldVersionSafety, Verdict, VersionRecord};

const MISSING: [&str; 6] = [
    "Releases",
    "BuildAgain",
    "FourWay",
    "RecordsOfPeople",
    "OldWithNew",
    "OpenYeses",
];

pub struct NotBuilt;

fn why() -> String {
    format!("not built yet: {}", MISSING.join(", "))
}

fn no_test<T>() -> Result<T, CheckError> {
    Err(VisitError::Store(StoreError::Failed { why: why() }).into())
}

/// `Updates::begin` reads the release first, so this is what refuses every update.
impl Releases for NotBuilt {
    fn release<'a>(&'a self, _: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        Box::pin(async { Err(ReleaseError::Failed { why: why() }) })
    }
}

impl BuildAgain for NotBuilt {
    fn one_try<'a>(&'a self, _: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(async { Err(NoBuild::NotNow { why: why() }) })
    }
}

impl FourWay for NotBuilt {
    fn compare<'a>(&'a self, _: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async { no_test() })
    }

    fn people(&self) -> BTreeSet<PersonId> {
        BTreeSet::new()
    }

    fn with_itself<'a>(&'a self, _: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async { no_test() })
    }
}

impl RecordsOfPeople for NotBuilt {
    fn are_found<'a>(&'a self, _: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError> {
        Box::pin(async { no_test() })
    }
}

impl OldWithNew for NotBuilt {
    fn test<'a>(
        &'a self,
        _: &'a UpdateId,
        _: &'a VersionRecord,
        _: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError> {
        Box::pin(async { no_test() })
    }
}

/// The wish builder does it. Without an update there is no switch that asks for it.
impl OpenYeses for NotBuilt {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        Box::pin(async { Err(YesNotWritten { why: why() }) })
    }
}
