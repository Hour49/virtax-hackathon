//! The questions before something changes, and what a form gets that did not work.

use super::super::forms::{Decision, Deed, Ends};
use super::super::places::Unsure;
use super::super::stands::NotHere;
use super::super::{THE_APP, USE};
use super::parts::{
    Form, act, bright, button, card_field, decided, form, look_at, next_update, not_like, press,
    quote, to_copy, went_wrong,
};
use super::{Around, CHOOSE, MAKE, NOT_HERE, NotSent, Told, WHAT, says, why_not_here};
use crate::frame::{Says, TRIAL_NO, TRIAL_YES};
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::{Card, OwnerChecks};

/// "Keep this version?" They read once more why it will probably not come along, what the AI decided and what the test
/// can't tell, if there is something.
/// What the AI says about its test stands only on the first page.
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
    let not_told = if unsure.places.is_empty() {
        String::new()
    } else {
        look_at(unsure)
    };
    // That nobody knows it is no reason for or against a yes, so only the first page says so.
    let warning = if trying.owner_checks == OwnerChecks::NotTried {
        String::new()
    } else {
        next_update(&trying.owner_checks)
    };
    let below = format!(
        "{}{}{open}{warning}{}{}<p>It becomes your app. You can go back at any time.</p>{}",
        went_wrong(problem),
        quote(words),
        decided(&trying.cards),
        not_told,
        act(&[keep, more]),
    );
    Told::new(says(problem), "Keep this version?", below)
}

/// Every question that ends a trial says it.
const GOES_AWAY: &str = "What you saved while you tried it goes away too.";

/// "Remove this version?" It can't be undone, so its button is never the bright one. `card`: they want this one to be
/// different, so the button also says what comes next.
pub fn no(
    wish: &VersionId,
    words: &WishWords,
    card: Option<(u8, &Card)>,
    problem: Option<&Problem>,
    around: &Around<'_>,
) -> Told {
    let deed = Deed::Decide(Decision::No, wish);
    let (different, then, button) = match card {
        None => (String::new(), "", "<button>Remove it</button>".to_owned()),
        Some((number, card)) => (
            not_like(card),
            "<p>Then you write your wish again. Your words and this sentence are in the form already.</p>",
            card_field(number) + "<button>Remove it and write my wish again</button>",
        ),
    };
    let remove = press(TRIAL_NO, &deed, wish, &button, around);
    let below = format!(
        "{}{}{different}<p>{GOES_AWAY} Your own app stays as it is.</p>{then}{}",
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

/// Only the panel in the app sends one.
pub const NO_SUCH_PLACE: &str = "We don't know the place that you showed us any more. Your wish was not sent. Show us the place again, or send it without one.";

/// The form comes again, with what they typed.
pub fn not_sent(typed: &str, why: NotSent, around: &Around<'_>) -> Told {
    let (says, heading, problem) = match why {
        NotSent::Empty => (Says::NotUnderstood, MAKE, "Write your wish first."),
        NotSent::TooLong => (
            Says::NotUnderstood,
            MAKE,
            "That is too long. Use at most 4,096 characters.",
        ),
        NotSent::Unseen => (
            Says::NotUnderstood,
            MAKE,
            "There were characters in your words that nobody can see. We took them out. Read your wish and send it \
             again.",
        ),
        NotSent::NoSuchPlace => (Says::NotPossible, MAKE, NO_SUCH_PLACE),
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

/// Nobody can add to the app that they use.
pub fn not_here(typed: &str, why: NotHere, not_sent: &'static str) -> Told {
    let told = to_keep(NOT_HERE, not_sent, typed, bright(CHOOSE, THE_APP));
    let below = format!("{}{}", why_not_here(why), told.below);
    Told { below, ..told }
}

/// There can be no form. So nothing is lost, they can copy what they typed.
pub fn to_keep(heading: &'static str, why: &'static str, typed: &str, next: String) -> Told {
    let typed = to_copy(typed);
    let next = act(&[next]);
    let below = format!("<p>{why} You can copy it from here:</p>{typed}{next}");
    Told::new(Says::NotPossible, heading, below)
}
