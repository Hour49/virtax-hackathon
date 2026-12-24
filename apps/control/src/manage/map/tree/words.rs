//! Everything around the picture, and the same facts in words. Every text that is not ours goes through
//! `escape`. Nobody's name or ID is on this page.

use super::picture::{LEAF, sky};
use super::place::{MANY, MOST_WORDS};
use super::{Branch, Facts, Kind, LevelState, Map, Marks, Sign, Tree, Way};
use crate::frame::escape;
use crate::manage::map::words::short;
use crate::manage::map::{MAP, TREE, Wanted};
use yours_core::choice::WhyNot;
use yours_core::time::{TextTime, Time};

/// Without the ledger.
pub(in crate::manage::map) const NO_TREE: &str = "<h1>Wishtree</h1><p>We can't read our records right now, so \
     there is no tree. Please open the page again in a moment, if it doesn't look again by itself.</p>";
/// The longest list beside the picture that needs no scrolling.
const MOST_LISTED: usize = 13;
/// How many letters of a wish stand below the picture.
const LONGEST: usize = 80;

pub(in crate::manage::map) fn page(
    facts: &Facts,
    map: &Map<'_>,
    marks: &Marks,
    wanted: Wanted,
) -> String {
    let tree = super::of(facts, map, marks);
    let busy = if tree.named(LevelState::Next).is_some() {
        " busy"
    } else {
        ""
    };
    format!(
        "{}{}<div class=\"sky{busy}\">{}{}</div>{}{}",
        top(wanted, facts.now),
        numbers(&tree, map.knows_results),
        sky(&tree, wanted.words),
        behind(&tree),
        legend(&tree),
        in_words(&tree, wanted.words)
    )
}

fn top(wanted: Wanted, now: Time) -> String {
    let time = String::from(TextTime(now));
    let clock = time.get(11..19).unwrap_or_default();
    let words = wanted.words;
    let link = |path, still, grow, words, text| {
        let to = Wanted { still, grow, words }.address(path);
        format!("<a href=\"{}\">{text}</a>", escape(&to))
    };
    let still = match wanted.still || wanted.grow {
        true => link(TREE, false, false, words, "Let it go on"),
        false => link(TREE, true, false, words, "Hold still"),
    };
    let grow = match wanted.grow {
        true => "Show again how it grew",
        false => "Show how it grew",
    };
    let has_words = match words {
        true => "Hide the words of the wishes",
        false => "Show the words of the wishes",
    };
    let links = [
        still,
        link(TREE, false, true, words, grow),
        link(TREE, wanted.still, wanted.grow, !words, has_words),
        link(MAP, false, false, words, "What runs now"),
    ];
    format!(
        "<div class=\"top\"><h1>Wishtree</h1><p class=\"quiet\">As of <time datetime=\"{time}\">{clock} UTC</time>. \
         {}</p></div>",
        links.join(" <span aria-hidden=\"true\">·</span> ")
    )
}

