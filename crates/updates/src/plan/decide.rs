//! The table in spec 05, "Decide".

use yours_core::version::{OldVersionSafety, VersionResult};

/// The app that the people of a version get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GoesTo {
    NewVersion,
    OldVersion,
    MainApp,
}

/// What we do next. The wish itself is always kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Then {
    Nothing,
    TryAgain,
    TellOwner,
    TellOwnerAndUser,
    AskOwner,
    WaitForParent,
    /// We don't know what a test says. A new build would not help, so this costs no try.
    TestAgain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decision {
    pub goes_to: GoesTo,
    pub then: Then,
}

pub fn decide(
    result: VersionResult,
    old_version: OldVersionSafety,
    has_tries_left: bool,
) -> Decision {
    let without_new = match old_version {
        OldVersionSafety::Safe => GoesTo::OldVersion,
        OldVersionSafety::Unsafe => GoesTo::MainApp,
    };
    let (goes_to, then) = match result {
        VersionResult::Passed => (GoesTo::NewVersion, Then::Nothing),
        VersionResult::Failed if has_tries_left => (without_new, Then::TryAgain),
        VersionResult::Failed => match old_version {
            OldVersionSafety::Safe => (without_new, Then::TellOwner),
            OldVersionSafety::Unsafe => (without_new, Then::TellOwnerAndUser),
        },
        VersionResult::NeedsPerson => (without_new, Then::AskOwner),
        VersionResult::ParentFailed => (without_new, Then::WaitForParent),
        VersionResult::Unsure => (without_new, Then::TestAgain),
    };
    Decision { goes_to, then }
}
