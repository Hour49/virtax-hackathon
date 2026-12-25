//! The pages that the owner compares before an answer (spec 05, "Side by side").

use super::said::place_of;
use super::{MOST_KEPT_BYTES, MOST_KEPT_PAIRS};
use crate::compare::{CompareInput, Comparison, Look, RecordedStep, Verdict};
use yours_core::formats::Route;
use yours_core::ports::kept_pages::{Differs, KeptPage, PagePair};

/// Every step that a person has to look at. What does not fit or can't be shown is named, so nobody says yes
/// without knowing that there is more.
pub(super) fn differs(input: &CompareInput, comparison: &Comparison) -> Differs {
    let mut all = Differs::default();
    let mut bytes = 0;
    for (key, verdict) in &comparison.steps {
        let Verdict::NeedsPerson(reason) = verdict else {
            continue;
        };
        let in_pieces = reason.kind == Look::ReadInPieces;
        all.in_pieces |= in_pieces;
        let place = place_of(input, key);
        let old = input.a_plus.steps.get(key).and_then(page);
        let new = input.b_plus.steps.get(key).and_then(page);
        let Some((old, new)) = old.zip(new) else {
            all.left_out.push(left_out(place, in_pieces));
            continue;
        };
        let mut pairs = all.pairs.iter_mut();
        if let Some(pair) = pairs.find(|pair| pair.old == old && pair.new == new) {
            pair.in_pieces |= in_pieces;
            continue;
        }
        let more = old.bytes() + new.bytes();
        if all.pairs.len() < MOST_KEPT_PAIRS && bytes + more <= MOST_KEPT_BYTES {
            bytes += more;
            all.pairs.push(PagePair {
                place,
                old,
                new,
                in_pieces,
            });
        } else {
            all.left_out.push(left_out(place, in_pieces));
        }
    }
    all
}

/// The owner sees nothing of this step but its line. So what no page would show stands there too.
fn left_out(place: String, in_pieces: bool) -> String {
    if in_pieces {
        format!("{place}: it reads a list in smaller pieces, and it may look different too")
    } else {
        place
    }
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
