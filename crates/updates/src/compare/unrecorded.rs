//! What a page runs, loads or opens by itself: a script, a picture, a film, the next page. We have recorded only the page
//! and its style files, so nobody knows what this shows or sends. The version is never the same if it has something like
//! that and the new app doesn't have it on this page, or if it has it more often.
//!
//! What our policy blocks needs no rule. It has `frame-src 'none'` and `object-src 'none'`
//! (`apps/control/src/router/headers.rs`), so that is an `iframe`, a `frame`, an `embed` and an `object`.

use super::Found;
use super::lists::how_often;
use super::pages::{Element, Name, Node};
use super::types::Look;
use std::collections::BTreeMap;
use std::hash::Hash;

const SVG: &str = "http://www.w3.org/2000/svg";

#[derive(Default)]
pub(super) struct Unrecorded<'n, 'a> {
    scripts: Vec<Script<'n, 'a>>,
    /// As they stand on the page: an address, or a style from `url(` on.
    loads: Vec<String>,
}

/// An element with all that is in it, or an attribute with its value.
#[derive(PartialEq, Eq, Hash)]
enum Script<'n, 'a> {
    Element(&'n Element<'a>),
    Attribute(Name<'a>, &'a str),
}

impl<'n, 'a> Unrecorded<'n, 'a> {
    /// Also of what is inside of this node, and in a drawing or a template.
    pub fn add(&mut self, node: &'n Node<'a>) {
        let Node::Element(element) = node else {
            return;
        };
        if let [_, "script"] = element.name {
            self.scripts.push(Script::Element(element));
        }
        if let [_, "style"] = element.name {
            // In a drawing, a comment can stand between two parts of its text.
            let mut css = String::new();
            for node in &element.inside {
                if let Node::Text(text) = node {
                    css.push_str(text);
                }
            }
            self.loads.extend(loads_of(css.as_bytes(), true));
        }
        for (name, value) in &element.attributes {
            let value = value.unwrap_or_default();
            if is_script(name, value) {
                self.scripts.push(Script::Attribute(*name, value));
            }
            if is_load(element, name, value) {
                self.loads.push(value.to_owned());
            }
            let is_style = *name == ["", "style"];
            self.loads.extend(loads_of(value.as_bytes(), is_style));
        }
        for node in &element.inside {
            self.add(node);
        }
    }
}

/// What a page of the version has and the one of the new app doesn't.
pub(super) fn judge([app, version]: [Unrecorded; 2]) -> impl Iterator<Item = (Found, String)> {
    let script = has_more(version.scripts, app.scripts);
    let script = script.then(|| different("a script that the new app doesn't have"));
    let load = has_more(version.loads, app.loads).then(|| different(NEW_LOAD));
    script.into_iter().chain(load)
}

/// The same for all style files of a page. Those that one of them imports are among them.
pub(super) fn judge_styles(
    [app, version]: [&BTreeMap<String, Vec<u8>>; 2],
) -> Option<(Found, String)> {
    let [app, version] =
        [app, version].map(|files| files.values().flat_map(|css| loads_of(css, true)));
    has_more(version, app).then(|| different(NEW_LOAD))
}

const NEW_LOAD: &str = "something that it loads by itself and the new app doesn't";

fn different(place: &str) -> (Found, String) {
    (Found::Look(Look::LooksDifferent), place.to_owned())
}

/// It stops at the first one, because a version can send millions of them.
fn has_more<T: Eq + Hash>(
    version: impl IntoIterator<Item = T>,
    app: impl IntoIterator<Item = T>,
) -> bool {
    let mut in_app = how_often(app);
    version.into_iter().any(|one| match in_app.get_mut(&one) {
        Some(left) if *left > 0 => {
            *left -= 1;
            false
        }
        _ => true,
    })
}

