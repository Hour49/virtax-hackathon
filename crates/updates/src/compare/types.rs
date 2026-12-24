//! Input policy comes from the trusted runner/reviewer, never HTML annotations.

use std::collections::BTreeMap;
use yours_core::formats::release::{ContractName, OperationKind, OperationName, Rename};
use yours_core::ids::{ClassId, PersonId};
use yours_core::ports::guest::Page;
use yours_core::ports::versions::DataOperation;

/// A replay position, including identity: repeat visits to a route remain distinct.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PageKey {
    pub journey: String,
    /// Absolute action position within the journey, across scenes.
    pub step: u16,
    pub person: PersonId,
    pub route: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Complete,
    Missing,
    CutOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub state: RunState,
    pub pages: Vec<RecordedPage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedPage {
    pub key: PageKey,
    /// Relevant headers have already been selected by the trusted recorder.
    pub page: Page,
    pub operations: Vec<RecordedOperation>,
    /// Complete fetched style files, keyed by their local URL. No fetching during comparison.
    pub styles: BTreeMap<String, Vec<u8>>,
}

/// Core records people; the wrapper also retains authorized class scope from the data service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedOperation {
    pub data: DataOperation,
    pub classes: Vec<ClassId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Text,
    Attribute(String),
}

/// Exact unique element ID and field. Zero or multiple matches cannot authorize a mask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub element_id: String,
    pub field: Field,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    Rights,
    Name,
    BusinessNumber,
    Timestamp,
    RandomId,
}

/// Classified by trusted recording policy, not by an attribute in a hostile page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedField {
    pub place: Place,
    pub meaning: Meaning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSpec {
    pub key: PageKey,
    /// Unique element IDs for menu/header/footer/etc.; each is compared separately.
    pub shared_parts: Vec<String>,
    pub fields: Vec<ClassifiedField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    Timestamp,
    RandomId,
}

/// Only A/A2 differences at this exact replay position can activate this reviewed rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoiseRule {
    pub page: PageKey,
    pub place: Place,
    pub kind: NoiseKind,
}

/// Both sides are supplied by trusted adapters, not inferred from observed operation names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub contract: ContractName,
    pub operation: OperationName,
    pub kind: OperationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedCheck {
    Passed,
    Failed,
    Unknown,
}

/// Inclusive budgets; a larger input yields NeedsPerson(LimitExceeded), even against itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompareLimits {
    pub html_bytes: usize,
    pub dom_depth: usize,
    pub dom_nodes: usize,
    pub style_bytes: usize,
    pub pages_per_run: usize,
    pub operations_per_page: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareInput {
    pub a: Run,
    pub a2: Run,
    pub a_plus: Run,
    pub b: Run,
    pub b_plus: Run,
    pub pages: Vec<PageSpec>,
    pub known_routes: Vec<String>,
    pub noise: Vec<NoiseRule>,
    pub renames: Vec<Rename>,
    pub catalogs: Vec<CatalogEntry>,
    pub locked_check: LockedCheck,
    pub limits: CompareLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Untouched,
    Touched,
    Unknown,
}

/// Codes contain no page text, payload, expected check value or real-person record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonKind {
    NotBuiltYet,
    MissingRun,
    IncompleteRun,
    MissingPage,
    DuplicatePage,
    UnapprovedNoise,
    ProtectedNoise,
    InvalidNoiseRule,
    InvalidRename,
    LimitExceeded,
    InvalidHtml,
    UnreachedPages,
    UntouchedContent,
    StatusChanged,
    HeadersChanged,
    WriteDifference,
    ReadDifference,
    CheckFailed,
    CheckUnknown,
    Redesign,
    StylesChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub kind: ReasonKind,
    pub page: Option<PageKey>,
    /// Structural address/operation position only; never raw observed or expected content.
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Same,
    Failed(Reason),
    NeedsPerson(Reason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageComparison {
    pub classification: Classification,
    pub main: Verdict,
    pub shared: BTreeMap<String, Verdict>,
    pub styles: Verdict,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub pages: BTreeMap<PageKey, PageComparison>,
    /// Any failure wins over review; review wins over same.
    pub overall: Verdict,
    pub unreached_routes: Vec<String>,
}
