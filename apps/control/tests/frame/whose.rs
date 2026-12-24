//! Our bar says whose version stands below it. The words are the wish as the ledger has it: an app can write
//! whatever it likes into its own page, and never into our bar.

use crate::browser::{APP, MANAGE, NASTY, Ours, Shown, selector, text};
use crate::stage::{ANA, BEN, play};
use control::frame::NORMAL_APP;
use std::sync::Arc;
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::person;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

/// Longer than this, and the words push everything else out of the bar.
const MOST: usize = 60;
const NORMAL: &str = "The normal app";

/// Where each one leads, and its words.
type Links = Vec<(String, String)>;

/// The one label in the bar.
fn label(page: &Shown) -> String {
    let (parsed, whose) = (page.parsed(), selector("header.bar .whose"));
    let all: Vec<_> = parsed.select(&whose).map(|one| text(&one.html())).collect();
    assert_eq!(all.len(), 1, "{}", page.html);
    all.into_iter().next().unwrap()
}

/// The label for a wish with these words, without "Your version: ".
async fn words(ours: &Arc<Ours>, words: &str) -> String {
    let words = Text::new(words).unwrap();
    let change = |record: &mut VersionRecord| record.words = words;
    ours.stage.change_version("steps", change).await;
    let label = label(&ours.browser().signs_in(ANA).await);
    let label = label.strip_prefix("Your version: ");
    label.unwrap().to_owned()
}

async fn ana_on_steps() -> Arc<Ours> {
    let ours = Ours::new().await;
    ours.stage.moves_to(ANA, "steps").await;
    ours
}

#[test]
fn the_bar_names_the_wish_and_the_normal_app_says_what_it_is() {
    play(async {
        let ours = ana_on_steps().await;
        let (mut ana, mut ben) = (ours.browser(), ours.browser());
        let page = ana.signs_in(ANA).await;
        assert_eq!(label(&page), "Your version: Show me the next step first.");
        assert!(page.text().contains("Ana Mără"), "{}", page.text());
        assert_eq!(label(&ben.signs_in(BEN).await), NORMAL);
        assert_eq!(label(&ana.open(APP, NORMAL_APP).await), NORMAL);
        // In a trial next to it, "your version" is still the one that they have.
        ours.stage.tries(ANA, "colours").await;
        let page = ana.open(APP, "/").await;
        assert_eq!(label(&page), "Your version: Show me the next step first.");
        // Below the bar is the normal app then, whatever Ana's row says.
        let change = |record: &mut VersionRecord| record.cannot_start = true;
        ours.stage.change_version("steps", change).await;
        assert_eq!(label(&ana.open(APP, "/").await), NORMAL);
        assert!(ours.stage.watch.leases().is_empty(), "no app was asked");
    });
}

/// It is the first thing in the bar, so it is also the first thing that a screen reader says.
#[test]
fn the_label_comes_first() {
    play(async {
        let page = ana_on_steps().await.browser().signs_in(ANA).await;
        assert!(page.text().starts_with(&label(&page)), "{}", page.text());
    });
}

#[test]
fn long_words_are_cut() {
    play(async {
        let ours = ana_on_steps().await;
        let short = "ă".repeat(MOST);
        assert_eq!(words(&ours, &short).await, short);
        assert_eq!(
            words(&ours, &format!("{short}ă")).await,
            format!("{short}…")
        );
        let long = "Show me who has missed two deadlines in a row, ".repeat(80);
        let cut = words(&ours, &long).await;
        assert!(cut.chars().count() <= MOST + 1, "{cut}");
        let start = cut.strip_suffix('…').unwrap();
        assert!(long.starts_with(start) && start.len() > MOST / 2, "{cut}");
        assert!(!start.ends_with(' '), "{cut:?}");
    });
}

/// A wish may have several lines. The label is one, and characters that nobody sees can't turn the rest of
/// the bar around.
#[test]
fn the_label_is_one_line_of_visible_text() {
    play(async {
        let ours = ana_on_steps().await;
        let lines = words(&ours, "  Two lines,\r\n\n\tplease.\u{7}\u{85}Yes. ").await;
        assert_eq!(lines, "Two lines, please. Yes.");
        for turns in [
            '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
            '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            let found = words(&ours, &format!("Turn {turns}this")).await;
            assert_eq!(found, "Turn this", "{turns:?}");
        }
        // Words that go from right to left stay in their own place.
        let page = ours.browser().signs_in(ANA).await;
        assert_eq!(page.all("header.bar .whose bdi", "dir").len(), 1);
    });
}

/// Only such characters: then there is nothing to show, and the bar still says whose version it is.
#[test]
fn a_wish_without_visible_words_is_still_somebodys_version() {
    play(async {
        let ours = ana_on_steps().await;
        for nothing in [" ", "\n\t", "\u{202e}\u{7}"] {
            let words = Text::new(nothing).unwrap();
            let change = |record: &mut VersionRecord| record.words = words;
            ours.stage.change_version("steps", change).await;
            let page = ours.browser().signs_in(ANA).await;
            assert_eq!(label(&page), "Your version", "{nothing:?}");
        }
    });
}