/// What is live and what is tested, and how often each thing happened so far.
fn numbers(tree: &Tree<'_>, knows_results: bool) -> String {
    let wishes = tree.branches.len();
    let live = match tree.named(LevelState::Live) {
        Some(live) => format!("<b>{}</b> is live.", escape(live)),
        None => WHICH_IS_LIVE.to_owned(),
    };
    let next = tree.named(LevelState::Next).map(|next| {
        let on = tree
            .signs()
            .filter(|sign| sign.at == tree.top() && sign.way != Way::Made);
        let (all, work) = on.fold((0, 0), |(all, work), sign| {
            (all + 1, work + usize::from(sign.is_shown_to_work()))
        });
        let work = match all {
            0 if !knows_results => ". We can't read the results now".to_owned(),
            0 => String::new(),
            all => format!(": <b>{work} of {all}</b> work already"),
        };
        let next = escape(next);
        match tree.may_have_switched {
            true => format!(" The switch to <b>{next}</b> has begun."),
            false => {
                format!(" <b>{next}</b> is being tested on a copy{work}. Nobody has moved yet.")
            }
        }
    });
    let updates = match tree.updates {
        0 => "No update so far".to_owned(),
        1 => "In 1 update so far, a wish".to_owned(),
        many => format!("In {many} updates so far, a wish"),
    };
    let did = [
        (Way::Itself, "came along by itself"),
        (Way::Ai(1), "was rebuilt by the AI"),
        (Way::Along, "came along, nobody knows how"),
        (Way::Old(WhyNot::NotSure), "kept its old version"),
        (Way::Main(WhyNot::NotSure), "got the normal app for now"),
    ];
    let did = did.into_iter().filter_map(|(way, text)| {
        let count = tree.count(|one| one.name() == way.name());
        (way != Way::Along || count > 0).then(|| {
            format!(
                "<div><dt>{}{text}</dt><dd data-number=\"{}\">{count}</dd></div>",
                small(way),
                way.name()
            )
        })
    });
    format!(
        "<div class=\"say\"><p class=\"lead\"><b><span data-number=\"wishes\">{wishes}</span> {}</b> on one app. \
         {live}{}</p><div><p class=\"quiet since\">{updates}</p><dl class=\"numbers\">{}</dl></div></div>",
        if wishes == 1 { "wish" } else { "wishes" },
        next.unwrap_or_default(),
        did.collect::<String>()
    )
}

const WHICH_IS_LIVE: &str = "Which release is live is unknown right now.";

/// A sign between words.
fn small(way: Way) -> String {
    format!(
        "<svg viewBox=\"-1.1 -1.1 2.2 2.2\" class=\"{}\" aria-hidden=\"true\">{}</svg>",
        way.class(),
        way.draw(1.0)
    )
}

fn legend(tree: &Tree<'_>) -> String {
    use crate::manage::map::meaning::Outcome;
    let key = |way: Way, text| format!("<li data-key=\"{}\">{}{text}</li>", way.name(), small(way));
    let has = |way: Way| tree.signs().any(|sign| sign.way == way);
    let mut all = key(Way::Made, "the wish is made");
    all += &key(Way::Itself, "came along by itself");
    all += &key(Way::Ai(1), "rebuilt by the AI, with the number of the try");
    if has(Way::Along) {
        all += &key(Way::Along, "came along, nobody wrote down how");
    }
    if tree.branches.len() <= MOST_WORDS && tree.signs().any(|sign| sign.stopped > 0) {
        let sign = small(Way::Stands(Outcome::Failed));
        all += &format!("<li data-key=\"stopped\">{sign}a try that did not pass</li>");
    }
    all += &key(Way::Old(WhyNot::NotSure), "kept the old version");
    all += &key(Way::Main(WhyNot::NotSure), "got the normal app");
    if has(Way::Making) {
        all += &key(Way::Making, "is being made");
    }
    if tree.named(LevelState::Next).is_some() || tree.signs().any(|one| is_a_result(one.way)) {
        let results = Outcome::ALL.into_iter();
        let results = results.filter(|(result, _)| *result != Outcome::Passed);
        all.extend(results.map(|(result, text)| key(Way::Stands(result), text)));
    }
    for (kind, text) in Kind::ALL {
        let is_there = tree.branches.iter().any(|one| one.machines.contains(&kind));
        if is_there || matches!(kind, Kind::Awake | Kind::Asleep) {
            let name = kind.name();
            all += &format!(
                "<li data-key=\"{name}\"><svg viewBox=\"-1 -11 22 22\" aria-hidden=\"true\"><path \
                 class=\"leaf {name}\" d=\"{LEAF}\"/></svg>machine {text}</li>"
            );
        }
    }
    if tree.people.is_some() {
        all += "<li>thicker: more people use it</li>";
    }
    format!("<ul class=\"key\">{all}</ul>")
}

/// Also when the new level is live already and the ledger has not heard of it.
fn is_a_result(way: Way) -> bool {
    matches!(way, Way::Stands(_))
}

