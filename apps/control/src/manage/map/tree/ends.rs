//! What stands above the trunk and at the ends of the branches.

use super::grow::class;
use super::place::{MOST_WORDS, Places};
use super::{Branch, LevelState, Tree, Way};
use crate::frame::escape;
use crate::manage::map::words::short;
use std::fmt::Write as _;

/// From one line of a label to the next: for the words of the wish, and for how it came through.
const LINE: f64 = 20.0;
const SMALL_LINE: f64 = 17.0;
/// For the words of one wish.
const MOST_LINES: usize = 3;

/// The words at the end of one branch, before we know whether they have to move.
struct Label {
    is_left: bool,
    y: f64,
    high: f64,
    /// How far they begin from the middle, and how much room they need from there, both without a sign.
    begins: f64,
    wide: f64,
    anchor: &'static str,
    class: &'static str,
    html: String,
}

/// Also how far the words reach from the middle. `has_words`: the owner wants to see the words of the wishes.
pub(super) fn ends(tree: &Tree<'_>, places: &Places, has_words: bool) -> (String, f64) {
    let normal = if places.sheet.has_words {
        normal_app(tree, places)
    } else {
        String::new()
    };
    if places.is_dense {
        return (normal, 0.0);
    }
    if !places.sheet.has_words || tree.branches.len() > MOST_WORDS {
        let numbers = tree.branches.iter().map(|one| number(one, places));
        return (normal + &numbers.collect::<String>(), 0.0);
    }
    let labels = tree.branches.iter();
    let labels = labels.filter_map(|one| label(one, tree, places, has_words));
    let (labels, reach) = beside_each_other(labels.collect(), tree.top());
    (normal + &labels, reach)
}

fn normal_app(tree: &Tree<'_>, places: &Places) -> String {
    let (x, zoom) = (places.sheet.foot.0, places.scale.zoom);
    let (y, it) = (places.up(1.0) - 30.0, class(tree.top()));
    let people = match tree.people {
        None => String::new(),
        Some(0) => "nobody uses".to_owned(),
        Some(1) => "1 person uses".to_owned(),
        Some(many) => format!("{many} people use"),
    };
    format!(
        "<g class=\"l {it}\"><text class=\"r live\" x=\"{x}\" y=\"{y:.1}\" font-size=\"{:.1}\">The normal app</text>\
         <text class=\"r\" x=\"{x}\" y=\"{:.1}\" font-size=\"{:.1}\">{people}</text></g>",
        16.5 * zoom,
        y - LINE * zoom,
        14.0 * zoom
    )
}

/// Only the number of the wish, where there is no room for words.
fn number(one: &Branch<'_>, places: &Places) -> String {
    let (x, y) = places.at(one.number, 1.0);
    let tip = places.tip(one.number).to_radians();
    let (away, letters) = (places.scale.sign + 13.0, places.sheet.letters);
    format!(
        "<text class=\"num {}\" x=\"{:.1}\" y=\"{:.1}\" font-size=\"{letters}\">{}</text>",
        class(one.signs.last().map_or(0, |last| last.at)),
        x + away * tip.cos(),
        y - away * tip.sin() + letters * 0.35,
        one.number
    )
}

fn label(one: &Branch<'_>, tree: &Tree<'_>, places: &Places, has_words: bool) -> Option<Label> {
    let (last, zoom) = (one.signs.last()?, places.scale.zoom);
    let ((x, y), tip) = (places.at(one.number, 1.0), places.tip(one.number));
    let (sideways, up) = (tip.to_radians().cos().abs(), tip.to_radians().sin());
    let away = 26.0 * zoom * (sideways * 0.7 + 0.3);
    let (anchor, x) = match tip {
        tip if tip > 97.0 => ("end", x - away),
        tip if tip < 83.0 => ("start", x + away),
        _ => ("middle", x),
    };
    let wish = match has_words {
        true => words(one.text, if sideways < 0.5 { 20 } else { 25 }),
        false => vec![String::new()],
    };
    // That nobody wrote down how stands in the legend. Here it is one sentence too many.
    let mut how = match last.way == Way::Along {
        true => "came along".to_owned(),
        false => last.says(tree.is(last.at, LevelState::Next)),
    };
    if let Some(many @ 2..) = one.people {
        how += &format!(". {many} people");
    }
    let how = wrap(&how, 32);

    let high = (wish.len() as f64 * LINE + how.len() as f64 * SMALL_LINE) * zoom;
    let above = if places.scale.is_few { 12.0 } else { 0.0 };
    let first = y - high * (up + 1.0) / 2.0 + 14.0 * zoom - 10.0 * up - above;
    let long = |line: &String, letter: f64| line.chars().count() as f64 * letter;
    let wide = wish.iter().map(|line| long(line, 8.6) + 26.0);
    let wide = wide.chain(how.iter().map(|line| long(line, 7.0)));
    Some(Label {
        is_left: tip > 90.0,
        y: first - 16.0 * zoom,
        high,
        begins: (x - places.sheet.foot.0).abs(),
        wide: wide.fold(0.0, f64::max) * zoom,
        anchor,
        class: last.way.class(),
        html: texts(one.number, (x, first), zoom, has_words, [wish, how]),
    })
}