/// `Browser` looks at each page for markup that came from a text. It is cut before it is escaped, so that no
/// half of an `&amp;` is left.
#[test]
fn the_words_are_only_a_text() {
    play(async {
        let ours = ana_on_steps().await;
        let nasty: String = NASTY.split_whitespace().collect::<Vec<_>>().join(" ");
        let expected: String = nasty.chars().take(MOST).collect();
        let found = words(&ours, NASTY).await;
        assert!(found.starts_with(expected.trim_end()), "{found}");
        for before in 0..12 {
            let long = format!("{}{}", "a".repeat(before), "&<".repeat(MOST));
            let expected: String = long.chars().take(MOST).collect();
            assert_eq!(words(&ours, &long).await, format!("{expected}…"));
        }
    });
}

const WISH: &str = "Make a wish";
const WISHES: &str = "My wishes";

/// Where everything leads that fits, and what it says.
fn links(page: &Shown, what: &str) -> Links {
    let (parsed, what) = (page.parsed(), selector(what));
    let all = parsed.select(&what);
    all.map(|one| {
        let words: String = one.text().collect();
        (one.attr("href").unwrap().to_owned(), words)
    })
    .collect()
}

fn link(to: &str, words: &str) -> (String, String) {
    (to.to_owned(), words.to_owned())
}

/// The bright buttons beside the label, where a phone shows them too, and the way to their wishes among the links.
fn ways_to_wishes(page: &Shown) -> (Links, Links) {
    let mut others = links(page, "header.bar nav a");
    others.retain(|(to, _)| *to == format!("https://{MANAGE}/"));
    (links(page, "header.bar > a.button.main"), others)
}

async fn with_ai() -> Arc<Ours> {
    Ours::with(|settings| settings.has_ai = true).await
}

/// Nothing else tells a stranger that they can wish for something.
#[test]
fn whoever_has_never_made_a_wish_gets_a_button_for_it() {
    play(async {
        let ours = with_ai().await;
        let mut ben = ours.browser();
        let first = ben.signs_in(BEN).await;
        let normal = ben.open(APP, NORMAL_APP).await;
        for page in [first, normal] {
            let button = link(&format!("https://{MANAGE}/"), WISH);
            assert_eq!(
                ways_to_wishes(&page),
                (vec![button], vec![]),
                "{}",
                page.html
            );
        }
    });
}

/// For everybody else, the link stands where it stood: a button that leads to a "no" would be worse than none.
#[test]
fn everybody_else_keeps_the_link_to_their_wishes() {
    play(async {
        let is_a_link = |page: &Shown, why: &str| {
            let wishes = link(&format!("https://{MANAGE}/"), WISHES);
            assert_eq!(ways_to_wishes(page), (vec![], vec![wishes]), "{why}");
        };
        let ours = with_ai().await;
        is_a_link(&ours.browser().signs_in(ANA).await, "she has wishes");
        ours.stage.moves_to(BEN, "steps").await;
        let page = ours.browser().signs_in(BEN).await;
        is_a_link(&page, "it is somebody else's version");
        ours.stage.back_to_main(BEN).await;
        let change = |record: &mut VersionRecord| {
            record.author = person(BEN);
            record.state = WishState::NotBuilt;
        };
        ours.stage.change_version("colours", change).await;
        let page = ours.browser().signs_in(BEN).await;
        is_a_link(&page, "his wish came to nothing, but he has made one");
        let page = Ours::new().await.browser().signs_in(BEN).await;
        is_a_link(&page, "there is no AI");
    });
}

/// "We don't know" is not "they have none". And nobody loses the app because of a button.
#[test]
fn a_ledger_without_an_answer_makes_no_button_and_keeps_the_app() {
    play(async {
        let ours = with_ai().await;
        let mut ben = ours.browser();
        ben.signs_in(BEN).await;
        for fault in [LedgerFault::Fails, LedgerFault::Damaged] {
            ours.ledger.faults.next(LedgerCall::Read, fault);
            let page = ben.open(APP, "/").await;
            assert_eq!(ours.ledger.faults.left(), 0, "nobody asked the ledger");
            assert_eq!((page.status, page.has_frame()), (200, true));
            let wishes = link(&format!("https://{MANAGE}/"), WISHES);
            assert_eq!(ways_to_wishes(&page), (vec![], vec![wishes]));
        }
        assert_eq!(ways_to_wishes(&ben.open(APP, "/").await).0.len(), 1);
    });
}

/// It opens the same page again, and it is no button: most people never need it. A phone has it behind "More".
#[test]
fn open_again_is_one_of_the_links() {
    play(async {
        let ours = ana_on_steps().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        for path in ["/", NORMAL_APP] {
            let page = ana.open(APP, path).await;
            let again = |what| {
                let mut found = links(&page, what);
                found.retain(|(_, words)| words == "Open again");
                found
            };
            assert_eq!(again("header.bar nav a"), [link(path, "Open again")]);
            assert_eq!(again("header.bar a").len(), 1, "{path}: it is there twice");
            assert_eq!(again("header.bar a.button").len(), 0, "{path}");
        }
    });
}
