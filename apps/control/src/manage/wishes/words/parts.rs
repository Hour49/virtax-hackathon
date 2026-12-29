//! What several of these pages share, as markup.
//!
//! **Every text that is not ours becomes markup in this file,** so one look shows that each goes through
//! `escape`. Where only our own words belong, a function takes `&'static str`: nothing from outside is one.

use super::super::WISH;
use super::super::forms::Deed;
use super::super::places::Unsure;
use super::{Around, CARD, NUMBER, VERSION, WORDS};
use crate::frame::{TRIAL_NO, escape};
use std::fmt::Display;
use yours_core::access::Role;
use yours_core::ids::VersionId;
use yours_core::version::WishWords;
use yours_wishes::accept::Problem;
use yours_wishes::build::{Card, Misses, OwnerChecks};

/// The form for a wish.
#[derive(Clone, Copy, Default)]
pub struct Form<'a> {
    pub label: &'static str,
    /// What is in the field already.
    pub typed: &'a str,
    pub example: Option<&'static str>,
    /// Why the form is here again.
    pub problem: Option<&'static str>,
}

/// The field has no `maxlength`: a browser would cut a longer text without a word, and we say that it is too long.
pub fn form(form: &Form<'_>, around: &Around<'_>) -> String {
    let number = around.number;
    let (mut problem, mut example, mut about) = (String::new(), String::new(), String::new());
    if let Some(text) = form.problem {
        problem = format!("<p class=\"problem\" id=\"problem\">{text}</p>");
        about.push_str("problem ");
    }
    if let Some(text) = form.example {
        example = format!("<p class=\"quiet\" id=\"example\">For example: \"{text}\"</p>");
        about.push_str("example ");
    }
    format!(
        "<form method=\"post\" action=\"{WISH}\">{}{}{problem}<label for=\"words\">{}</label>{example}\
         <textarea id=\"words\" name=\"{WORDS}\" rows=\"3\" required dir=\"auto\" \
         aria-describedby=\"{about}ai\">{}</textarea>{}{}</form>",
        deed_field(&Deed::Wish { number }, around),
        hidden(NUMBER, number),
        form.label,
        in_a_field(form.typed),
        where_they_go(around.note),
        act(&["<button class=\"main\">Send my wish</button>".to_owned()]),
    )
}

/// What happens to the words in the field, which is described by all of it. A `note` takes the place of our own
/// sentence, with a paragraph for each line that says something.
pub fn where_they_go(note: Option<&str>) -> String {
    let lines = note.unwrap_or_default().lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty());
    let lines: String = lines
        .map(|line| format!("<p>{}</p>", escape(line)))
        .collect();
    if lines.is_empty() {
        "<p id=\"ai\">An AI service on the internet gets your words, exactly as you type them, and builds the change. \
         <strong>So no names, and nothing private.</strong></p>"
            .to_owned()
    } else {
        format!("<div id=\"ai\">{lines}</div>")
    }
}

/// What somebody typed, to copy it.
pub fn to_copy(typed: &str) -> String {
    let typed = in_a_field(typed);
    format!(
        "<textarea readonly rows=\"3\" dir=\"auto\" aria-label=\"What you typed\">{typed}</textarea>"
    )
}

/// A browser drops the first line break in a field, so it gets one of ours.
pub fn in_a_field(typed: &str) -> String {
    format!("\n{}", escape(typed))
}

pub fn deed_field(deed: &Deed<'_>, around: &Around<'_>) -> String {
    (around.field)(&deed.to_string())
}

/// The frame looks for exactly these letters. Any other `input` counts as one to fill in, and then the page
/// never loads itself again.
pub fn hidden(name: &'static str, value: &str) -> String {
    let value = escape(value);
    format!("<input type=\"hidden\" name=\"{name}\" value=\"{value}\">")
}

