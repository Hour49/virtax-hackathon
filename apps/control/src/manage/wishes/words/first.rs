//! `/`: the wish, and then the ways to another app, to another wish and to the earlier ones.

use super::super::forms::Deed;
use super::super::places::Unsure;
use super::super::stands::{App, At, Became, Choice, Earlier, Now, Page};
use super::super::{THE_APP, USE};
use super::parts::{
    Form, act, ask_again, bright, button, decided, form, line, look_at, next_update, open_my_app,
    press, quote, sentence, tried, use_this, went_wrong,
};
use super::{Around, CHOOSE, MAKE, NEEDS_AI, NO_AI, NOT_HERE, Told, WHAT, says, why_not_here};
use crate::frame::{Says, TRIAL_NO, TRIAL_YES};
use yours_core::access::Role;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::{LAST_TRY, No};

pub fn page(page: &Page, still: bool, problem: Option<&Problem>, around: &Around<'_>) -> Told {
    let waits = matches!(
        page.now,
        Now::InLine { .. } | Now::Working { .. } | Now::Waits { .. }
    );
    // With a problem this answers a form, and a browser would load the address of that form.
    let changes = waits && !still && problem.is_none();
    // "Ask again" opens the form, so it is only there if a wish would be taken.
    let can_ask = no_wish(page, around).is_none() && !page.now.is_open();

    let mut below = went_wrong(problem) + &about(page, around);
    if waits {
        below += &waiting(changes);
    }
    below += &apps(&page.apps, can_ask.then_some("/?"), "", around);
    if matches!(page.now, Now::Own { .. } | Now::Normal) {
        below += &another(page, around);
    }
    below += &earlier(&page.earlier, can_ask);
    Told {
        says: says(problem),
        heading: heading(page, around),
        below,
        changes,
    }
}

pub fn only_the_app(page: &Page, around: &Around<'_>) -> Told {
    let below = [
        about(page, around),
        apps(&page.apps, None, "", around),
        UNKNOWN.to_owned(),
        earlier(&page.earlier, false),
    ];
    let heading = heading(page, around);
    Told::new(Says::Fine, heading, below.concat())
}

/// Why no wish would be taken, whatever they type: the heading, and what stands below it. `None`: one would.
fn no_wish(page: &Page, around: &Around<'_>) -> Option<(&'static str, String)> {
    if !around.has_ai {
        return Some((NO_AI, NEEDS_AI.to_owned()));
    }
    let choose = || act(&[button(CHOOSE, THE_APP)]);
    page.not_here
        .map(|why| (NOT_HERE, why_not_here(why).to_owned() + &choose()))
}

/// Where the form would be.
fn no_form((heading, why): (&str, String)) -> String {
    format!("<h2>{heading}</h2>{why}")
}

