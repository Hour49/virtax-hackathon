//! The places on a page that somebody can point at, and a copy of the page in which each of them is a link of ours (spec 12,
//! part 2). The page comes from a version, so nothing of it is in the copy that isn't on a list of ours.

use crate::{IN_A_LINE, TooMuch, UNSEEN, tree};
use scraper::{ElementRef, Html};
use std::fmt::Write;

/// They come over with the attributes of `ATTRIBUTES`. Of every other element only what stands in it does.
const ELEMENTS: [&str; 56] = [
    "abbr",
    "article",
    "aside",
    "b",
    "blockquote",
    "body",
    "br",
    "caption",
    "code",
    "col",
    "colgroup",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "em",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "label",
    "legend",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "s",
    "section",
    "small",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
];
const ATTRIBUTES: [&str; 8] = [
    "class", "id", "lang", "dir", "colspan", "rowspan", "scope", "style",
];
/// Nothing in them comes over, besides what no browser shows. What stands in a field is typed by somebody and no part of the page.
const LEFT_OUT: [&str; 7] = ["embed", "img", "math", "object", "picture", "source", "svg"];
const FIELDS: [&str; 3] = ["input", "select", "textarea"];
const EMPTY: [&str; 3] = ["br", "col", "hr"];

/// Marks of ours. An element of the page doesn't bring them along.
const PLACE: &str = "place";
const HERE: &str = "here";
const BUTTON: &str = "place-button";
const FIELD: &str = "place-field";
const STYLE: &str = "a.place{color:inherit;cursor:pointer;text-decoration:underline dotted;text-underline-offset:.2em}\
a.place:hover,a.place:focus-visible{outline:2px solid;outline-offset:3px}\
.place-button{display:inline-block;padding:.4rem .8rem;border:1px solid;border-radius:.4rem}\
.place-field{display:inline-block;min-width:8rem;min-height:1.5rem;border:1px solid}\
a.here{outline:3px solid;outline-offset:3px;scroll-margin:6rem}";
/// The largest style file that comes along. Starting value.
const MAX_STYLE: usize = 256 * 1024;
/// So many of them. Starting value.
const MAX_STYLES: usize = 4;