/// A form with nothing but a button, which is markup. `version` is the one that the deed is about.
pub fn press(
    to: &'static str,
    deed: &Deed<'_>,
    version: &dyn Display,
    button: &str,
    around: &Around<'_>,
) -> String {
    let deed = deed_field(deed, around);
    let version = hidden(VERSION, &version.to_string());
    format!("<form method=\"post\" action=\"{to}\">{deed}{version}{button}</form>")
}

/// The words of a wish. They can be 4,096 characters, so they scroll, also with the keyboard alone.
pub fn quote(words: &WishWords) -> String {
    let words = escape(words.as_str());
    format!(
        "<blockquote class=\"said wish\" tabindex=\"0\" dir=\"auto\" aria-label=\"Your wish\">{words}</blockquote>"
    )
}

/// What the AI says about its test. It is never cut: on a phone, nobody saw that such a box goes on.
pub fn tried(says: &str) -> String {
    let says = escape(says);
    format!(
        "<h2>What the test tried</h2><p class=\"quiet\">The AI that wrote the test says:</p>\
         <blockquote class=\"said\" dir=\"auto\" aria-label=\"What the test tried\">{says}</blockquote>"
    )
}

/// `to`: where "Not like this" leads, without the number. Markup.
pub fn card_lines(cards: &[Card], to: &str) -> String {
    let lines = (1_u8..).zip(cards).map(|(number, card)| {
        let says = escape(card.as_str());
        // `bdi` and no `dir`: a line of these lists with a `dir` is cut after three lines, and nobody would see that.
        format!(
            "<li><p><bdi>{says}</bdi></p><a class=\"inline\" href=\"{to}={number}\" \
             aria-label=\"Not like this: {says}\">Not like this</a></li>"
        )
    });
    let lines: String = lines.collect();
    format!(
        "<p>Your words left this open. The AI that built it says:</p>\
         <ul class=\"apps\" role=\"list\">{lines}</ul>"
    )
}

/// What the AI decided and their words left open. Without a card the page has no word about it: nobody checked that
/// nothing was decided.
pub fn decided(cards: &[Card]) -> String {
    if cards.is_empty() {
        return String::new();
    }
    let lines = card_lines(cards, &format!("{TRIAL_NO}?{CARD}"));
    format!(
        "<h2>What the AI decided for you</h2>{lines}<details><summary>How we know that</summary><p>For each \
         sentence, the AI also wrote steps. We played them on your version in an invented school, and they passed. \
         Nobody has checked if they fit the sentence.</p></details>"
    )
}

/// The card that they said "Not like this" to.
pub fn not_like(card: &Card) -> String {
    let says = escape(card.as_str());
    format!(
        "<p>You want this to be different:</p><blockquote class=\"said\" dir=\"auto\" \
         aria-label=\"What the AI decided\">{says}</blockquote>"
    )
}

/// For the form of that question. It has the number and never the text.
pub fn card_field(number: u8) -> String {
    hidden(CARD, &number.to_string())
}

/// If the version will come along at the next update. It stands above what the AI decided and what the test can't tell. If
/// all checks passed, the page has no word about it: that is no promise.
pub fn next_update(checks: &OwnerChecks) -> String {
    let says = match checks {
        OwnerChecks::Passed => return String::new(),
        OwnerChecks::NotTried => {
            "<p>We couldn't find out if this version will come along.</p>".to_owned()
        }
        OwnerChecks::Fails { role, misses } => format!(
            "<p>The owner of the app tests every update. One of these tests doesn't fit this version. {}, {}</p>\
             <p>So this version will probably not come along. We then try to build your wish again. If that doesn't \
             work, you keep this version for as long as that is safe. Otherwise you get the normal app.</p>",
            as_a(*role),
            what_it_misses(misses),
        ),
    };
    format!("<h2>At the next update</h2>{says}")
}

