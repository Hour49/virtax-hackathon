//! What we say inside the frame, in place of the app. The page is on the app's address, so it has no
//! form, and its links stay there. The way to a new address is the link "Open again" above the frame.

use super::html::{escape, inside};
use crate::router::{GivenBack, OurPage, OurPages, Typed};
use std::fmt::Write;

/// The pages in the frame that are ours. They come from the app's address, so they must not ask for
/// anything that a hostile page there could ask for too, such as a password.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pages;

struct Words<'a> {
    title: &'a str,
    text: &'a str,
    typed: Option<&'a Typed>,
}

const LINK_ABOVE: &str = "Use the link \"Open again\" above.";
const NOTHING_SAVED: &str = "Nothing was saved.";

const NORMAL_APP: &str = "Your version of the app has a problem here. You can do it in the normal app: use the \
     link \"Normal app\" above. You keep your version.";

fn given_back(why: GivenBack) -> (&'static str, &'static str) {
    match why {
        GivenBack::AppUpdated => (
            "The app was updated",
            "The app was updated, please check and send again.",
        ),
        GivenBack::FormOver => (
            "This form is too old",
            "Please open the page again, and send it again from there.",
        ),
    }
}

fn words(page: &OurPage) -> Words<'_> {
    let (title, text, typed) = match page {
        OurPage::Refused => (
            "This is not allowed",
            "The request did not come from a page that you opened here. Nothing was sent to the app.",
            None,
        ),
        OurPage::TooLarge => (
            "That was too large",
            "It is too much for one page, so nothing was saved. If you go back, your browser usually still has what you typed. Make it \
             shorter and send it again.",
            None,
        ),
        OurPage::TooSlow => (
            "That took too long to arrive",
            "We did not get all of it, so nothing was saved. If you go back, your browser usually still has what you typed. Then send \
             it again.",
            None,
        ),
        OurPage::Moved => (
            "This page is out of date",
            "Your app has changed since you opened it.",
            None,
        ),
        // Not built yet.
        OurPage::AfterUpdate { .. } => ("", "", None),
        OurPage::Starting { typed } => (
            "The app is starting",
            "Please try again in a moment.",
            typed.as_ref(),
        ),
        OurPage::Updating { typed } => (
            "One moment, we are updating",
            "Please try again in a moment.",
            typed.as_ref(),
        ),
        OurPage::Failed {
            offers_normal_app,
            typed,
        } => (
            "This page could not be shown",
            if *offers_normal_app {
                NORMAL_APP
            } else {
                "Something went wrong. Please try again."
            },
            typed.as_ref(),
        ),
        OurPage::SaveUnknown { typed } => (
            "Was it saved?",
            "We don't know whether this was saved. Please look before you send it again.",
            Some(typed),
        ),
        OurPage::GivenBack { why, typed } => {
            let (title, text) = given_back(*why);
            (title, text, Some(typed))
        }
    };
    Words { title, text, typed }
}

impl OurPages for Pages {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        let Words { title, text, typed } = words(page);
        let mut body = format!("<main><h1>{}</h1><p>{}</p>", escape(title), escape(text));
        if typed.is_some() && !matches!(page, OurPage::SaveUnknown { .. }) {
            // Writing to a `String` cannot fail.
            let _ = write!(body, "<p>{NOTHING_SAVED}</p>");
        }
        let _ = match page {
            OurPage::Moved
            | OurPage::AfterUpdate { .. }
            | OurPage::GivenBack { .. }
            | OurPage::Refused => {
                write!(body, "<p>{}</p>", escape(LINK_ABOVE))
            }
            OurPage::TooLarge | OurPage::TooSlow => Ok(()),
            OurPage::Starting { .. }
            | OurPage::Updating { .. }
            | OurPage::Failed { .. }
            | OurPage::SaveUnknown { .. } => {
                write!(body, "<p><a href=\"/\">Go to the first page</a></p>")
            }
        };
        if let Some(Typed(fields)) = typed.filter(|typed| !typed.0.is_empty()) {
            body.push_str("<h2>What you typed</h2><p>You can copy it from here.</p>");
            for (name, value) in fields {
                let (name, value) = (escape(name), escape(value));
                // A browser drops the first line end in the field, so there is one more.
                let _ = write!(
                    body,
                    "<b aria-hidden=\"true\">{name}</b>\
                     <textarea readonly rows=\"3\" aria-label=\"{name}\">\n{value}</textarea>"
                );
            }
        }
        body.push_str("</main>");
        inside(title, &body).into_bytes()
    }
}
