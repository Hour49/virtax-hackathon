//! Reads what the owner says about the app (spec 05, "What the owner says about the app"). It is strict: a wrong
//! word in it would only show up as a page that nobody looked at.

use super::{AppFacts, BadJourney, check_journeys};
use scraper::Selector;
use serde::Deserialize;
use std::collections::BTreeSet;
use yours_core::formats::check::Action;
use yours_core::formats::journey::{Journey, JourneyId};
use yours_core::formats::{FormatOne, Route};
use yours_core::ids::ReleaseId;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "version")]
    _version: FormatOne,
    release: ReleaseId,
    known_pages: Vec<String>,
    shared_parts: Vec<String>,
    journeys: Vec<Journey>,
    /// Most apps have none.
    #[serde(default)]
    endless_pages: Vec<String>,
}

/// Why the file is refused. Each says where to look. Entries are counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BadFacts {
    #[error("it does not follow its format, at line {line}, column {column}")]
    NotTheFormat { line: usize, column: usize },
    #[error("release: it is about {0}")]
    OtherRelease(ReleaseId),
    #[error("{0} is empty")]
    Empty(&'static str),
    #[error("known_pages, entry {0}: it is not the absolute path of a page, without a query")]
    NotAPage(usize),
    #[error("{list}, entry {entry}: it is there twice")]
    Twice { list: &'static str, entry: usize },
    #[error("shared_parts, entry {0}: it is no CSS selector")]
    NotASelector(usize),
    #[error("journeys: {0}")]
    Journey(#[from] BadJourney),
    #[error("endless_pages, entry {0}: it is not in known_pages")]
    EndlessAndUnknown(usize),
    #[error("journeys: {journey} opens {page}, which is not in known_pages")]
    UnknownPage { journey: JourneyId, page: String },
}

/// Not empty, and no entry is there twice.
fn is_a_list(list: &'static str, entries: &[String]) -> Result<(), BadFacts> {
    let mut seen = BTreeSet::new();
    match entries.iter().position(|one| !seen.insert(one)) {
        Some(number) => Err(BadFacts::Twice {
            list,
            entry: number + 1,
        }),
        None if entries.is_empty() => Err(BadFacts::Empty(list)),
        None => Ok(()),
    }
}

fn is_a_page(path: &str) -> bool {
    !path.contains(['?', '#']) && Route::new(path).is_ok()
}

/// The first entry for which it is not true, counted from 1.
fn first_wrong(entries: &[String], is_right: impl Fn(&str) -> bool) -> Option<usize> {
    let wrong = entries.iter().position(|one| !is_right(one));
    wrong.map(|number| number + 1)
}

impl AppFacts {
    /// `text` is the owner's file for `release`.
    pub fn read(text: &[u8], release: &ReleaseId) -> Result<Self, BadFacts> {
        let file: File = serde_json::from_slice(text).map_err(|error| BadFacts::NotTheFormat {
            line: error.line(),
            column: error.column(),
        })?;
        if file.release != *release {
            return Err(BadFacts::OtherRelease(file.release));
        }
        if let Some(entry) = first_wrong(&file.known_pages, is_a_page) {
            return Err(BadFacts::NotAPage(entry));
        }
        is_a_list("known_pages", &file.known_pages)?;
        let is_selector = |text: &str| Selector::parse(text).is_ok();
        if let Some(entry) = first_wrong(&file.shared_parts, is_selector) {
            return Err(BadFacts::NotASelector(entry));
        }
        is_a_list("shared_parts", &file.shared_parts)?;
        if file.journeys.is_empty() {
            return Err(BadFacts::Empty("journeys"));
        }
        check_journeys(&file.journeys)?;
        let known_pages: BTreeSet<_> = file.known_pages.into_iter().collect();
        let is_known = |page: &str| known_pages.contains(page);
        if let Some(entry) = first_wrong(&file.endless_pages, is_known) {
            return Err(BadFacts::EndlessAndUnknown(entry));
        }
        if !file.endless_pages.is_empty() {
            is_a_list("endless_pages", &file.endless_pages)?;
        }
        for journey in &file.journeys {
            let steps = journey.scenes.as_slice().iter();
            for step in steps.flat_map(|scene| scene.steps.as_slice()) {
                let Action::Open(address) = step else {
                    continue;
                };
                let page = address
                    .as_str()
                    .split(['?', '#'])
                    .next()
                    .unwrap_or_default();
                if !known_pages.contains(page) {
                    return Err(BadFacts::UnknownPage {
                        journey: journey.id.clone(),
                        page: page.to_owned(),
                    });
                }
            }
        }
        Ok(Self {
            journeys: file.journeys,
            shared_parts: file.shared_parts,
            known_pages,
            endless_pages: file.endless_pages.into_iter().collect(),
        })
    }
}
