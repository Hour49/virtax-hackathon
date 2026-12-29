//! What we say inside the frame, in place of the app. The page is on the app's address, so it has no
//! form, and its links stay there. The way to a new address is the link "Open again" above the frame.

use super::hop::SIGNED_OUT;
use super::html::{escape, inside};
use super::news;
use crate::router::{GivenBack, OurPage, OurPages, Typed};
use std::borrow::Cow;
use std::fmt::Write;

/// The pages in the frame that are ours. They come from the app's address, so they must not ask for
/// anything that a hostile page there could ask for too, such as a password.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pages;

const OPEN_AGAIN: &str = "Press \"Open again\" above. On a phone it is behind \"More\".";
const COPY_FIRST: &str = "What you typed is below. Copy it before you press \"Open again\". On a phone it is \
     behind \"More\".";
const NOTHING_SAVED: &str = "Nothing was saved.";

const NORMAL_APP: &str = "Your version of the app has a problem here. You can do it in the normal app: use the \
     link \"The normal app\" above. On a phone it is behind \"More\". You keep your version.";

const REFUSED: (&str, &str) = (
    "This is not allowed",
    "The request did not come from a page that you opened here. Nothing was sent to the app.",
);
/// The same for everybody and every address, so it has to be true for one that never was, too.
const NOT_OPEN: (&str, &str) = (
    "This page is not open here",
    "This happens after our server has started again, for example. Nothing was sent to the app.",
);
const TOO_MANY_SAVES: (&str, &str) = (
    "Too much was saved today",
    "This version has saved too much today. Your last change was not saved.",
);

const NO_SUCH_PLACE: (&str, &str) = (
    "There is no such place",
    "We don't know a name for this place.",
);

/// True for a message, for a tick of an older wish, and for a form that also changes something of the new wish. So it
/// doesn't say what was saved in the trial, or that what they sent goes out by itself after the yes. And it doesn't take
/// the yes for granted: a hostile version can bring this page up in its own trial.
const NOT_IN_A_TRIAL: (&str, &str) = (
    "This is only a trial",
    "Until you say yes, nothing is sent to others, and your own app stays as it is. If you keep this version, please \
     send it again after your yes.",
);
/// Both answers lead away from this page, and no page after it has the text.
const COPY_BEFORE: &str = "What you typed is below. Copy it before you say yes or no.";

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

/// The title and the text.
fn words(page: &OurPage) -> (&'static str, Cow<'static, str>) {
    let (title, text) = match page {
        OurPage::Refused => REFUSED,
        OurPage::NotOpen => NOT_OPEN,
        OurPage::SignedOut { .. } => SIGNED_OUT,
        OurPage::TooLarge => (
            "That was too large",
            "It is too much for one page, so nothing was saved. If you go back, some browsers still have what you typed, and \
             others don't. Make it shorter, and copy it before you send it again.",
        ),
        OurPage::TooSlow => (
            "That took too long to arrive",
            "We did not get all of it, so nothing was saved. If you go back, some browsers still have what you typed, and \
             others don't. Copy it before you send it again.",
        ),
        OurPage::Moved => (
            "This page is out of date",
            "Your app has changed since you opened it.",
        ),
        OurPage::AfterUpdate { notice } => {
            return (news::heading(*notice), news::sentence(*notice).into());
        }
        OurPage::Starting { typed: None } => (
            "The app is starting",
            "This can take a moment. This page looks again by itself.",
        ),
        OurPage::Starting { typed: Some(_) } => {
            ("The app is starting", "Please try again in a moment.")
        }
        OurPage::Updating { .. } => (
            "One moment, we are updating",
            "Please try again in a moment.",
        ),
        OurPage::Failed {
            offers_normal_app, ..
        } => (
            "This page could not be shown",
            if *offers_normal_app {
                NORMAL_APP
            } else {
                "Something went wrong. Please try again."
            },
        ),
        OurPage::SlowData { loads_again } => (
            "This is taking longer than usual",
            if *loads_again {
                "Please wait a moment. This page loads again by itself."
            } else {
                "Please try again in a moment."
            },
        ),
        OurPage::SaveUnknown { .. } => (
            "Was it saved?",
            "We don't know whether this was saved. Please look before you send it again.",
        ),
        OurPage::TooManySaves { .. } => TOO_MANY_SAVES,
        OurPage::NotInATrial { .. } => NOT_IN_A_TRIAL,
        OurPage::GivenBack { why, .. } => given_back(*why),
        OurPage::NoSuchPlace => NO_SUCH_PLACE,
    };
    (title, text.into())
}

fn typed(page: &OurPage) -> Option<&Typed> {
    match page {
        OurPage::Refused
        | OurPage::NotOpen
        | OurPage::TooLarge
        | OurPage::TooSlow
        | OurPage::Moved
        | OurPage::SlowData { .. }
        | OurPage::NoSuchPlace
        | OurPage::AfterUpdate { .. } => None,
        OurPage::SignedOut { typed }
        | OurPage::Starting { typed }
        | OurPage::Updating { typed }
        | OurPage::Failed { typed, .. } => typed.as_ref(),
        OurPage::SaveUnknown { typed }
        | OurPage::TooManySaves { typed }
        | OurPage::NotInATrial { typed }
        | OurPage::GivenBack { typed, .. } => Some(typed),
    }
}

impl OurPages for Pages {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        let ((title, text), typed) = (words(page), typed(page));
        let mut body = format!("<main><h1>{}</h1><p>{}</p>", escape(title), escape(&text));
        // An app can save several times for one page, and the first ones may have been saved.
        let some_may_be_saved = matches!(
            page,
            OurPage::SaveUnknown { .. }
                | OurPage::TooManySaves { .. }
                | OurPage::NotInATrial { .. }
        );
        if typed.is_some() && !some_may_be_saved {
            // Writing to a `String` cannot fail.
            let _ = write!(body, "<p>{NOTHING_SAVED}</p>");
        }
        let has_text = typed.is_some_and(|typed| !typed.0.is_empty());
        if has_text && matches!(page, OurPage::NotInATrial { .. }) {
            let _ = write!(body, "<p>{COPY_BEFORE}</p>");
        }
        let _ = match page {
            // "Open again" opens a new page, and the text here is gone then.
            OurPage::GivenBack { .. } | OurPage::SignedOut { .. } if has_text => {
                write!(body, "<p>{}</p>", escape(COPY_FIRST))
            }
            OurPage::Moved
            | OurPage::AfterUpdate { .. }
            | OurPage::GivenBack { .. }
            | OurPage::NotOpen
            | OurPage::SignedOut { .. }
            | OurPage::Refused => {
                write!(body, "<p>{}</p>", escape(OPEN_AGAIN))
            }
            OurPage::TooLarge | OurPage::TooSlow => Ok(()),
            OurPage::Starting { .. }
            | OurPage::Updating { .. }
            | OurPage::Failed { .. }
            | OurPage::SlowData { .. }
            | OurPage::TooManySaves { .. }
            | OurPage::NotInATrial { .. }
            | OurPage::NoSuchPlace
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