pub fn heading(page: &Page, around: &Around<'_>) -> &'static str {
    match &page.now {
        Now::NoWish | Now::Again { .. } => {
            no_wish(page, around).map_or(MAKE, |(heading, _)| heading)
        }
        Now::InLine { .. } => "Your wish is in line",
        Now::Working { .. } => "We are working on your wish",
        Now::Waits { .. } => "Your wish has to wait",
        Now::Ready { .. } => "Your wish is ready to try",
        Now::Own { .. } => "This is your app now",
        Now::Normal => "You use the normal app",
        Now::Over { .. } => "This trial is over",
        Now::NotBuilt { no, .. } if is_there(no) => "You don't need a wish for this",
        Now::NotBuilt { .. } => "We didn't build this wish",
        Now::OutOfDate { .. } => "This wish is out of date",
    }
}

/// What has become of the wish, or which app they use now.
fn about(page: &Page, around: &Around<'_>) -> String {
    let say_again = |told: &str, label, words| say_again(told, label, words, page, around);
    match &page.now {
        Now::NoWish | Now::Again { .. } if no_wish(page, around).is_some() => {
            let why = no_wish(page, around).map(|(_, why)| why);
            why.unwrap_or_default() + &act(&[open_my_app(around)])
        }
        Now::NoWish => {
            let first = Form {
                label: WHAT,
                example: around.role.and_then(example),
                ..Form::default()
            };
            form(&first, around) + SAFE
        }
        Now::Again { words, card } => {
            // Nothing is sent for them. They write what they want in place of the sentence.
            let not_like_this = card
                .as_ref()
                .map(|card| format!("\n\nNot like this: {}", card.as_str()));
            let typed = words.as_str().to_owned() + &not_like_this.unwrap_or_default();
            let filled = Form {
                label: WHAT,
                typed: &typed,
                ..Form::default()
            };
            form(&filled, around) + SAFE
        }
        Now::InLine { words, before } => quote(words) + &in_line(*before),
        Now::Working {
            words,
            since,
            at,
            try_number,
            asks_if_okay,
        } => {
            let sent = since.map(|since| format!("You sent it {}. ", ago(around.now.since(since))));
            let sent = sent.unwrap_or_default();
            let steps = steps(*at, *try_number, *asks_if_okay, around.role);
            format!("{}{steps}<p>{sent}It can take a while.</p>", quote(words))
        }
        Now::Waits { words } => quote(words) + WAITS,
        Now::Ready {
            words,
            trying,
            unsure,
        } => ready(words, trying, unsure, around),
        Now::Own { words } => {
            // It is somebody else's app if there are no words. Then they have said no yes.
            // The page stands for as long as they use it. An update can have changed everybody's app since, and other
            // people can have joined this version, so it says only what the yes did.
            let theirs = words
                .as_ref()
                .map(|words| (quote(words), "When you said yes, only your app changed. "));
            let (words, only) = theirs.unwrap_or_default();
            let open = act(&[open_my_app(around)]);
            format!("{words}<p>{only}You can go back at any time.</p>{open}")
        }
        Now::Normal => kept(&page.apps).to_owned(),
        Now::Over { words } => say_again(NOT_CHANGED, "Say it another way", words),
        Now::NotBuilt { words, no } => not_built(words, no, page, around),
        Now::OutOfDate { words } => say_again(&sentence(&Problem::Changed), "Your wish", words),
    }
}

/// Also if an update ended the trial, or they went to another app: then their app is not "as it was before".
const NOT_CHANGED: &str = "<p>The trial changed nothing in your own app.</p>";
const UNKNOWN: &str = "<p>We can't say right now how your latest wish stands. <a class=\"inline\" href=\"/\">Look again</a></p>";
const SAFE: &str =
    "<p>Only your own app changes. You try it first, and you can always go back.</p>";
const WAITS: &str =
    "<p>We can't go on with your wish right now. It is kept. We try again by ourselves.</p>";

/// Only if they can go back to every app of theirs. Otherwise its line below says what became of it.
fn kept(apps: &[App]) -> &'static str {
    let mut own = apps.iter().filter(|app| app.version != AppVersion::Main);
    if own.all(|app| app.is == Choice::Possible) {
        "<p>Your own app is kept.</p>"
    } else {
        ""
    }
}

/// For the first wish. We don't know what somebody in an app package could want.
fn example(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Pupil => "Split long tasks into short steps and let me tick them off.",
        Role::Teacher => "Show me who has missed two deadlines in a row.",
        Role::Parent => "Show me one page with everything for this week.",
        Role::Of(_) => return None,
    })
}

/// What became of a wish (`told` is markup), and the form with its words, so that nobody has to type them twice.
/// If there can be no form, the words stand above: they alone say which wish the page is about.
fn say_again(
    told: &str,
    label: &'static str,
    words: &WishWords,
    page: &Page,
    around: &Around<'_>,
) -> String {
    if let Some(why) = no_wish(page, around) {
        return format!("{}{told}{}", quote(words), no_form(why));
    }
    let filled = Form {
        label,
        typed: words.as_str(),
        ..Form::default()
    };
    told.to_owned() + &form(&filled, around)
}

fn another(page: &Page, around: &Around<'_>) -> String {
    if let Some(why) = no_wish(page, around) {
        return no_form(why);
    }
    let empty = Form {
        label: WHAT,
        ..Form::default()
    };
    let form = form(&empty, around);
    format!("<h2>Make another wish</h2><p>It is added to the app that you use now.</p>{form}")
}

pub fn in_line(before: usize) -> String {
    match before {
        0 => "<p>It is next.</p>".to_owned(),
        1 => "<p>1 wish of somebody else comes first.</p>".to_owned(),
        more => format!("<p>{more} wishes of other people come first.</p>"),
    }
}

