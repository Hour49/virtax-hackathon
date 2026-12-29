//! What stands in the two places of the widget, `others` and `share` (spec 12 and 13). It is finished markup with the words
//! and the name of somebody else, in a page that has a script. So nothing of it may become markup.

use crate::browser::{NASTY, all, text};
use crate::reader::assert_harmless;
use control::frame::FORM_ID;
use control::manage::shared::slots::{Line, others, share};
use control::manage::shared::{Deed, SHARE, STOP, TRY, VERSION};
use yours_core::text::Text;
use yours_core::version::WishWords;
use yours_sharing::opening::Standing;
use yours_testkit::build::version;

/// The deed itself, so that a test can read it.
fn field(deed: &str) -> String {
    format!("<input type=\"hidden\" name=\"{FORM_ID}\" value=\"{deed}\">")
}

fn words(text: &str) -> WishWords {
    Text::new(text).unwrap()
}

/// Nothing that the page of the widget could trip over.
fn fits(html: &str) {
    assert_harmless(html);
    for attribute in ["id", "style"] {
        let found = all(html, &format!("[{attribute}]"), attribute);
        assert_eq!(found, Vec::<String>::new(), "{attribute} in {html}");
    }
}

#[test]
fn others_has_a_line_and_a_button_for_each() {
    let (steps, clock) = (version("steps"), version("clock"));
    let (tick, show) = (words("Tick off steps."), words("Show a clock."));
    let lines = [
        Line {
            version: &steps,
            made_by: "Ana Mără",
            words: &tick,
        },
        Line {
            version: &clock,
            made_by: "Dorian O'Vale",
            words: &show,
        },
    ];
    let html = others(&lines, &field).unwrap();
    fits(&html);
    let seen = text(&html);
    for part in [
        "Use it too?",
        "Ana Mără made this:",
        "Tick off steps.",
        "Dorian O'Vale made this:",
        "Show a clock.",
        "It sees what you see here.",
    ] {
        assert!(seen.contains(part), "{part} in {seen}");
    }
    // We know nobody's pronoun.
    for guess in ["herself", "himself", " her ", " his "] {
        assert!(!seen.contains(guess), "{guess} in {seen}");
    }
    let form = format!("form[action=\"{TRY}\"][method=\"post\"]");
    let of = |name: &str| all(&html, &format!("{form} input[name=\"{name}\"]"), "value");
    assert_eq!(of(VERSION), ["steps", "clock"]);
    let deeds = [&steps, &clock].map(|id| Deed::Try(id).to_string());
    assert_eq!(of(FORM_ID), deeds);
}

#[test]
fn without_an_offer_nothing_stands_there() {
    assert_eq!(others(&[], &field), None);
}

/// The name and the sentence are from somebody else.
#[test]
fn a_nasty_name_and_sentence_stay_text() {
    let (id, nasty) = (version("steps"), words(NASTY));
    let line = Line {
        version: &id,
        made_by: NASTY,
        words: &nasty,
    };
    let html = others(&[line], &field).unwrap();
    fits(&html);
    assert_eq!(text(&html).matches("<script>steal()</script>").count(), 2);
}

/// What the author can press, for each way that it can stand.
#[test]
fn share_has_the_button_that_fits() {
    let id = version("steps");
    let made = |standing| share(&id, standing, &field);
    assert_eq!(made(None), None, "it can't be offered at all");
    let link = format!("{SHARE}?{VERSION}=steps");
    let stop = format!("form[action=\"{STOP}\"][method=\"post\"]");
    for (standing, says, can_share, can_stop) in [
        (Standing::NotOffered, "Let others use it too", true, false),
        (Standing::Waiting, "somebody who runs this app", false, true),
        (Standing::Open, "Others can use it", false, true),
        (Standing::TakenBack, "taken back", false, false),
    ] {
        let html = made(Some(standing)).unwrap();
        fits(&html);
        assert!(text(&html).contains(says), "{standing:?}: {html}");
        let links = all(&html, "a", "href");
        // Only a link. The question comes first, with what others will see.
        let has_link = links.iter().any(|to| to.ends_with(&link));
        assert_eq!(has_link, can_share, "{standing:?}: {links:?}");
        let has_stop = !all(&html, &stop, "action").is_empty();
        assert_eq!(has_stop, can_stop, "{standing:?}");
        assert!(all(&html, &format!("form[action=\"{SHARE}\"]"), "action").is_empty());
    }
}
