//! What stands in the panel of the wish widget (spec 12, "The piece"), as markup. No I/O.
//!
//! The states are those of `Now`, and the sentences are those of the pages on `manage` where they say the same. Text from
//! outside becomes markup only in `words::parts`, or goes through `escape` right here.

pub mod others;

use self::others::Places;
use super::forms::{Decision, Deed};
use super::place::{NoList, PAGE, PLACE, Spot};
use super::stands::{At, NotHere, Now, Page};
use super::words::NO_SUCH_PLACE;
use super::words::first::{apps, heading, in_line, judged, once_more};
use super::words::parts::{
    act, bright, card_lines, deed_field, hidden, in_a_field, press, quote, sentence, to_copy,
    where_they_go,
};
use super::words::{Around, CARD, NUMBER, NotSent, Shows, VERSION, WORDS, says};
use super::{USE, VIEW, WISH};
use crate::frame::{Says, TRIAL_NO, TRIAL_YES, escape};
use yours_core::ids::VersionId;
use yours_core::secret::Secret;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::OwnerChecks;

/// Fields of the form of a "no".
pub const BECAUSE: &str = "because";
/// `AGAIN`, or anything else for "just remove it".
pub const THEN: &str = "then";
pub const AGAIN: &str = "again";

const MAKE: &str = "Make a wish";
const BUILDING: &str = "Building";
const CHECKING: &str = "Checking your wish";
const READY: &str = "Ready: try it";
const WHAT: &str = "What should be different?";
pub const NO_AI: &str = "Wishes need an AI, and none is set up here. Everything else works.";
pub const ONE_AT_A_TIME: &str =
    "Another wish of yours is not done yet, so this one was not sent. Your words are still here.";
pub const NO_ANSWER: &str = "Something went wrong on our side, and we don't know if your wish arrived. \
                         Send it again: it counts only once.";
const GO_ON: &str = "<p class=\"quiet\">It can take a while. You can close this and go on. The button at the side tells \
                     you when it is ready.</p>";
const YOURS: &str = "<p>Only your own app changed. You can go back at any time: press \"Make a wish\" and choose \"The normal app\".</p>";

/// `/wish?list` has the names of the places on the page that is open.
pub const LIST: &str = "list";
/// `/wish?point` begins a pointing, and `/wish?pointed` asks what was clicked.
pub const POINT: &str = "point";
pub const POINTED: &str = "pointed";

/// So many seconds later the script asks again. Starting value.
const SECONDS: u8 = 10;

/// Where the links of a piece lead besides the app.
#[derive(Clone, Copy)]
pub struct Ways<'a> {
    /// `Frame::manage_address`.
    pub manage: &'a str,
    /// `Asks::view`. It goes along in each link, so that the next answer is about the same frame.
    pub view: &'a str,
    /// The place that the next wish is about.
    pub spot: Option<&'a Spot>,
    pub can_point: bool,
}

impl Ways<'_> {
    /// `/wish` for this frame. Markup, and more can follow behind an `&amp;`.
    fn wish(&self) -> String {
        wish_in(self.view)
    }

    /// To the places of the page beside the panel, if there is a page that can have some.
    fn show_us(&self) -> String {
        let text = match self.spot {
            Some(_) => "Another place",
            None => "Show us the place",
        };
        if self.can_point {
            format!(
                "<p><a class=\"inline\" href=\"{}&amp;{POINT}\">{text}</a></p>",
                self.wish()
            )
        } else {
            String::new()
        }
    }
}

fn wish_in(view: &str) -> String {
    format!("{WISH}?{VIEW}={}", escape(view))
}

/// One answer: the piece, and what the script has to know about it.
pub struct Piece {
    pub says: Says,
    state: &'static str,
    button: &'static str,
    /// Our own words.
    heading: &'static str,
    /// Markup.
    below: String,
    /// It changes by itself.
    changes: bool,
    /// The app beside the panel is another one now, so the script opens this address anew.
    goes: Option<&'static str>,
    /// The button has a dot until somebody has read it.
    is_news: bool,
    /// The script opens the second frame with it.
    code: Option<Secret<String>>,
}

impl Piece {
    fn new(
        state: &'static str,
        button: &'static str,
        heading: &'static str,
        below: String,
    ) -> Self {
        Self {
            says: Says::Fine,
            state,
            button,
            heading,
            below,
            changes: false,
            goes: None,
            is_news: false,
            code: None,
        }
    }

