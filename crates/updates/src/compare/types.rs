//! What is compared, and what can come out of it. All of it but the pages comes from us: nothing in a page
//! can say what is noise, or what it shares with other pages.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::RenamedOperation;
use yours_core::ids::PersonId;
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
    /// The reviewed list of the release, with the names of operations and of their fields.
    pub renames: Vec<RenamedOperation>,
    /// What the check of the wish says about the version that is tested.
    pub locked_check: LockedCheck,
    /// The addresses of all pages, without a query.
    pub known_pages: BTreeSet<String>,
    /// Whose name is whose, from the data that the worlds are copies of, and never from a page.
    pub people: BTreeMap<PersonId, String>,
    /// What each journey types or chooses in a form. The pages of the check have what the check typed.
    pub typed: BTreeMap<JourneyId, Vec<String>>,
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
    /// Cut off, because its pages together are over our limit. The next time they would be, too.
    Full,
    Missing,
}

/// What one step came to in one world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedStep {
    /// The page before had the link, form or field that this step needs. If not, this is the page at the
    /// address where the step ended with the wish, or without it if the wish took it away. So there is
    /// always a page to compare with. `contracts/journey` says what happens if nobody knows that address.
    pub possible: bool,
    /// Where the step ended, with the query. Without a page it is the address that was asked for.
    pub address: String,
    /// It has only the headers that count.
    pub page: Result<Page, NoPage>,
    /// In the order in which they arrived. If there is no page, these are the first ones, or none.
    pub operations: Vec<DataOperation>,
    /// The whole style files of the page, by their address. Also those that another one imports.
    pub styles: BTreeMap<String, Vec<u8>>,
}

/// Why a step has no page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoPage {
    /// The app answered, and the router does not show it, or nobody follows such a redirect.
    NotShown,
    /// No answer came in time. Nobody knows what the request saved, so the rest of the journey counts as
    /// missing in this world.
    NoAnswer,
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

/// What only a person can judge. If several are true, the last one of them here is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Look {
    /// The wish touches this part of the page, or this style file, and doesn't make the same difference as
    /// before.
    LooksDifferent,
    /// The old app differs from itself here, and it is not the form ID.
    Noise,
    /// A list is read in pieces, and nobody knows if they are all of it. No page has to show that. Whoever looks at the two
    /// pages sees the other two anyway, and hears of this one only by its name. So it counts most.
    ReadInPieces,
}

/// Why the comparison could not be finished. If several are true, the last one of them here is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    CheckUnknown,
    /// There are no steps at all.
    NothingToCompare,
    MissingStep,
    CutOffRun,
    /// The pages of one world together are over a limit.
    FullRun,
    MissingRun,
    /// The old app did something else the second time: a step, a status, a header, a save or a read. Nobody
    /// knows then what the version has to do there.
    ControlsDiffer,
    /// A page is over a limit of the page reader. If only the version has such a page, it is a `Fault`.
    TooMuch,
    /// The same for a page that is not UTF-8.
    Unreadable,
    /// The same for an answer that is not shown.
    NotShown,
    /// No answer came in time, and not only from the version.
    NoAnswer,
    /// Only the version gave no answer in time. That can be a hiccup, so the whole update counts it: the same
    /// step in two rounds is a fault. It only sees what is named, so all that testing again may settle comes
    /// before.
    SilentVersion,
    /// Our own list or selector is wrong, so testing again doesn't help.
    BadRenames,
    BadSelector,
}

/// What is wrong with the version. If several are true, the last one of them here is named, because it can
/// be the reason for the others: a step that can't be done saves nothing either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    CheckFailed,
    Headers,
    /// The wish doesn't change this style file, and it is not the one of the new app.
    Styles,
    /// The same for a part of the page.
    Content,
    /// It names somebody whom neither the old version nor the new app names at this step (spec 05, "Names of people").
    Names,
    Reads,
    Saves,
    Status,
    /// The step can't be done any more, or it can although the new app took it away.
    Way,
    /// Only the version has a page here that is over a limit of the page reader. It counts more than `Way`,
    /// because nobody finds the link for the next step on such a page.
    TooMuch,
    /// The same for a page that is not UTF-8.
    Unreadable,
    /// The same for an answer that the router does not show, or a redirect that nobody follows.
    NotShown,
}