fn as_a(role: Role) -> String {
    let role = match role {
        Role::Pupil => "As a pupil",
        Role::Teacher => "As a teacher",
        Role::Parent => "As a parent",
        Role::Of(words) => return format!("As {}", words.as_str()),
    };
    role.to_owned()
}

fn what_it_misses(misses: &Misses) -> String {
    let quoted = |text: &str| format!("\"{}\"", shortened(text));
    match misses {
        Misses::Text(text) => {
            let text = quoted(text.as_str());
            format!("it looks for {text} on a page and doesn't find it.")
        }
        Misses::NotAbsent(text) => {
            let text = quoted(text.as_str());
            format!("it finds {text} on a page where it shouldn't be.")
        }
        Misses::Link(link) => {
            let link = quoted(link.as_str());
            format!("it looks for the link {link} and can't follow it.")
        }
        Misses::Form(form) => format!("it can't send the form {}.", quoted(form.as_str())),
        Misses::Else => "it finds a page that isn't as it should be.".to_owned(),
    }
}

/// What the test can't tell.
pub fn look_at(unsure: &Unsure) -> String {
    if unsure.places.is_empty() {
        return "<h2>Look around yourself</h2><p>A test can't see everything.</p>".to_owned();
    }
    let places = unsure.places.iter().map(|place| escape(place));
    let places: String = places.map(|place| format!("<li>{place}</li>")).collect();
    format!(
        "<h2>Look at this yourself</h2><p>The test can't tell if this is right:</p><ul>{places}</ul>\
         <details><summary>How we know that</summary><p>We take out one part of the change at a time and run \
         the test again. {}</p></details>",
        escape(&unsure.parts.join(" "))
    )
}

/// The sentence of a `No` or a `Problem`.
pub fn sentence(says: &dyn Display) -> String {
    format!("<p>{}</p>", escape(&says.to_string()))
}

/// What went wrong with the last click. It stands above all else.
pub fn went_wrong(problem: Option<&Problem>) -> String {
    let says = problem.map(|problem| escape(&problem.to_string()));
    let says = says.map(|says| format!("<p class=\"problem\">{says}</p>"));
    says.unwrap_or_default()
}

/// Links and buttons side by side.
pub fn act(parts: &[String]) -> String {
    format!("<div class=\"act\">{}</div>", parts.concat())
}

/// A link that looks like a button.
pub fn button(text: &'static str, to: &str) -> String {
    format!("<a class=\"button\" href=\"{}\">{text}</a>", escape(to))
}

/// The one that most people want next. What can't be undone never looks like this.
pub fn bright(text: &'static str, to: &str) -> String {
    let to = escape(to);
    format!("<a class=\"button main\" href=\"{to}\">{text}</a>")
}

pub fn open_my_app(around: &Around<'_>) -> String {
    bright("Open my app", around.app)
}

/// A line of a list with a wish in it. `then` is markup.
pub fn line(words: &WishWords, then: &str) -> String {
    let words = escape(words.as_str());
    format!("<li><p dir=\"auto\">\"{words}\"</p>{then}</li>")
}

/// `None`: the normal app.
pub fn use_this(words: Option<&WishWords>) -> String {
    let which = words.map_or_else(
        || "the normal app".to_owned(),
        |words| shortened(words.as_str()),
    );
    format!("<button aria-label=\"Use this: {which}\">Use this</button>")
}

/// `at`: the page with the form for a wish, up to its first question. Markup.
pub fn ask_again(at: &str, wish: &VersionId, words: &WishWords) -> String {
    let which = shortened(words.as_str());
    format!(
        "<a class=\"inline\" href=\"{at}again={wish}\" aria-label=\"Ask again: {which}\">Ask again</a>"
    )
}

/// Nobody has to hear or read 4,096 characters to know which line a button is in, or what a check looks for.
fn shortened(text: &str) -> String {
    let short: String = text.chars().take(80).collect();
    let more = if short.len() < text.len() { "…" } else { "" };
    format!("{}{more}", escape(&short))
}