    fn changes(self) -> Self {
        Self {
            changes: true,
            ..self
        }
    }

    /// What they asked for did not work, and this is there all the same.
    pub fn but(mut self, why: &str) -> Self {
        self.below.insert_str(0, &problem(why));
        self
    }

    /// To `app`, after a change.
    pub fn goes(self) -> Self {
        Self {
            goes: Some("app"),
            ..self
        }
    }

    /// To this page's own first address: another version is tried now.
    pub fn opens_try(self) -> Self {
        Self {
            goes: Some("try"),
            ..self
        }
    }

    /// What became of a wish, and whether this browser has shown it before.
    pub fn unless_read(self, was_read: bool) -> Self {
        let tells = ["no", "old", "over"].contains(&self.state);
        Self {
            is_news: tells && !was_read,
            ..self
        }
    }

    pub fn says(self, says: Says) -> Self {
        Self { says, ..self }
    }

    pub fn markup(&self) -> String {
        let again = if self.changes {
            format!(" data-again=\"{SECONDS}\"")
        } else {
            String::new()
        };
        let goes = self.goes.map(|to| format!(" data-goes=\"{to}\""));
        let goes = goes.unwrap_or_default();
        let news = if self.is_news { " data-news" } else { "" };
        let code = self.code.as_ref();
        let code = code.map(|code| format!(" data-code=\"{}\"", escape(code.expose())));
        let code = code.unwrap_or_default();
        format!(
            "<section class=\"wish\" data-state=\"{}\" data-button=\"{}\"{again}{goes}{news}{code}>\
             <h2 id=\"wish-title\" tabindex=\"-1\">{}</h2>{}</section>",
            self.state, self.button, self.heading, self.below
        )
    }
}

fn problem(text: &str) -> String {
    format!("<p class=\"problem\">{}</p>", escape(text))
}

/// What a wish changes, and who reads the words.
fn who_reads(around: &Around<'_>) -> String {
    format!(
        "<p class=\"quiet\">Only your own app changes, and you try it first.</p>{}",
        where_they_go(around.note)
    )
}

/// The form for a wish on `app`. `label` is only heard, because the heading says it. If they have shown us a place, they read
/// here what we make of it.
fn form(label: &'static str, typed: &str, ways: Ways<'_>, around: &Around<'_>) -> String {
    let number = around.number;
    let (mut line, mut names) = (String::new(), String::new());
    if let Some(spot) = ways.spot {
        line = format!("<p class=\"said\"><bdi>{}</bdi></p>", escape(&spot.line()));
        names = hidden(PLACE, &spot.place);
        names += &spot
            .page
            .as_ref()
            .map_or_else(String::new, |page| hidden(PAGE, page));
    }
    format!(
        "{line}<form method=\"post\" action=\"{WISH}\">{}{}{names}{}<button class=\"main wide\">Send</button></form>{}{}",
        deed_field(&Deed::Wish { number }, around),
        hidden(NUMBER, number),
        field(label, WORDS, typed),
        ways.show_us(),
        who_reads(around),
    )
}

/// `write`, or `note` with a place.
fn asks_for_words(ways: Ways<'_>) -> &'static str {
    if ways.spot.is_some() { "note" } else { "write" }
}

/// While they point at a place in the second frame. `code`: only the first answer has one, so the script opens that frame once.
pub fn point(code: Option<Secret<String>>, ways: Ways<'_>) -> Piece {
    let list = format!(
        "<a class=\"inline\" href=\"{}&amp;{LIST}\">Choose from a list</a>",
        ways.wish()
    );
    let below = format!(
        "<p class=\"quiet\">Click something underlined.</p>{}",
        act(&[list, back("Stop", ways)])
    );
    Piece {
        code,
        ..Piece::new("point", MAKE, "Click what you mean", below)
    }
}

/// Each name is a link, so a choice changes nothing yet.
pub fn list(spots: &[Spot], view: &str) -> Piece {
    let wish = wish_in(view);
    let lines = spots.iter().map(|spot| {
        let (to, name) = (spot.query(), escape(&spot.place));
        format!("<li><a class=\"button wide\" href=\"{wish}{to}\">{name}</a></li>")
    });
    let lines: String = lines.collect();
    let below = format!(
        "<p class=\"quiet\">These names stand on the page that is open.</p>\
         <ul class=\"places\" role=\"list\">{lines}</ul><p><a class=\"inline\" href=\"{wish}\">Without a place</a></p>"
    );
    Piece::new("list", MAKE, "Which place do you mean?", below)
}

pub fn no_list(why: NoList) -> &'static str {
    match why {
        NoList::NotOpen => {
            "There is no page open that we could look at. Write which place you mean."
        }
        NoList::Failed => "We can't look at the page right now. Write which place you mean.",
        NoList::NoName => "We don't know a name on this page. Write which place you mean.",
    }
}