type Attributes = Vec<(&'static str, String)>;

/// A page as somebody points at it.
pub struct Pointed {
    page: Option<String>,
    places: Vec<String>,
    styles: Vec<String>,
    /// Those of `<html>`.
    attributes: Attributes,
    body: Vec<Node>,
}

struct Node {
    kind: Kind,
    start: Start,
    /// It is a place, or one is in it.
    has_place: bool,
    is_in_a_line: bool,
}

enum Kind {
    Text(String),
    Element(&'static str, Attributes, Vec<Node>),
    /// The name comes from our list.
    Place(String, Attributes, Vec<Node>),
}

/// `known` are the names of the app. Nothing else can come out as a name.
pub fn point(html: &[u8], known: &[&str]) -> Result<Pointed, TooMuch> {
    let html = tree(html)?.html;
    let mut known = known.to_vec();
    // The longest one that fits wins.
    known.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let mut reader = Reader {
        // With the colon behind it, and one more to see that a text goes on.
        most: known.first().map_or(0, |name| name.len()) + 2,
        known,
        page: None,
    };
    let root = html.root_element();
    let body = root.children().filter_map(ElementRef::wrap);
    let body: Vec<Node> = body.flat_map(|element| reader.element(element)).collect();
    let mut places = vec![];
    names(&body, &mut places);
    Ok(Pointed {
        page: reader.page.flatten(),
        places,
        styles: styles(&html),
        attributes: attributes(root),
        body,
    })
}

impl Pointed {
    /// The first heading, if it is a known name.
    pub fn page(&self) -> Option<&str> {
        self.page.as_deref()
    }

    /// The name of each place, in the order of the page. Its number is its place in this list, and in the link
    /// `/place/<number>` of the copy.
    pub fn places(&self) -> &[String] {
        &self.places
    }

    /// The style files that the page names, as paths of its own address.
    pub fn styles(&self) -> &[String] {
        &self.styles
    }

    /// The whole copy, with what stands in these style files. `here`: the place with the ring around it.
    pub fn copy(&self, styles: &[&str], here: Option<usize>) -> String {
        let mut copy = Copy {
            html: "<!doctype html><html".to_owned(),
            number: 0,
            here,
        };
        copy.attributes(&self.attributes);
        copy.html += "><head><meta charset=\"utf-8\">\
                      <meta name=\"viewport\" content=\"width=device-width\"><title></title>";
        for style in styles.iter().filter(|one| takes(one)).take(MAX_STYLES) {
            copy.style(style);
        }
        copy.style(STYLE);
        copy.html += "</head>";
        copy.nodes(&self.body);
        copy.html += "</html>";
        copy.html
    }
}

/// Whether a copy has this style file in it. Nobody has to keep another one.
///
/// **What stands behind a `</style>` never went through our list.** Nothing else ends a style.
pub fn takes(style: &str) -> bool {
    style.len() <= MAX_STYLE && !style.contains("</")
}

fn names(nodes: &[Node], places: &mut Vec<String>) {
    for node in nodes.iter().filter(|node| node.has_place) {
        match &node.kind {
            Kind::Place(name, ..) => places.push(name.clone()),
            Kind::Element(_, _, inside) => names(inside, places),
            Kind::Text(_) => {}
        }
    }
}

/// Only files of the page's own address, by their whole path. A version could make a browser ask somebody else, and we don't.
fn styles(html: &Html) -> Vec<String> {
    let links = html.tree.nodes().filter_map(ElementRef::wrap);
    let links = links.filter(|one| {
        let rel = one.attr("rel").unwrap_or_default();
        let mut words = rel.split_ascii_whitespace();
        one.value().name() == "link" && words.any(|word| word.eq_ignore_ascii_case("stylesheet"))
    });
    let paths = links.filter_map(|one| one.attr("href"));
    let is_own = |path: &&str| {
        let is_plain = |byte: u8| byte.is_ascii_graphic() && byte != b'\\';
        path.starts_with('/') && !path.starts_with("//") && path.bytes().all(is_plain)
    };
    let paths = paths.filter(is_own).take(MAX_STYLES);
    paths.map(str::to_owned).collect()
}

/// Those on our list, without the marks of ours.
fn attributes(element: ElementRef<'_>) -> Attributes {
    let known = ATTRIBUTES.into_iter();
    let found = known.filter_map(|name| Some((name, element.attr(name)?)));
    let ours = |word: &&str| ![PLACE, HERE, BUTTON, FIELD].contains(word);
    let found = found.filter_map(|(name, value)| match name {
        "class" => {
            let words: Vec<_> = value.split_ascii_whitespace().filter(ours).collect();
            (!words.is_empty()).then(|| (name, words.join(" ")))
        }
        "id" => ours(&value).then(|| (name, value.to_owned())),
        _ => Some((name, value.to_owned())),
    });
    found.collect()
}

fn with_class(mut attributes: Attributes, class: &str) -> Attributes {
    match attributes.iter_mut().find(|(name, _)| *name == "class") {
        Some((_, words)) => *words = format!("{class} {words}"),
        None => attributes.push(("class", class.to_owned())),
    }
    attributes
}

/// How a text begins, as a person reads it: white space and the edges of elements are one space.
#[derive(Clone, Default)]
struct Start {
    text: String,
    /// A space stands before it, or behind it.
    opens: bool,
    closes: bool,
}

impl Start {
    /// `most`: nobody needs more of it.
    fn of(text: &str, most: usize) -> Self {
        let mut start = Self {
            opens: text.starts_with(|c: char| c.is_ascii_whitespace()),
            ..Self::default()
        };
        for word in text.split_ascii_whitespace() {
            if start.text.len() >= most {
                return start;
            }
            if !start.text.is_empty() {
                start.text.push(' ');
            }
            start.text.extend(word.chars().take(most));
        }
        start.closes = text.ends_with(|c: char| c.is_ascii_whitespace());
        start
    }

    fn add(&mut self, next: &Self, most: usize) {
        if self.text.len() >= most {
            return;
        }
        if next.text.is_empty() {
            self.closes |= next.opens || next.closes;
            return;
        }
        if self.text.is_empty() {
            self.opens |= self.closes || next.opens;
        } else if self.closes || next.opens {
            self.text.push(' ');
        }
        self.text += &next.text;
        self.closes = next.closes;
    }
}

struct Reader<'a> {
    known: Vec<&'a str>,
    most: usize,
    /// The name of the first heading, once there was one.
    page: Option<Option<String>>,
}

impl<'a> Reader<'a> {
    /// It calls itself for each element inside. `tree` has a limit for that.
    fn element(&mut self, element: ElementRef<'_>) -> Vec<Node> {
        let name = element.value().name();
        if UNSEEN.contains(&name) || LEFT_OUT.contains(&name) || is_hidden(element) {
            return vec![];
        }
        let is_input = name == "input";
        let kind = element.attr("type").unwrap_or_default();
        let is_button = name == "button"
            || is_input
                && ["submit", "button"]
                    .iter()
                    .any(|one| kind.eq_ignore_ascii_case(one));
        if FIELDS.contains(&name) && !is_button {
            let field = with_class(attributes(element), FIELD);
            return vec![self.node("span", field, vec![], true)];
        }

        let is_heading = matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        // Headings inside of it come later.
        let is_first = is_heading && self.page.is_none();
        if is_first {
            self.page = Some(None);
        }
        let mut inside = if is_input {
            vec![self.text(element.attr("value").unwrap_or_default())]
        } else {
            self.inside(element)
        };
        let is_link = name == "a";
        let is_named = is_link || is_button || is_heading || matches!(name, "label" | "th");
        let found = self.name(&self.start(&inside), is_named);
        if is_first {
            let is_whole = |name: &&str| self.start(&inside).text == **name;
            self.page = Some(found.filter(is_whole).map(str::to_owned));
        }

        let mut its = attributes(element);
        if is_button {
            its = with_class(its, BUTTON);
        }
        if let Some(found) = found {
            let is_line = inside.iter().all(|one| one.is_in_a_line && !one.has_place);
            if (is_link || is_button) && is_line {
                return vec![self.place(found, its, inside)];
            }
            inside = self.with_a_place(inside, found);
        }
        // An address or a button of the page is only text here.
        if is_link || is_button {
            return vec![self.node("span", its, inside, true)];
        }
        match ELEMENTS.iter().find(|known| **known == name) {
            Some(name) => {
                let is_in_a_line = IN_A_LINE.contains(name) || *name == "label";
                vec![self.node(name, its, inside, is_in_a_line)]
            }
            None => inside,
        }
    }

    fn inside(&mut self, element: ElementRef<'_>) -> Vec<Node> {
        let mut inside = vec![];
        for child in element.children() {
            if let Some(text) = child.value().as_text() {
                inside.push(self.text(text));
            } else if let Some(child) = ElementRef::wrap(child) {
                inside.extend(self.element(child));
            }
        }
        inside
    }

    fn text(&self, text: &str) -> Node {
        Node {
            start: Start::of(text, self.most),
            kind: Kind::Text(text.to_owned()),
            has_place: false,
            is_in_a_line: true,
        }
    }

    fn node(
        &self,
        name: &'static str,
        attributes: Attributes,
        inside: Vec<Node>,
        is_in_a_line: bool,
    ) -> Node {
        let mut start = self.start(&inside);
        start.opens |= !is_in_a_line;
        start.closes |= !is_in_a_line;
        Node {
            start,
            has_place: inside.iter().any(|one| one.has_place),
            kind: Kind::Element(name, attributes, inside),
            is_in_a_line,
        }
    }

    fn place(&self, name: &str, attributes: Attributes, inside: Vec<Node>) -> Node {
        Node {
            start: self.start(&inside),
            kind: Kind::Place(name.to_owned(), with_class(attributes, PLACE), inside),
            has_place: true,
            is_in_a_line: true,
        }
    }

    fn start(&self, nodes: &[Node]) -> Start {
        let mut start = Start::default();
        for node in nodes {
            start.add(&node.start, self.most);
        }
        start
    }

    /// `is_named`: its whole text can be a name. In every element, a name and a colon can stand in front.
    fn name(&self, start: &Start, is_named: bool) -> Option<&'a str> {
        let text = start.text.as_str();
        let fits = |name: &&&str| {
            let rest = text.strip_prefix(**name);
            rest.is_some_and(|rest| rest.starts_with(':') || is_named && rest.is_empty())
        };
        self.known.iter().find(fits).copied()
    }

    /// The link goes around what stands in the first line. A place that is in there already is enough.
    fn with_a_place(&self, mut nodes: Vec<Node>, name: &str) -> Vec<Node> {
        let is_blank = |node: &Node| node.start.text.is_empty();
        let Some(first) = nodes.iter().position(|node| !is_blank(node)) else {
            return nodes;
        };
        let is_free = |node: &&Node| node.is_in_a_line && !node.has_place;
        let count = nodes.iter().skip(first).take_while(is_free).count();
        if count == 0 {
            // One box in another one: the text stands in the inner one.
            if let Some(Node {
                kind: Kind::Element(_, _, inside),
                has_place: has_place @ false,
                ..
            }) = nodes.get_mut(first)
            {
                *inside = self.with_a_place(std::mem::take(inside), name);
                *has_place = inside.iter().any(|one| one.has_place);
            }
            return nodes;
        }
        let behind = nodes.split_off(first + count);
        let line = nodes.split_off(first);
        if self.start(&line).text.starts_with(name) {
            nodes.push(self.place(name, vec![], line));
        } else {
            nodes.extend(line);
        }
        nodes.extend(behind);
        nodes
    }
}

