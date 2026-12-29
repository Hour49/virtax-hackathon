//! One step in all five worlds: everything that is wrong with it.
//!
//! - **A:** the old app. **A2:** the old app once more, so what differs between the two is noise.
//! - **A+:** the old app with the wish.
//! - **B:** the new app. **B+:** the new app with the wish. This is the version that is judged.
//!
//! This file puts the findings together. The rules for a page are in `pages.rs` and `lists.rs`, and docs/KNOWN.md says
//! where they are still wrong: they stop changes that do no harm, and they miss some faults.

use super::operations;
use super::types::{Fault, Gap, NoPage, RecordedStep, StepKey};
use super::{Found, OwnLists, names, pages, styles};
use std::collections::BTreeSet;
use yours_core::ports::guest::Page;
use yours_pages::{TooMuch, Tree};

/// What was found, and where. It never holds a word of a page.
pub(super) type Finding = (Found, Option<String>);

/// The worlds are A, A2, A+, B and B+.
pub(super) fn judge(key: &StepKey, five: [&RecordedStep; 5], lists: &OwnLists) -> Vec<Finding> {
    let mut findings = Vec::new();
    let way = as_before(five.map(|step| step.possible), Fault::Way);
    findings.extend(way.map(|found| (found, None)));
    let trees = five.map(read);
    findings.extend(trouble(&trees).map(|found| (found, None)));
    let answers = five.map(|step| step.page.as_ref());
    if let [Ok(a), Ok(a2), Ok(a_plus), Ok(b), answer] = answers {
        // If another world has no page, nobody knows if its operations are all there. If only the version has
        // none, those that we know are its first ones.
        if let Some(renames) = &lists.renames {
            let operations = five.map(|step| &step.operations[..]);
            findings.extend(operations::judge(operations, answer.is_err(), renames));
        }
        // A page over the router's limit is recorded without its real status.
        let is_known = !trees.iter().any(|tree| matches!(tree, Err(Gap::TooMuch)));
        if let (Ok(b_plus), true) = (answer, is_known) {
            let found = answers_fit([a, a2, a_plus, b, b_plus]);
            findings.extend(found.map(|found| (found, None)));
        }
    }
    if let [_, _, Ok(a_plus), Ok(b), Ok(b_plus)] = &trees {
        findings.extend(names::judge(key, lists.input, [a_plus.1, b.1, b_plus.1]));
    }
    if let [Ok(a), Ok(a2), Ok(a_plus), Ok(b), Ok(b_plus)] = &trees {
        let pages = [a, a2, a_plus, b, b_plus];
        let shared = lists.shared_parts.iter();
        let content = shared.flat_map(|shared| pages::judge(pages, shared));
        let styles = styles::judge(five.map(|step| &step.styles));
        findings.extend(
            content
                .chain(styles)
                .map(|(found, place)| (found, Some(place))),
        );
    }
    findings
}

/// Something that is right or wrong as a whole. What the wish doesn't change is as in the new app, and what it
/// changes is as in the old version.
pub(super) fn as_before<T: PartialEq>(
    [a, a2, a_plus, b, b_plus]: [T; 5],
    fault: Fault,
) -> Option<Found> {
    if a != a2 {
        return Some(Found::Gap(Gap::ControlsDiffer));
    }
    let right = if a == a_plus { b } else { a_plus };
    (b_plus != right).then_some(Found::Fault(fault))
}

fn answers_fit(five: [&Page; 5]) -> impl Iterator<Item = Found> {
    let status = as_before(five.map(|page| page.status), Fault::Status);
    // Each name on its own, because their order means nothing. And a header that the release changed can't be missing.
    let names = five
        .iter()
        .flat_map(|page| page.headers.iter().map(|(name, _)| name));
    let names: BTreeSet<_> = names.collect();
    let values = move |page: &Page, name: &String| -> Vec<String> {
        let of_it = page.headers.iter().filter(|(found, _)| found == name);
        of_it.map(|(_, value)| value.clone()).collect()
    };
    let headers = names
        .into_iter()
        .filter_map(move |name| as_before(five.map(|page| values(page, name)), Fault::Headers));
    status.into_iter().chain(headers)
}

/// `Err`: why nobody can read what this step showed.
fn read(step: &RecordedStep) -> Result<(Tree, &[u8]), Gap> {
    let page = step.page.as_ref().map_err(|why| match why {
        NoPage::NotShown => Gap::NotShown,
        NoPage::NoAnswer => Gap::NoAnswer,
    })?;
    // The reader would put the same character for each broken byte, and hide that they differ.
    std::str::from_utf8(&page.body).map_err(|_| Gap::Unreadable)?;
    match yours_pages::tree(&page.body) {
        Ok(tree) => Ok((tree, &page.body)),
        Err(TooMuch) => Err(Gap::TooMuch),
    }
}

/// If only the version has trouble, it is its fault. A silence can be a hiccup, so the first one is not.
fn trouble<T>([a, a2, a_plus, b, b_plus]: &[Result<T, Gap>; 5]) -> Option<Found> {
    let gap = |world: &Result<T, Gap>| world.as_ref().err().copied();
    let others = [a, a2, a_plus, b].into_iter().filter_map(gap).max();
    let own = gap(b_plus);
    if others.is_some() {
        return others.max(own).map(Found::Gap);
    }
    own.map(|own| match own {
        Gap::TooMuch => Found::Fault(Fault::TooMuch),
        Gap::Unreadable => Found::Fault(Fault::Unreadable),
        Gap::NotShown => Found::Fault(Fault::NotShown),
        Gap::NoAnswer => Found::Gap(Gap::SilentVersion),
        Gap::CheckUnknown
        | Gap::NothingToCompare
        | Gap::MissingStep
        | Gap::CutOffRun
        | Gap::FullRun
        | Gap::MissingRun
        | Gap::ControlsDiffer
        | Gap::SilentVersion
        | Gap::BadRenames
        | Gap::BadSelector => Found::Gap(own),
    })
}
