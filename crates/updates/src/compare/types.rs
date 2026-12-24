//! What is compared, and what can come out of it. All of it but the pages comes from us: nothing in a page
//! can say what is noise, or what it shares with other pages.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::Rename;
use yours_core::ids::{ClassId, PersonId};
use yours_core::ports::guest::Page;
use yours_core::ports::versions::DataOperation;

/// One step of a journey. The second visit to a page is a step of its own, so it can't hide behind the
/// first one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepKey {
    pub journey: JourneyId,
    /// Counted through all scenes of the journey.
    pub step: u16,
    pub person: PersonId,
}

/// Five recordings of the same journeys, and what we know besides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareInput {
    /// The old app.
    pub a: Run,
    /// The old app once more. What differs between the two is noise.
    pub a2: Run,
    /// The old app with the wish.
    pub a_plus: Run,
    /// The new app.
    pub b: Run,
    /// The new app with the wish: the version that is tested.
    pub b_plus: Run,
    /// Every step of every journey.
    pub steps: BTreeSet<StepKey>,
    /// What every page shares, as CSS selectors: `head`, `header`, `nav` and `footer` in the class app. Each
    /// is compared on its own. Otherwise a wish that adds a line to the menu would touch every page.
    pub shared_parts: Vec<String>,
    /// The reviewed list of the release.
    pub renames: Vec<Rename>,
    /// What the check of the wish says about the version that is tested.
    pub locked_check: LockedCheck,
    /// The addresses of all pages, without a query.
    pub known_pages: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub state: RunState,
    pub steps: BTreeMap<StepKey, RecordedStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Complete,
    CutOff,
    Missing,
}

/// What one step came to in one world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedStep {
    /// The page before had the link, form or field that this step needs. If not, this is the page at the
    /// address where the step ended with the wish, or without it if the wish took it away. So there is
    /// always a page to compare with.
    pub possible: bool,
    /// Where the step ended, with the query.
    pub address: String,
    /// It has only the headers that count.
    pub page: Page,
    /// In the order in which they arrived.
    pub operations: Vec<RecordedOperation>,
    /// The whole style files of the page, by their address.
    pub styles: BTreeMap<String, Vec<u8>>,
}

/// Core's operation names the people. The contract also compares whose class it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedOperation {
    pub data: DataOperation,
    pub classes: Vec<ClassId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedCheck {
    Passed,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// One for each step in `CompareInput::steps`.
    pub steps: BTreeMap<StepKey, Verdict>,
    /// The worst of them, and of what concerns the whole version.
    pub overall: Verdict,
    /// Known pages that no step opened in the version that is tested. We found out nothing about them.
    pub unreached: BTreeSet<String>,
}

/// From the one that counts least to the one that counts most.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Same,
    /// The owner looks at both versions side by side and decides.
    NeedsPerson(Reason<Look>),
    /// The comparison could not be finished. A yes of the owner doesn't settle that.
    Unsure(Reason<Gap>),
    Failed(Reason<Fault>),
}

/// It goes to the AI and into the log, so nothing in it comes from a page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reason<Kind> {
    pub kind: Kind,
    /// `None`: it concerns the whole version.
    pub step: Option<StepKey>,
    /// Which shared part, and which node or operation as numbers.
    pub place: Option<String>,
}

/// What only a person can judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Look {
    /// The wish touches this part of the page, or this style file, and doesn't make the same difference as
    /// before.
    LooksDifferent,
    /// The old app differs from itself here, and it is not the form ID.
    Noise,
}

/// Why the comparison could not be finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    MissingRun,
    CutOffRun,
    MissingStep,
    /// There are no steps at all.
    NothingToCompare,
    /// The old app did something else the second time: a step, a status, a save or a read.
    ControlsDiffer,
    /// A page is over a limit of the page reader.
    TooMuch,
    /// A page is not UTF-8.
    Unreadable,
    CheckUnknown,
    BadRenames,
    BadSelector,
}

/// What is wrong with the version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    CheckFailed,
    /// The step can't be done any more, or it can although the new app took it away.
    Way,
    Status,
    Headers,
    /// The wish doesn't touch this part of the page, and it is not the one of the new app.
    Content,
    /// The same for a style file.
    Styles,
    Saves,
    Reads,
}
