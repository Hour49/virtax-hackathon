//! What stands in the panel about the changes of others (spec 13): the two places `others` and `share`, and the trial of a change
//! that somebody else has made. No I/O.

use super::{GOES_AWAY, Keep, NOT_YET, Piece, READY, Ways, act, back, bright, hidden};
use crate::frame::{Says, TRIAL_NO, TRIAL_YES};
use crate::manage::shared::slots::{self, Line, SEES, wished_for};
use crate::manage::shared::{Deed, EPOCH, VERSION};
use crate::manage::wishes::words::Around;
use yours_core::ids::VersionId;
use yours_core::version::WishWords;
use yours_sharing::opening::Standing;
use yours_sharing::openings::Trying;

/// Finished markup for the two places. Empty: nothing stands there.
#[derive(Default)]
pub struct Places {
    /// Below the form for a wish.
    pub others: String,
    /// On the line of the person's own change that is in use.
    pub share: String,
}

/// `own`: their own change that is in use, and how it stands.
pub fn places(
    lines: &[Line<'_>],
    own: Option<(&VersionId, Standing)>,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Places {
    let manage = ways.manage.trim_end_matches('/');
    let share = own.and_then(|(version, standing)| {
        slots::share_from(manage, version, Some(standing), around.field)
    });
    Places {
        others: slots::others(lines, around.field).unwrap_or_default(),
        share: share.unwrap_or_default(),
    }
}

/// On `app`, while they try it. A wish of their own waits until that is over, so there is no form.
pub fn ready(name: &str, words: &WishWords, around: &Around<'_>) -> Piece {
    let below = format!(
        "{}<p>{SEES} Your own app stays as it is until you say yes.</p>{}",
        wished_for(name, words),
        act(&[bright("Try it", around.trial)])
    );
    Piece::new("ready", READY, READY, below)
}

/// The small strip on `try`. **What it sees and what a yes changes stand above the button.** The AI's cards are for whoever wished.
pub fn trying(
    name: &str,
    it: &Trying,
    can_keep: Keep,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Piece {
    let no = format!("<a class=\"button\" href=\"{}&amp;no\">No</a>", ways.wish());
    let (says_so, act) = match can_keep {
        Keep::Now => {
            let deed = Deed::Yes(&it.version, it.epoch);
            let button = "<button class=\"main\">Keep it</button>";
            let keep = decides(TRIAL_YES, &deed, it, button, around);
            let yes =
                format!("{SEES} If you keep it: from then on it can save and send in your name.");
            (yes, act(&[no, keep]))
        }
        Keep::NotYet => (format!("{SEES} {NOT_YET}"), act(&[no])),
        Keep::Never => {
            let cant = "This change can't start, so this is the normal app. You can't keep what you haven't seen.";
            (cant.to_owned(), act(&[no]))
        }
    };
    let below = format!(
        "<p>{says_so}</p>{act}<details><summary>More</summary>{}</details>",
        wished_for(name, &it.words)
    );
    Piece::new("trying", "Keep it?", "You are trying it", below)
}

/// There is no "build it again": the wish is somebody else's.
pub fn no(it: &Trying, ways: Ways<'_>, around: &Around<'_>) -> Piece {
    let deed = Deed::No(&it.version, it.epoch);
    let button = "<button class=\"main wide\">Just remove it</button>";
    let below = format!(
        "{}<p class=\"quiet\">{GOES_AWAY} Your own app stays as it is.</p><p>{}</p>",
        decides(TRIAL_NO, &deed, it, button, around),
        back("Try some more", ways)
    );
    Piece::new("why", "Keep it?", "Remove this change?", below)
}

/// The epoch says which trial it is about, so an old strip can't answer a later one.
fn decides(
    to: &'static str,
    deed: &Deed<'_>,
    it: &Trying,
    button: &str,
    around: &Around<'_>,
) -> String {
    format!(
        "<form method=\"post\" action=\"{to}\">{}{}{}{button}</form>",
        (around.field)(&deed.to_string()),
        hidden(VERSION, it.version.as_str()),
        hidden(EPOCH, &u64::from(it.epoch).to_string())
    )
}

impl Piece {
    /// Above everything else: why a button did not work.
    pub fn because(self, (says, why): (Says, &str)) -> Self {
        self.but(why).says(says)
    }
}