/// Each step as it reads when it is done, while we are at it, and before that. The first never comes later,
/// and once the last is done, the page shows the trial.
const STEPS: [(At, &str, &str, &str); 5] = [
    (
        At::AsksIfOkay,
        "We checked what your wish is for",
        "We are checking if your wish is okay",
        "",
    ),
    (
        At::WritesTest,
        "The test is written",
        "We are writing a test for it",
        "Then we write a test for it",
    ),
    (
        At::WritesCode,
        "It is built",
        "We are building it",
        "Then we build it",
    ),
    (
        At::RunsTest,
        "It passed the test",
        "We are testing it in an invented school",
        "Then we test it in an invented school",
    ),
    (
        At::GetsReady,
        "",
        "We are getting it ready for you",
        "Then you try it",
    ),
];

fn steps(at: At, try_number: u8, asks_if_okay: bool, role: Option<Role>) -> String {
    // Only an app package has such roles.
    let is_school = !matches!(role, Some(Role::Of(_)));
    let named = |text: &str| match is_school {
        true => text.to_owned(),
        false => text.replace("in an invented school", "with invented people"),
    };
    let mut lines = String::new();
    let mut is_done = true;
    // It would say something about a wish that nobody has judged.
    let its = STEPS
        .into_iter()
        .filter(|(step, ..)| asks_if_okay || *step != At::AsksIfOkay);
    for (step, done, doing, later) in its {
        let (kind, mark, text) = if step == at {
            is_done = false;
            let text = one_more_try(at, try_number).unwrap_or_else(|| named(doing));
            (" class=\"now\" aria-current=\"step\"", "●", text)
        } else if is_done {
            ("", "✓", done.to_owned())
        } else {
            (" class=\"later\"", "○", named(later))
        };
        lines += &format!("<li{kind}><span aria-hidden=\"true\">{mark}</span>{text}</li>");
    }
    format!("<ol class=\"steps\" role=\"list\">{lines}</ol>")
}

/// Only what the AI answers has several tries. The page gives no reason: a try is also used up when the answer of
/// the AI was cut off or got lost.
fn one_more_try(at: At, try_number: u8) -> Option<String> {
    let doing = match at {
        At::AsksIfOkay => "We are checking your wish again",
        At::WritesTest => "We are writing the test again",
        At::WritesCode => "We are building it again",
        At::RunsTest | At::GetsReady => return None,
    };
    (try_number > 1).then(|| format!("{doing} (try {try_number} of {LAST_TRY})"))
}

/// The seconds are those of `super::SECONDS`.
fn waiting(changes: bool) -> String {
    let looks = if changes {
        "This page reloads every 10 seconds. <a class=\"inline\" href=\"/?still\">Stop reloading</a>"
    } else {
        "This page stays as it is. <a class=\"inline\" href=\"/\">Look again</a>"
    };
    format!(
        "<p>You can close this page. You find your wish under \"My wishes\".</p><p class=\"quiet\">{looks}</p>"
    )
}

fn ready(words: &WishWords, trying: &Trying, unsure: &Unsure, around: &Around<'_>) -> String {
    format!(
        "{}{}<p>It is your own app with the change. While you try it, nothing is sent to others.</p>\
         <p>You can try it for {}. Until you say yes, your app stays as it is.</p>{}{}{}{}\
         <h2>Did you try it?</h2>{}",
        quote(words),
        act(&[bright("Try it", around.trial)]),
        left(trying.until.since(around.now)),
        next_update(&trying.owner_checks),
        decided(&trying.cards),
        look_at(unsure),
        tried(&trying.says),
        act(&[button("Keep it", TRIAL_YES), button("Remove it", TRIAL_NO)]),
    )
}

/// The app can do it already.
fn is_there(no: &No) -> bool {
    matches!(no, No::Already { .. })
}

fn not_built(words: &WishWords, no: &No, page: &Page, around: &Around<'_>) -> String {
    let open = if is_there(no) {
        act(&[open_my_app(around)])
    } else {
        String::new()
    };
    let told = sentence(no) + judged(no) + &open;
    say_again(&told, once_more(no), words, page, around)
}