/// Does a browser run something because of this attribute? It does for `onclick` and all of its kind, and for an address
/// that is a script, where it leaves out the ends of lines. A page that stands in an attribute can have any script.
fn is_script([_, name]: &Name, value: &str) -> bool {
    let address = value.replace(['\t', '\n', '\r'], "").to_ascii_lowercase();
    name.starts_with("on") || *name == "srcdoc" || address.contains("javascript:")
}

/// Does a browser ask for this without a click? A style file is compared itself, and what else a `link` fetches in advance
/// is shown nowhere. An address with a host counts, because it can be our own.
fn is_load(element: &Element, [_, attribute]: &Name, value: &str) -> bool {
    let [namespace, name] = element.name;
    let other = |name| {
        let value = element.attributes.get(&["", name]).copied();
        value.flatten().unwrap_or_default()
    };
    match *attribute {
        "background" | "poster" | "src" => {
            // Our policy blocks three of these, and a script has a rule of its own.
            !["embed", "frame", "iframe", "script"].contains(&name) && !is_in_page(value)
        }
        // It has several addresses, so the first one says nothing about the others.
        "srcset" => true,
        "href" if namespace == SVG => match name {
            "a" | "script" => false,
            "image" => !is_in_page(value),
            // `#` is a part of the same drawing. For an image it is the whole page as a picture.
            _ => !is_in_page(value) && !from_start(value).starts_with('#'),
        },
        // It changes the address of something in a drawing.
        "by" | "from" | "to" | "values" => other("attributeName").ends_with("href"),
        // Another page after some time, or the same one again. The second visit to a page is a step of its own, and
        // nobody has recorded this one.
        "content" => other("http-equiv").eq_ignore_ascii_case("refresh"),
        _ => false,
    }
}

/// What a style loads, such as a picture or letters, from the name of the function on. A style file that it imports is
/// compared itself. In an attribute of a drawing that is no style, `#` is a part of the same drawing.
fn loads_of(css: &[u8], is_style: bool) -> impl Iterator<Item = String> {
    css.split(|byte| *byte == b')').filter_map(move |part| {
        let part = String::from_utf8_lossy(part);
        let first = |css: &str| first_load(&css.to_ascii_lowercase(), is_style);
        let load = match first(&part) {
            Some(at) => part.get(at..),
            // The code of a letter can hide the name: `\75 rl(` is `url(`.
            None if part.contains('\\') => first(&without_codes(&part)).map(|_| &*part),
            None => None,
        };
        load.map(str::to_owned)
    })
}

fn first_load(css: &str, is_style: bool) -> Option<usize> {
    let places = |name| css.match_indices(name).map(|(at, _)| at);
    let is_load = |at: &usize| {
        let before = css.get(..*at).unwrap_or_default();
        let address = from_start(css.get(at + "url(".len()..).unwrap_or_default());
        let address = address.strip_prefix(['"', '\'']).unwrap_or(address);
        let is_part = !is_style && from_start(address).starts_with('#');
        !is_part && !is_in_page(address) && !before.trim_end().ends_with("@import")
    };
    // An `image-set` has several addresses, so the first one says nothing about the others.
    let sets = places("image-set(");
    places("url(").filter(is_load).chain(sets).min()
}

/// With the letters that their codes mean.
fn without_codes(css: &str) -> String {
    let mut parts = css.split('\\');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let digits = part.chars().take(6);
        let digits = digits.take_while(char::is_ascii_hexdigit).count();
        let (code, rest) = part.split_at(digits);
        let letter = u32::from_str_radix(code, 16).ok().and_then(char::from_u32);
        text.extend(letter);
        // The blank after a code belongs to it.
        text.push_str(letter.map_or(rest, |_| rest.trim_start()));
    }
    text
}

/// A picture that stands in the page itself. Our policy blocks it too.
fn is_in_page(address: &str) -> bool {
    let kind = from_start(address).get(.."data:".len());
    kind.is_some_and(|kind| kind.eq_ignore_ascii_case("data:"))
}

/// An address without what browsers leave out before it.
fn from_start(address: &str) -> &str {
    address.trim_start_matches(|letter| letter <= ' ')
}
