//! From the pages of the four-way comparison to one verdict about the build.

use yours_core::version::Verdict;

/// What the comparison says about one page, or about something that every page shares.
///
/// `Redesigned` and `NotCompared` both need somebody to look, and they are not the same. The owner's
/// yes lets a redesigned page pass. It can't stand in for a comparison that never ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageFinding {
    Same,
    /// The wish shows something else here, or does something else with data.
    Broken,
    /// The comparison ran to its end, and a person can judge what is left: a page of the wish looks
    /// different, or there is noise that nobody has listed. All else fits.
    Redesigned,
    /// Anything that kept us from knowing: a run that is missing or was cut off, a limit, a page that
    /// can't be read in another world either, a difference of the old app from itself that nobody can see
    /// on a page, a check without an answer.
    NotCompared,
}

/// The verdict for `Part::Comparison`. Give it every page, not only the first one that stands out:
/// a redesigned page must not hide one that was never compared. Without any page we know nothing.
pub fn verdict_of(pages: impl IntoIterator<Item = PageFinding>) -> Verdict {
    whole(pages.into_iter().map(|page| match page {
        PageFinding::Same => Verdict::Passed,
        PageFinding::Broken => Verdict::Failed,
        PageFinding::Redesigned => Verdict::LooksDifferent,
        PageFinding::NotCompared => Verdict::Unsure,
    }))
}

/// Many answers about one build as one. This is not the order of `Verdict`, which says which of two
/// answers to the *same* question counts: there, unsure gives way to passed. Here it does not.
pub(super) fn whole(verdicts: impl IntoIterator<Item = Verdict>) -> Verdict {
    let weight = |verdict: &Verdict| match verdict {
        Verdict::Passed => 0,
        Verdict::LooksDifferent => 1,
        Verdict::Unsure => 2,
        Verdict::Failed => 3,
    };
    let worst = verdicts.into_iter().max_by_key(weight);
    worst.unwrap_or(Verdict::Unsure)
}

#[cfg(test)]
mod tests {
    use super::PageFinding::{Broken, NotCompared, Redesigned, Same};
    use super::*;

    #[test]
    fn one_page_decides_for_all_in_any_order() {
        for (pages, verdict) in [
            (vec![], Verdict::Unsure),
            (vec![Same, Same], Verdict::Passed),
            (vec![Same, Redesigned], Verdict::LooksDifferent),
            // The owner's yes would let this one pass, if it did not say unsure.
            (vec![Redesigned, NotCompared, Same], Verdict::Unsure),
            (vec![Same, NotCompared], Verdict::Unsure),
            (vec![NotCompared, Broken, Redesigned], Verdict::Failed),
        ] {
            assert_eq!(verdict_of(pages.clone()), verdict, "{pages:?}");
            let back = pages.iter().rev().copied();
            assert_eq!(verdict_of(back), verdict, "{pages:?}, backwards");
        }
    }
}
