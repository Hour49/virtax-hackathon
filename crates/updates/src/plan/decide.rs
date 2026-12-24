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

pub fn decide(_: VersionResult, _: OldVersionSafety, _has_tries_left: bool) -> Decision {
    super::not_built()
}