fn field(label: &'static str, name: &'static str, typed: &str) -> String {
    format!(
        "<label class=\"hear\" for=\"wish-words\">{label}</label>\
         <textarea id=\"wish-words\" name=\"{name}\" rows=\"3\" required dir=\"auto\" aria-describedby=\"ai\">{}</textarea>",
        in_a_field(typed)
    )
}

/// Why nobody can send a wish now, whatever they type.
fn why_none(not_here: Option<NotHere>, around: &Around<'_>) -> Option<&'static str> {
    if !around.has_ai {
        return Some(NO_AI);
    }
    not_here.map(not_here_says)
}

pub fn not_here_says(why: NotHere) -> &'static str {
    match why {
        NotHere::AnothersWish => {
            "Your app is made from the wish of somebody else, and we can't add to such an app yet."
        }
        NotHere::OldVersion => {
            "Your version is from before the last update of the app. The next update tries again to bring it along. In the \
             normal app you can make a wish now."
        }
    }
}

/// The form, or the reason why there is none. Then the words stand there to be copied.
fn form_or_why(
    label: &'static str,
    typed: &str,
    page: &Page,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> String {
    match why_none(page.not_here, around) {
        None => form(label, typed, ways, around),
        Some(why) if typed.is_empty() => format!("<p>{why}</p>"),
        Some(why) => format!("<p>{why}</p>{}", to_copy(typed)),
    }
}

/// On `app`, everything that a page about a wish can show.
pub fn on_app(shows: &Shows<'_>, ways: Ways<'_>, places: &Places, around: &Around<'_>) -> Piece {
    let write = |says, why: &str, below: String| {
        Piece::new(asks_for_words(ways), MAKE, WHAT, problem(why) + &below).says(says)
    };
    match *shows {
        Shows::First {
            page, problem: why, ..
        } => {
            let mut piece = about(page, ways, places, around);
            if let Some(why) = why {
                piece.below.insert_str(0, &problem(&why.to_string()));
            }
            piece.says(says(why))
        }
        Shows::OnlyTheApp { page } => about(page, ways, places, around),
        Shows::NotSent { typed, why } => {
            let (says, why) = not_sent(why);
            write(says, why, form(WHAT, typed, ways, around))
        }
        Shows::OneAtATime { typed } => write(
            Says::NotPossible,
            ONE_AT_A_TIME,
            form(WHAT, typed, ways, around),
        ),
        Shows::NotHere { typed, why } => {
            write(Says::NotPossible, not_here_says(why), to_copy(typed))
        }
        Shows::NoAi { typed } => write(Says::NotPossible, NO_AI, to_copy(typed)),
        Shows::SignedOut { typed } | Shows::NoAnswer { typed } => {
            write(Says::Failed, NO_ANSWER, to_copy(typed))
        }
        Shows::EndsTheWish {
            wish,
            is_tried,
            words,
            to,
        } => {
            let ends = Some(super::forms::Ends { wish, is_tried });
            let too = if is_tried { GOES_AWAY } else { "" };
            let deed = Deed::Use { to, ends };
            let change = press(USE, &deed, to, "<button>Change my app</button>", around);
            let below = format!(
                "{}<p>It is made for the app that you use now. If you change your app, this wish ends. {too}</p>{}",
                quote(words),
                act(&[change, back("Leave it as it is", ways)])
            );
            Piece::new("mine", MAKE, "This ends your wish", below).says(Says::NotPossible)
        }
        // The questions stand on `try`, and what can't be shown is no piece: the script keeps the one that it has.
        Shows::Yes { .. } | Shows::No { .. } | Shows::CantShow => {
            write(Says::Failed, "We can't show this right now.", String::new())
        }
    }
}

fn not_sent(why: NotSent) -> (Says, &'static str) {
    match why {
        NotSent::Empty => (Says::NotUnderstood, "Write your wish first."),
        NotSent::TooLong => (Says::NotUnderstood, TOO_LONG),
        NotSent::Unseen => (Says::NotUnderstood, UNSEEN),
        NotSent::NoSuchPlace => (Says::NotPossible, NO_SUCH_PLACE),
        NotSent::TooOld => (
            Says::NotPossible,
            "This page was too old, so your wish was not sent. Send it again.",
        ),
        NotSent::NoAnswer => (Says::Failed, NO_ANSWER),
    }
}

pub const TOO_LONG: &str = "That is too long. A wish has at most 4,096 characters.";
pub const UNSEEN: &str = "There were characters in your words that nobody can see. We took them out. Read your words and \
                          send them again.";

fn to_manage(text: &'static str, ways: Ways<'_>) -> String {
    let to = escape(ways.manage);
    format!("<a class=\"inline\" href=\"{to}\">{text}</a>")
}

/// Back to how things stand, in the panel.
fn back(text: &'static str, ways: Ways<'_>) -> String {
    format!("<a class=\"inline\" href=\"{}\">{text}</a>", ways.wish())
}

fn about(page: &Page, ways: Ways<'_>, places: &Places, around: &Around<'_>) -> Piece {
    let mut piece = match &page.now {
        Now::NoWish => write(WHAT, "", page, ways, around),
        Now::Again { words, card } => {
            let typed = match card {
                Some(card) => not_like_this(words.as_str(), card.as_str()),
                None => words.as_str().to_owned(),
            };
            write(WHAT, &typed, page, ways, around)
        }
        Now::InLine { words, before } => {
            let below = quote(words) + &in_line(*before) + GO_ON;
            Piece::new("line", BUILDING, "Your wish is in line", below).changes()
        }
        Now::Working {
            words,
            at,
            asks_if_okay,
            ..
        } => {
            let below = quote(words) + &steps(*at, *asks_if_okay) + GO_ON;
            Piece::new("working", BUILDING, "We are on it", below).changes()
        }
        Now::Waits { words } => {
            let below = quote(words)
                + "<p>We can't go on with it right now. It is kept, and we try again by ourselves.</p>";
            Piece::new("waits", BUILDING, "Your wish has to wait", below).changes()
        }
        Now::Ready { words, .. } => {
            let below = format!(
                "{}<p>It is your own app with the change. While you try it, nothing is sent to others. Your app stays as \
                 it is until you say yes.</p>{}",
                quote(words),
                act(&[bright("Try it", around.trial)])
            );
            Piece::new("ready", READY, READY, below)
        }
        Now::Own { .. } | Now::Normal => {
            let below = form_or_why(WHAT, "", page, ways, around);
            Piece::new(ways.spot.map_or("mine", |_| "note"), MAKE, WHAT, below)
        }
        Now::Over { words } => {
            let told = "<p>The trial changed nothing in your own app.</p>";
            again(("over", SAY_IT), told, words, page, ways, around)
        }
        Now::NotBuilt { words, no } => {
            let told = sentence(no) + judged(no);
            again(("no", once_more(no)), &told, words, page, ways, around)
        }
        Now::OutOfDate { words } => {
            let told = sentence(&Problem::Changed);
            again(("old", "Your wish"), &told, words, page, ways, around)
        }
    };
    // While a wish is open, a change of the app would end it, and nobody should do that by the way.
    if !page.now.is_open() {
        piece.below += &below_the_form(piece.state, page, ways, places, around);
    }
    piece
}

fn below_the_form(
    state: &str,
    page: &Page,
    ways: Ways<'_>,
    places: &Places,
    around: &Around<'_>,
) -> String {
    // Somebody who reads why their own wish came to nothing gets no other one offered.
    let others = if ["write", "mine"].contains(&state) {
        places.others.as_str()
    } else {
        ""
    };
    let again = ways.wish() + "&amp;";
    let apps = apps(&page.apps, Some(&again), &places.share, around);
    let earlier = if page.earlier.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", to_manage("Earlier wishes", ways))
    };
    format!("{others}{apps}{earlier}")
}

