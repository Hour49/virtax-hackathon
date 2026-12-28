//! Finished markup for the two places in the widget (spec 12) and for `/others`. Facts in, markup out.
//!
//! All of it is escaped, and there is no script, no style and no `id` in it. The forms work from every address of ours that
//! they stand on.

use super::{Deed, SHARE, STOP, TRY, VERSION};
use crate::frame::escape;
use yours_core::ids::VersionId;
use yours_core::version::WishWords;
use yours_sharing::opening::Standing;

/// Somebody else's change that this person could try.
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    pub version: &'a VersionId,
    /// The name of the author.
    pub made_by: &'a str,
    pub words: &'a WishWords,
}

/// What somebody else's change can do to whoever tries it. It stands before each step.
pub const SEES: &str = "An AI wrote this from their sentence. It sees what you see here.";

/// The place `others`: "Use it too?", then a line for each. `field` makes the hidden field for a deed. `None`: there is
/// nothing to show, so nothing stands there.
pub fn others(lines: &[Line<'_>], field: &dyn Fn(&str) -> String) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let lines: String = lines
        .iter()
        .map(|line| {
            let button = format!(
                "<button aria-label=\"Try it: {}\">Try it</button>",
                escape(line.words.as_str())
            );
            let press = press(TRY, &Deed::Try(line.version), line.version, &button, field);
            format!(
                "<li><p>{}</p><p dir=\"auto\">\"{}\"</p>{press}</li>",
                made_this(line.made_by),
                escape(line.words.as_str())
            )
        })
        .collect();
    Some(format!(
        "<h2>Use it too?</h2><p class=\"quiet\">{SEES} You try it first, in an app of your own.</p>\
         <ul class=\"apps\" role=\"list\">{lines}</ul>"
    ))
}

/// The words of somebody else that this person tries. They can be 4,096 characters, so they scroll, also with the keyboard alone.
pub fn wished_for(name: &str, words: &WishWords) -> String {
    format!(
        "<p><bdi>{}</bdi> wished for:</p><blockquote class=\"said wish\" tabindex=\"0\" dir=\"auto\" \
         aria-label=\"The wish\">{}</blockquote>",
        escape(name),
        escape(words.as_str())
    )
}

fn made_this(name: &str) -> String {
    format!("<bdi>{}</bdi> made this:", escape(name))
}

/// The place `share`, on the line of the person's own change that is in use. `None`: it can't be offered at all.
pub fn share(
    version: &VersionId,
    standing: Option<Standing>,
    field: &dyn Fn(&str) -> String,
) -> Option<String> {
    share_from("", version, standing, field)
}

/// The same on another address than `manage`. `manage`: that one, without a slash at the end. The question stands only there.
pub fn share_from(
    manage: &str,
    version: &VersionId,
    standing: Option<Standing>,
    field: &dyn Fn(&str) -> String,
) -> Option<String> {
    let stop = || {
        let button = "<button>Stop it</button>";
        press(STOP, &Deed::Stop(version), version, button, field)
    };
    Some(match standing? {
        Standing::NotOffered => format!(
            "<p><a class=\"button\" href=\"{}{SHARE}?{VERSION}={version}\">Let others use it too</a></p>",
            escape(manage)
        ),
        Standing::Waiting => format!(
            "<p>You offered it to others. First somebody who runs this app has to read it and say yes.</p>{}",
            stop()
        ),
        Standing::Open => format!(
            "<p>Others can use it, each in an app of their own. If you stop it, nobody new gets it, and whoever uses it \
             keeps it.</p>{}",
            stop()
        ),
        Standing::TakenBack => {
            "<p>It was taken back by somebody who runs this app, so others can't use it. You keep it.</p>".to_owned()
        }
    })
}

/// A form with one button, which is markup.
pub(super) fn press(
    to: &'static str,
    deed: &Deed<'_>,
    version: &VersionId,
    button: &str,
    field: &dyn Fn(&str) -> String,
) -> String {
    format!(
        "<form method=\"post\" action=\"{to}\">{}<input type=\"hidden\" name=\"{VERSION}\" value=\"{}\">{button}</form>",
        field(&deed.to_string()),
        escape(version.as_str())
    )
}
