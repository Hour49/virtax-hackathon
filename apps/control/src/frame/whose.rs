//! Our bar around the app (spec 03, "Our bar"). It says whose version stands below it, and it is the only
//! place where that can be believed: an app can write anything into its own page, and nothing in here.

use super::answers::hidden;
use super::html::escape;
use super::who::sign_out_form;
use super::{Frame, NORMAL_APP, SIGN_OUT};
use crate::router::{Show, View};
use yours_core::access::PersonAccess;
use yours_core::ports::live::Session;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;

/// Only for the pages with this bar. On a phone everything but the label and "Make a wish" is behind "More".
/// The attribute `popover` opens and closes that without a script, also with Escape. A browser that doesn't
/// know it shows everything.
pub(super) const STYLE: &str = include_str!("whose.css");

/// So many characters of a wish. More would push everything else out of the bar.
const MOST: usize = 60;

impl Frame {
    /// The label comes first, so a screen reader says it first too. `has_no_wish`: the ledger says that they have
    /// never made one. If we don't know it, it is `false`.
    pub(super) fn bar(
        &self,
        session: &Session,
        access: Option<&PersonAccess>,
        show: Show,
        view: &View,
        has_no_wish: bool,
    ) -> String {
        let link = |to: &str, text: &str| format!("<a href=\"{}\">{text}</a>", escape(to));
        let mut links = String::new();
        let version = access.map(PersonAccess::version);
        let has_version = version.is_some_and(|version| *version != AppVersion::Main);
        let here = match show {
            Show::NormalApp => {
                links.push_str(&link("/", "Back to my app"));
                NORMAL_APP
            }
            Show::Current | Show::Trial => {
                if has_version {
                    links.push_str(&link(NORMAL_APP, "Normal app"));
                }
                "/"
            }
        };
        let now = self.outside.clock.now();
        if access.is_some_and(|access| access.trial_at(now).is_some()) {
            links.push_str(&link(&self.try_address(), "Try your new version"));
        }
        let wishes = format!("{}/", self.origin("manage"));
        // Whoever has no wish and still uses a version uses the one of somebody else.
        let can_begin = self.settings.has_ai && has_no_wish && version == Some(&AppVersion::Main);
        let button = if can_begin {
            let to = escape(&wishes);
            format!("<a class=\"button main\" href=\"{to}\">Make a wish</a>")
        } else {
            links.push_str(&link(&wishes, "My wishes"));
            String::new()
        };
        links.push_str(&link(here, "Open again"));
        format!(
            "<header class=\"bar ours\">{}{button}\
             <button type=\"button\" class=\"more\" popovertarget=\"more\">More</button>\
             <nav id=\"more\" popover aria-label=\"Our links\">{links}\
             <p>You are <strong>{}</strong></p>\
             <form method=\"post\" action=\"{SIGN_OUT}\">{}<button>Sign out</button></form></nav></header>",
            label(view.words.as_ref()),
            escape(self.name_of(&session.person)),
            hidden(&sign_out_form(session.key.expose())),
        )
    }
}

/// `None`: the frame shows the normal app.
fn label(words: Option<&WishWords>) -> String {
    let says = match words.map(|words| short(words.as_str())) {
        None => "The normal app".to_owned(),
        Some(words) if words.is_empty() => "Your version".to_owned(),
        // `bdi`: words that go from right to left stay in their own place.
        Some(words) => format!("Your version: <bdi>{}</bdi>", escape(&words)),
    };
    format!("<p class=\"whose\">{says}</p>")
}

/// The words of a wish as one short line. It is cut before it is escaped, so no half of an `&amp;` is left.
pub(super) fn short(words: &str) -> String {
    let seen: String = words
        .chars()
        .filter(|c| !turns_the_text(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(MOST) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// Marks that nobody sees and that change the direction of everything after them.
fn turns_the_text(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