const SAY_IT: &str = "Say it another way";

fn write(
    label: &'static str,
    typed: &str,
    page: &Page,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Piece {
    let below = form_or_why(label, typed, page, ways, around);
    Piece::new(asks_for_words(ways), MAKE, WHAT, below)
}

/// What became of a wish (`told` is markup), and the form with its words, so nobody has to type them twice.
fn again(
    (state, label): (&'static str, &'static str),
    told: &str,
    words: &WishWords,
    page: &Page,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Piece {
    let form = form_or_why(label, words.as_str(), page, ways, around);
    // They have read what became of it, and now they write.
    if ways.spot.is_some() {
        return Piece::new("note", MAKE, WHAT, form);
    }
    let below = format!("{told}<h2>{label}</h2>{form}");
    Piece::new(state, MAKE, heading(page, around), below)
}

/// `asks_if_okay` is that of `Now::Working`: nothing here says that we looked at a wish if nobody did.
fn steps(at: At, asks_if_okay: bool) -> String {
    // Not "okay": a later step can still say no.
    let was_asked = asks_if_okay.then_some((DONE, "We checked what your wish is for"));
    let (okay, building) = match at {
        At::AsksIfOkay => (Some((NOW, CHECKING)), (LATER, BUILDING)),
        At::WritesTest | At::WritesCode | At::RunsTest | At::GetsReady => {
            (was_asked, (NOW, BUILDING))
        }
    };
    let steps = okay.into_iter().chain([building, (LATER, READY)]);
    let lines: String = steps
        .map(|((kind, mark), step)| {
            format!("<li{kind}><span aria-hidden=\"true\">{mark}</span>{step}</li>")
        })
        .collect();
    format!("<ol class=\"steps\" role=\"list\">{lines}</ol>")
}

/// How a step looks: the class, and what stands in the circle in front of it.
const DONE: (&str, &str) = ("", "✓");
const NOW: (&str, &str) = (" class=\"now\" aria-current=\"step\"", "");
const LATER: (&str, &str) = (" class=\"later\"", "");

/// The new wish after a "no": the old words, and only what the person says about them.
pub fn not_like_this(words: &str, because: &str) -> String {
    format!("{words}\n\nNot like this: {because}")
}

/// Whether somebody can keep what they try. **Nobody keeps what they haven't seen.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Now,
    /// The frame has not shown the change yet.
    NotYet,
    /// The version can't start, and the frame has the normal app.
    Never,
}

const NOT_YET: &str = "You can keep it as soon as you see it here.";
/// What each of the two buttons does.
const YES_SAYS: &str = "Keep it: from then on it can save and send in your name. You can go back to the normal app at any time.";
const NO_SAYS: &str =
    "<p class=\"quiet\">No: it goes away for you, with what you saved while you tried it.</p>";

/// The small strip on `try`, so that the change can be seen. **What a yes changes stands above the button,** because there is
/// no second question. `look`: where the change is, as `Frame::where_to_look` says it. Markup.
pub fn trying(
    words: &WishWords,
    it: &Trying,
    look: &str,
    can_keep: Keep,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Piece {
    let update = match &it.owner_checks {
        OwnerChecks::Fails { .. } => format!(
            "<p>This will probably not come along with the next update. {}</p>",
            to_manage("See why", ways)
        ),
        OwnerChecks::Passed | OwnerChecks::NotTried => String::new(),
    };
    let deed = Deed::Decide(Decision::Yes, &it.wish);
    let keep = "<button class=\"main\">Keep it</button>";
    let keep = press(TRIAL_YES, &deed, &it.wish, keep, around);
    let no = format!("<a class=\"button\" href=\"{}&amp;no\">No</a>", ways.wish());
    let card_of = format!("{}&amp;no&amp;{CARD}", ways.wish());
    let (decided, cards) = match it.cards.len() {
        0 => <(String, String)>::default(),
        1 => (
            ": the AI decided 1 thing".to_owned(),
            card_lines(&it.cards, &card_of),
        ),
        more => (
            format!(": the AI decided {more} things"),
            card_lines(&it.cards, &card_of),
        ),
    };
    let (says_so, act) = match can_keep {
        Keep::Now => (YES_SAYS, act(&[no, keep])),
        Keep::NotYet => (NOT_YET, act(&[no])),
        Keep::Never => {
            let cant = "Your version can't start, so this is the normal app. You can't keep what you haven't seen.";
            (cant, act(&[no]))
        }
    };
    // The normal app has nothing new.
    let look = match can_keep {
        Keep::Now | Keep::NotYet => format!("<p>{look}</p>"),
        Keep::Never => String::new(),
    };
    let below = format!(
        "{look}{NO_SAYS}<p>{says_so}</p>{update}{act}\
         <details><summary>More{decided}</summary>{}{cards}</details>",
        quote(words),
    );
    Piece::new("trying", "Keep it?", "You are trying it", below)
}

/// The frame beside the panel is not what the panel would be about: somebody else has signed in since, they try another version, or
/// we have started anew. So nothing can be pressed here. `typed`: what they had sent.
pub fn stale(typed: &str) -> Piece {
    let words = if typed.is_empty() {
        String::new()
    } else {
        "<p>This was not sent. Your words are still here:</p>".to_owned() + &to_copy(typed)
    };
    let below = format!(
        "<p>Something has changed since you opened this page. Open it again to go on.</p>{words}{}",
        act(&[bright(OPEN_AGAIN, "/")])
    );
    Piece::new("stale", OPEN_AGAIN, "This page is from before", below)
}

const OPEN_AGAIN: &str = "Open again";

/// On `try`, and there is nothing to try any more.
pub fn nothing_to_try(around: &Around<'_>) -> Piece {
    let below = act(&[bright("Go to my app", around.app)]);
    let heading = "You are not trying anything now";
    Piece::new("over", MAKE, heading, below)
}

const GOES_AWAY: &str = "What you saved while you tried it goes away too.";

/// "No, because ...". `why`: what was wrong with the answer before this one, which comes again.
pub fn no_because(
    wish: &VersionId,
    typed: &str,
    why: Option<(Says, &str)>,
    ways: Ways<'_>,
    around: &Around<'_>,
) -> Piece {
    let label = "What is wrong with it?";
    let deed = deed_field(&Deed::Decide(Decision::No, wish), around);
    let version = hidden(VERSION, wish.as_str());
    let (says, why) = why.map_or((Says::Fine, String::new()), |(says, why)| {
        (says, problem(why))
    });
    let build = if around.has_ai {
        format!(
            "{}<button class=\"main wide\" name=\"{THEN}\" value=\"{AGAIN}\">Send, and build it again</button>\
             <p class=\"or\">or</p>",
            field(label, BECAUSE, typed)
        )
    } else {
        String::new()
    };
    let (from, reads) = if around.has_ai {
        let from = " We build it again from your first words and these.";
        (from, where_they_go(around.note))
    } else {
        ("", String::new())
    };
    let below = format!(
        "{why}<form method=\"post\" action=\"{TRIAL_NO}\">{deed}{version}{build}\
         <button class=\"wide\" name=\"{THEN}\" value=\"remove\" formnovalidate>Just remove it</button></form>\
         <p class=\"quiet\">{GOES_AWAY} Your own app stays as it is.{from}</p>{reads}<p>{}</p>",
        back("Try some more", ways),
    );
    Piece::new("why", "Keep it?", label, below).says(says)
}

/// The trial is over, and the new wish could not be written down. `try` takes no wish, so the whole text goes there as
/// what it is: the second half of a "no". The same text counts once.
pub fn whole(
    wish: &VersionId,
    typed: &str,
    (says, why): (Says, &str),
    around: &Around<'_>,
) -> Piece {
    let below = format!(
        "{}<form method=\"post\" action=\"{TRIAL_NO}\">{}{}{}{}<button class=\"main wide\">Send</button></form>{}",
        problem(why),
        deed_field(&Deed::Decide(Decision::No, wish), around),
        hidden(VERSION, wish.as_str()),
        hidden(THEN, AGAIN),
        field(WHAT, WORDS, typed),
        who_reads(around),
    );
    Piece::new("write", MAKE, WHAT, below).says(says)
}

/// Right after "Keep it", and once more in their app.
pub fn kept() -> Piece {
    Piece::new("kept", MAKE, "It is yours now", YOURS.to_owned())
}

pub fn removed() -> Piece {
    let below = "<p>Your app is as it was before.</p>".to_owned();
    Piece::new("over", MAKE, "It is gone", below)
}

/// The new wish after a "no" is written down.
pub fn sent_again(words: &WishWords) -> Piece {
    Piece::new("line", BUILDING, "We are on it", quote(words) + GO_ON).changes()
}

pub const YES_BEFORE: &str = "You said yes to it before, so this was not sent.";
pub const SAY_WHAT: &str = "Write first what is wrong with it.";