/// As `Reader::start` in this crate has it.
fn is_hidden(element: ElementRef<'_>) -> bool {
    let has = |name| element.attr(name).is_some();
    let is_dialog = element.value().name() == "dialog";
    let kind = element.attr("type").unwrap_or_default();
    has("hidden")
        || is_dialog && !has("open")
        || !is_dialog && has("popover")
        || element.value().name() == "input" && kind.eq_ignore_ascii_case("hidden")
}

/// Writes the copy. **Every text and every value goes through `escaped`.**
struct Copy {
    html: String,
    /// Of the next place.
    number: usize,
    here: Option<usize>,
}

impl Copy {
    fn style(&mut self, style: &str) {
        self.html += "<style>";
        self.html += style;
        self.html += "</style>";
    }

    fn attributes(&mut self, attributes: &Attributes) {
        for (name, value) in attributes {
            self.html += " ";
            self.html += name;
            self.html += "=\"";
            self.escaped(value);
            self.html += "\"";
        }
    }

    fn escaped(&mut self, text: &str) {
        for letter in text.chars() {
            match letter {
                '&' => self.html += "&amp;",
                '<' => self.html += "&lt;",
                '>' => self.html += "&gt;",
                '"' => self.html += "&quot;",
                _ => self.html.push(letter),
            }
        }
    }

    fn nodes(&mut self, nodes: &[Node]) {
        for node in nodes {
            match &node.kind {
                Kind::Text(text) => self.escaped(text),
                Kind::Element(name, attributes, inside) => {
                    self.html += "<";
                    self.html += name;
                    self.attributes(attributes);
                    self.html += ">";
                    if !EMPTY.contains(name) {
                        self.nodes(inside);
                        self.html += "</";
                        self.html += name;
                        self.html += ">";
                    }
                }
                Kind::Place(_, attributes, inside) => self.place(attributes, inside),
            }
        }
    }

    fn place(&mut self, attributes: &Attributes, inside: &[Node]) {
        let number = self.number;
        self.number += 1;
        let mut its = attributes.clone();
        if self.here == Some(number) {
            its.retain(|(name, _)| *name != "id");
            its = with_class(its, HERE);
            its.push(("id", HERE.to_owned()));
        }
        // A `String` takes everything that is written into it.
        let _ = write!(self.html, "<a href=\"/place/{number}#{HERE}\"");
        self.attributes(&its);
        self.html += ">";
        self.nodes(inside);
        self.html += "</a>";
    }
}