/// With many wishes, those that are not on the newest level, beside the picture.
fn behind(tree: &Tree<'_>) -> String {
    let all = tree.branches.iter().filter_map(|one| {
        let last = one.signs.last()?;
        (last.at == tree.top() && last.way.is_behind()).then_some((one.number, last))
    });
    let all: Vec<_> = all.collect();
    if all.is_empty() || tree.branches.len() <= MOST_WORDS {
        return String::new();
    }
    let is_next = tree.is(tree.top(), LevelState::Next);
    let list = all.iter().take(MOST_LISTED).map(|(number, sign)| {
        format!(
            "<li data-behind=\"{number}\">{}<span><a href=\"#wish-{number}\">{number}</a> {}</span></li>",
            small(sign.way),
            sign.says(is_next)
        )
    });
    let more = match all.len().saturating_sub(MOST_LISTED) {
        0 => String::new(),
        more => format!("<p class=\"quiet\">and {more} more</p>"),
    };
    let name = tree.levels.last().map(|level| escape(&level.name));
    format!(
        "<aside class=\"behind\"><h2>Not on {}: {}</h2><ul>{}</ul>{more}</aside>",
        name.unwrap_or_default(),
        all.len(),
        list.collect::<String>()
    )
}

/// The same as the picture says, for whoever does not see it.
fn in_words(tree: &Tree<'_>, has_words: bool) -> String {
    let live = match tree.named(LevelState::Live) {
        Some(live) => format!("{} is live.", escape(live)),
        None => WHICH_IS_LIVE.to_owned(),
    };
    let next = tree
        .named(LevelState::Next)
        .map(|next| match tree.may_have_switched {
            true => format!(" The switch to {} has begun.", escape(next)),
            false => format!(" {} is being tested on a copy.", escape(next)),
        });
    let people = match tree.people {
        None => "How many people use it is unknown right now.".to_owned(),
        known => uses(known),
    };
    let wishes = tree.branches.iter();
    let wishes: String = wishes.map(|one| item(tree, one, has_words)).collect();
    let list = format!(
        "<ul class=\"facts\"><li id=\"main-app\"><p><b>The normal app</b></p><p class=\"quiet\">{live}{} {people}</p>\
         </li>{wishes}</ul>",
        next.unwrap_or_default()
    );
    match tree.branches.len() {
        many if many > MANY => {
            format!("<details><summary>All {many} wishes in words</summary>{list}</details>")
        }
        _ => format!("<h2>The same in words</h2>{list}"),
    }
}

fn item(tree: &Tree<'_>, one: &Branch<'_>, has_words: bool) -> String {
    let words = match has_words {
        true => {
            let words = escape(&short(one.text, LONGEST));
            format!(" <span dir=\"auto\">{words}</span>")
        }
        false => String::new(),
    };
    let on = one.parent.map(|parent| format!("Built on wish {parent}. "));
    let past: String = one.signs.iter().map(|sign| step(tree, sign)).collect();
    format!(
        "<li id=\"wish-{number}\"><p><b>Wish {number}</b>{words}</p><p class=\"quiet\">{}{past}{}</p></li>",
        on.unwrap_or_default(),
        uses(one.people),
        number = one.number
    )
}

fn step(tree: &Tree<'_>, sign: &Sign) -> String {
    let level = tree.levels.get(sign.at).map(|level| escape(&level.name));
    let level = level.unwrap_or_default();
    let is_next = tree.is(sign.at, LevelState::Next);
    match sign.way {
        Way::Made => format!("Made on {level}. "),
        Way::Making => "It is being made. ".to_owned(),
        Way::Itself
        | Way::Ai(_)
        | Way::Along
        | Way::Old(_)
        | Way::Main(_)
        | Way::Absent
        | Way::Stands(_) => {
            let stopped = match sign.stopped {
                0 => String::new(),
                1 => "1 try did not pass. ".to_owned(),
                many => format!("{many} tries did not pass. "),
            };
            format!("{level}: {}. {stopped}", sign.says(is_next))
        }
    }
}

fn uses(people: Option<usize>) -> String {
    match people {
        None => "We don't know how many people use it.".to_owned(),
        Some(0) => "Nobody uses it now.".to_owned(),
        Some(1) => "1 person uses it.".to_owned(),
        Some(many) => format!("{many} people use it."),
    }
}