/// Markup. The other reasons come from us alone.
pub fn judged(no: &No) -> &'static str {
    if matches!(no, No::NotOkay { .. }) {
        "<p>An AI judged your words, and it can be wrong.</p>"
    } else {
        ""
    }
}

/// Above their words. Only somebody whose words were the reason needs other ones.
pub fn once_more(no: &No) -> &'static str {
    match no {
        No::Already { .. } => "Did you mean something else?",
        No::NotOkay { .. }
        | No::OtherPeople
        | No::SharedData
        | No::AtATime
        | No::Scripts
        | No::Outside
        | No::OnlyLooks
        | No::NoChange
        | No::NoCheck
        | No::NoCode => "Say it another way",
        No::NoAnswer | No::Updated | No::WaitsForUpdate | No::Owner { .. } => "Your wish",
    }
}

/// Whoever has only the normal app is not asked. `ask`: where the form for a wish is, as `ask_again` wants it, if one would be taken.
pub fn apps(apps: &[App], ask: Option<&str>, share: &str, around: &Around<'_>) -> String {
    if apps.is_empty() {
        return String::new();
    }
    let lines = apps.iter().map(|app| {
        let mut is = choice(app, ask, around);
        if app.is == Choice::InUse && app.version != AppVersion::Main {
            is += share;
        }
        match &app.words {
            Some(words) => line(words, &is),
            None => format!("<li><p>The normal app</p>{is}</li>"),
        }
    });
    let lines: String = lines.collect();
    format!("<h2>Which app do you use?</h2><ul class=\"apps\" role=\"list\">{lines}</ul>")
}

fn choice(app: &App, ask: Option<&str>, around: &Around<'_>) -> String {
    match app.is {
        Choice::InUse => "<p class=\"using\">You use this</p>".to_owned(),
        Choice::Possible => {
            let (to, button) = (&app.version, use_this(app.words.as_ref()));
            press(USE, &Deed::Use { to, ends: None }, to, &button, around)
        }
        Choice::LeftBehind => {
            let why = "<p class=\"quiet\">It doesn't work with the last update of the app.</p>";
            let again = match (&app.version, &app.words, ask) {
                (AppVersion::Wish(wish), Some(words), Some(at)) => ask_again(at, wish, words),
                (AppVersion::Wish(_) | AppVersion::Main, _, _) => String::new(),
            };
            format!("{why}{again}")
        }
        Choice::Updating => "<p class=\"quiet\">One moment, we are updating.</p>".to_owned(),
    }
}

fn earlier(earlier: &[Earlier], can_ask: bool) -> String {
    if earlier.is_empty() {
        return String::new();
    }
    let lines = earlier.iter().map(|one| {
        let became = match one.became {
            Became::NotKept => "Not kept",
            Became::NotBuilt => "Not built",
            Became::OutOfDate => "Out of date",
        };
        let mut then = format!("<p class=\"quiet\">{became}</p>");
        if can_ask {
            then += &ask_again("/?", &one.wish, &one.words);
        }
        line(&one.words, &then)
    });
    let lines: String = lines.collect();
    format!(
        "<details><summary>Earlier wishes</summary><ul class=\"apps\" role=\"list\">{lines}</ul></details>"
    )
}

const HOUR: u64 = 3_600;
const DAY: u64 = 24 * HOUR;

fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => "just now".to_owned(),
        60..HOUR => format!("{} ago", count(seconds / 60, "minute")),
        HOUR..DAY => format!("{} ago", count(seconds / HOUR, "hour")),
        DAY.. => format!("{} ago", count(seconds / DAY, "day")),
    }
}

/// Rounded down, so that no page promises more time than there is. Days come with their hours, or a new trial of 7
/// days would have "6 more days".
fn left(seconds: u64) -> String {
    let (days, hours) = (seconds / DAY, seconds % DAY / HOUR);
    match (days, hours) {
        (0, 0) => "less than an hour".to_owned(),
        (0, _) => count(hours, "more hour"),
        (_, 0) => count(days, "more day"),
        (_, _) => format!("{} and {}", count(days, "more day"), count(hours, "hour")),
    }
}

/// `1 day`, `2 days`
fn count(number: u64, what: &str) -> String {
    let end = if number == 1 { "" } else { "s" };
    format!("{number} {what}{end}")
}
