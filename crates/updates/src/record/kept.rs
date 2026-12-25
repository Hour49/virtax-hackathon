//! The pages that the owner compares before an answer (spec 05, "Side by side").

use super::said::place_of;
use super::{MOST_KEPT_BYTES, MOST_KEPT_PAIRS};
use crate::compare::{CompareInput, Comparison, RecordedStep, Verdict};
use yours_core::formats::Route;
use yours_core::ports::kept_pages::{Differs, KeptPage, PagePair};

/// Every step that a person has to look at. What does not fit or can't be shown is named, so nobody says yes
/// without knowing that there is more.
pub(super) fn differs(input: &CompareInput, comparison: &Comparison) -> Differs {
    let mut all = Differs::default();
    let mut bytes = 0;
    let asked = comparison.steps.iter();
    for (key, _) in asked.filter(|(_, verdict)| matches!(verdict, Verdict::NeedsPerson(_))) {
        let place = place_of(input, key);
        let old = input.a_plus.steps.get(key).and_then(page);
        let new = input.b_plus.steps.get(key).and_then(page);
        let Some((old, new)) = old.zip(new) else {
            all.left_out.push(place);
            continue;
        };
        if all
            .pairs
            .iter()
            .any(|pair| pair.old == old && pair.new == new)
        {
            continue;
        }
        let more = old.bytes() + new.bytes();
        if all.pairs.len() < MOST_KEPT_PAIRS && bytes + more <= MOST_KEPT_BYTES {
            bytes += more;
            all.pairs.push(PagePair {
                place,
                old,
                new,
                in_pieces: false,
            });
        } else {
            all.left_out.push(place);
        }
    }
    all
}

/// `None`: it can't be shown as it was.
fn page(step: &RecordedStep) -> Option<KeptPage> {
    let page = step.page.as_ref().ok()?;
    let text = |bytes: &[u8]| std::str::from_utf8(bytes).ok().map(str::to_owned);
    let styles = step.styles.iter();
    let styles = styles.map(|(address, style)| Some((Route::new(address).ok()?, text(style)?)));
    Some(KeptPage {
        address: Route::new(&step.address).ok()?,
        html: text(&page.body)?,
        styles: styles.collect::<Option<_>>()?,
    })
}
