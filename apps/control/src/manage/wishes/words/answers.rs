//! The questions before something changes, and what a form gets that did not work.

use super::super::forms::{Decision, Deed, Ends};
use super::super::places::Unsure;
use super::super::{THE_APP, USE};
use super::parts::{
    Form, act, bright, button, form, look_at, press, quote, to_copy, tried, went_wrong,
};
use super::{Around, MAKE, NotSent, Told, WHAT, says};
use crate::frame::{Says, TRIAL_NO, TRIAL_YES};
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};

/// "Keep this version?" They read once more what the test can't tell.
pub fn yes(
    words: &WishWords,
    trying: &Trying,
    unsure: &Unsure,
    problem: Option<&Problem>,
    around: &Around<'_>,
) -> Told {
    // Until they have made room, no yes can work. So the trial is the bright way then.
    let is_full = problem == Some(&Problem::TooManyRecords);
    let (open, keep, more) = if is_full {
        let open = act(&[bright("Open the trial", around.trial)]);
        (open, "<button>Keep it</button>", String::new())
    } else {
        let keep = "<button class=\"main\">Keep it</button>";
        (String::new(), keep, try_some_more(around))
    };
    let deed = Deed::Decide(Decision::Yes, &trying.wish);
    let keep = press(TRIAL_YES, &deed, &trying.wish, keep, around);
    let below = format!(
        "{}{}{open}{}{}<p>It becomes your app. You can go back at any time.</p>{}",
        went_wrong(problem),
        quote(words),
        look_at(unsure),
        tried(&trying.says),
        act(&[keep, more]),
    );
    Told::new(says(problem), "Keep this version?", below)
}

/// Every question that ends a trial says it.
const GOES_AWAY: &str = "What you saved while you tried it goes away too.";

/// "Remove this version?" It can't be undone, so its button is never the bright one.
pub fn no(
    wish: &VersionId,
    words: &WishWords,
    problem: Option<&Problem>,
    around: &Around<'_>,
) -> Told {
    let deed = Deed::Decide(Decision::No, wish);
    let remove = press(TRIAL_NO, &deed, wish, "<button>Remove it</button>", around);
    let below = format!(
        "{}{}<p>{GOES_AWAY} Your own app stays as it is.</p>{}",
        went_wrong(problem),
        quote(words),
        act(&[remove, try_some_more(around)]),
    );
    Told::new(says(problem), "Remove this version?", below)
}

fn try_some_more(around: &Around<'_>) -> String {
    button("Try some more", around.trial)
}

/// They want another app while a wish is open.
pub fn ends(ends: Ends<'_>, words: &WishWords, to: &AppVersion, around: &Around<'_>) -> Told {
    let app = match to {
        AppVersion::Main => "the normal app",
        AppVersion::Wish(_) => "your other app",
    };
    let too = if ends.is_tried { GOES_AWAY } else { "" };
    let ends = Some(ends);
    let deed = Deed::Use { to, ends };
    let change = press(USE, &deed, to, "<button>Change my app</button>", around);
    let below = format!(
        "{}<p>It is made for the app that you use now. If you change to {app}, this wish ends. {too}</p>{}",
        quote(words),
        act(&[change, button("Leave it as it is", "/")]),
    );
    Told::new(Says::NotPossible, "This ends your wish", below)
}

/// The form comes again, with what they typed.
pub fn not_sent(typed: &str, why: NotSent, around: &Around<'_>) -> Told {
    let (says, heading, problem) = match why {
        NotSent::Empty => (Says::NotUnderstood, MAKE, "Write your wish first."),
        NotSent::TooLong => (
            Says::NotUnderstood,
            MAKE,
            "That is too long. Use at most 4,096 characters.",
        ),
        NotSent::TooOld => (
            Says::NotPossible,
            MAKE,
            "This page was too old, so your wish was not sent. Send it again.",
        ),
        NotSent::NoAnswer => (
            Says::Failed,
            "Did your wish arrive?",
            "Something went wrong on our side, and we don't know if your wish arrived. \
             Send it again: it counts only once.",
        ),
    };
    let again = Form {
        label: WHAT,
        typed,
        problem: Some(problem),
        ..Form::default()
    };
    Told::new(says, heading, form(&again, around))
}

/// They use the app of somebody else.
pub fn on_another_wish(typed: &str) -> Told {
    let why = "Your app is made from the wish of somebody else, and we can't add to such an app yet. \
               Your own wish was not sent.";
    let next = bright("Choose another app", THE_APP);
    to_keep("You can't change this app yet", why, typed, next)
}

/// There can be no form. So nothing is lost, they can copy what they typed.
pub fn to_keep(heading: &'static str, why: &'static str, typed: &str, next: String) -> Told {
    let typed = to_copy(typed);
    let next = act(&[next]);
    let below = format!("<p>{why} You can copy it from here:</p>{typed}{next}");
    Told::new(Says::NotPossible, heading, below)
}