/// Each line is a `text` of its own: a space at the end of a `tspan` would move a line that ends at the right.
fn texts(
    number: u32,
    (x, first): (f64, f64),
    zoom: f64,
    has_words: bool,
    [wish, how]: [Vec<String>; 2],
) -> String {
    let words = match has_words {
        true => format!(" data-words=\"{number}\""),
        false => String::new(),
    };
    let mut html = format!("<g{words} font-size=\"{:.1}\">", 16.5 * zoom);
    let mut y = first;
    for (nth, line) in wish.iter().enumerate() {
        let number = match nth {
            0 => format!("<tspan class=\"no\">{number}</tspan> "),
            _ => String::new(),
        };
        // Writing to a `String` can't fail.
        let _ = write!(
            html,
            "<text x=\"{x:.1}\" y=\"{y:.1}\">{number}{}</text> ",
            escape(line)
        );
        y += LINE * zoom;
    }
    let _ = write!(
        html,
        "</g><g data-said=\"{number}\" font-size=\"{:.1}\">",
        14.0 * zoom
    );
    for line in &how {
        let _ = write!(
            html,
            "<text class=\"st\" x=\"{x:.1}\" y=\"{y:.1}\">{}</text> ",
            escape(line)
        );
        y += SMALL_LINE * zoom;
    }
    html + "</g>"
}

/// From the top down on each side: one that would touch the one above it moves outwards. Also where the outermost ends.
fn beside_each_other(mut labels: Vec<Label>, top: usize) -> (String, f64) {
    labels.sort_by(|a, b| a.y.total_cmp(&b.y));
    let (mut html, mut reach) = (String::new(), 0.0_f64);
    // Where the last one ends on this side: below, and outside.
    let (mut left, mut right) = (None::<(f64, f64)>, None::<(f64, f64)>);
    for one in labels {
        let above = if one.is_left { &mut left } else { &mut right };
        let out = match *above {
            Some((below, outside)) if one.y < below + 4.0 => (outside + 12.0 - one.begins).max(0.0),
            _ => 0.0,
        };
        let outside = one.begins + out + one.wide;
        reach = reach.max(outside);
        *above = Some((one.y + one.high, outside));
        let moved = match out {
            0.0 => String::new(),
            out => {
                let out = if one.is_left { -out } else { out };
                format!(" transform=\"translate({out:.1} 0)\"")
            }
        };
        html += &format!(
            "<g class=\"l {} {}\"{moved} text-anchor=\"{}\">{}</g>",
            one.class,
            class(top),
            one.anchor,
            one.html
        );
    }
    (html, reach)
}

/// The words of a wish. More lines would leave the picture at the top. All of them stand below it.
fn words(text: &str, most: usize) -> Vec<String> {
    let longest = most * MOST_LINES;
    let cut = (1..=longest)
        .rev()
        .map(|long| lines(&short(text, long), most));
    let mut fits = cut.filter(|lines| lines.len() <= MOST_LINES);
    wrap(&fits.next().unwrap_or_default().join(" "), most)
}

/// As few lines as fit, and then as even as possible. A word that is longer than a line stays whole.
fn wrap(text: &str, most: usize) -> Vec<String> {
    let few = lines(text, most);
    let narrower = (8..most).map(|most| lines(text, most));
    let mut even = narrower.filter(|lines| lines.len() == few.len());
    even.next().unwrap_or(few)
}

fn lines(text: &str, most: usize) -> Vec<String> {
    let mut all = vec![];
    let mut line = String::new();
    for word in text.split_whitespace() {
        let long = line.chars().count() + 1 + word.chars().count();
        if !line.is_empty() && long > most {
            all.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line += word;
    }
    all.push(line);
    all
}
