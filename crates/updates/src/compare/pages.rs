//! A page in parts that can be compared with those of another page. Everything on it counts, also what nobody
//! sees. Only three things are left out: the order of attributes, spaces that mean nothing, and the value of
//! the form ID.

use super::Found;
use super::became::MAX_WORDS;
use super::lists::{self, Item, Reading, is_like, same_difference, value_fits};
use super::types::{Fault, Look};
use scraper::{ElementRef, Node as Parsed, Selector};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::iter::zip;
use std::ops::Deref;
use yours_core::ids::FormId;
use yours_pages::Tree;

const HTML: &str = "http://www.w3.org/1999/xhtml";

/// What a browser puts on lines of its own, or into the cells of a table. A space at the edge of one of these
/// means nothing. All others stand in a line of text, also those that nobody has listed.
const BLOCKS: [&str; 55] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "legend",
    "li",
    "listing",
    "main",
    "menu",
    "nav",
    "ol",
    "optgroup",
    "option",
    "p",
    "plaintext",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];

/// Every space counts in these. The last five hold their source as text, and nobody knows what it is.
const EXACT: [&str; 11] = [
    "listing",
    "plaintext",
    "pre",
    "script",
    "style",
    "textarea",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "xmp",
];

/// Several of these are one. One that can't be broken is a letter like all others.
const SPACES: [char; 4] = [' ', '\t', '\n', '\r'];

/// A namespace and a name in it. An `a` in a drawing is not the `a` of a page.
type Name<'a> = [&'a str; 2];

/// It has people's words, so it can't be printed.
#[derive(PartialEq, Eq, Hash)]
enum Node<'a> {
    Element(Element<'a>),
    Text(String),
    Comment(&'a str),
    Doctype([&'a str; 3]),
    Instruction([&'a str; 2]),
    /// A shared part stood here, which is compared on its own. It has the number of its selector.
    Shared(usize),
}

#[derive(PartialEq, Eq, Hash)]
struct Element<'a> {
    name: Name<'a>,
    /// `None`: it is the form ID, which is another one each time.
    attributes: BTreeMap<Name<'a>, Option<&'a str>>,
    inside: Vec<Node<'a>>,
}

impl<'a> Item for Node<'a> {
    /// Its name and its ID. So what has an ID never becomes something else. The class app gives one to a task, a
    /// message, a person and a piece of work, but not to a class, and not to each link to one of these.
    type Kind = (Name<'a>, Option<&'a str>);

    fn kind(&self) -> Option<Self::Kind> {
        match self {
            Self::Element(element) => {
                let id = element.attributes.get(&["", "id"]);
                Some((element.name, id.copied().flatten()))
            }
            Self::Text(_)
            | Self::Comment(_)
            | Self::Doctype(_)
            | Self::Instruction(_)
            | Self::Shared(_) => None,
        }
    }

    fn words(&self) -> Vec<(&str, &str)> {
        let mut words = Vec::new();
        self.add_words(&mut words);
        words
    }

    fn has_both(four: [&Self; 4], reading: Reading) -> Result<(), usize> {
        let [
            Self::Element(a),
            Self::Element(a_plus),
            Self::Element(b),
            Self::Element(b_plus),
        ] = four
        else {
            return Err(0);
        };
        let four = [a, a_plus, b, b_plus];
        let attributes = four.iter().flat_map(|element| element.attributes.keys());
        let mut attributes = attributes.collect::<BTreeSet<_>>().into_iter();
        let fits = |name| value_fits(four.map(|element| element.attributes.get(name)));
        if b.name != b_plus.name || !attributes.all(fits) {
            return Err(0);
        }
        let inside = four.map(|element| &element.inside[..]);
        lists::fits(inside, reading).map_err(|inside| 1 + inside)
    }

    /// The last style wins, a script can change all that stands before it, and of two fields with one name PHP takes
    /// the last one.
    fn last_wins(wish: &[Self], release: &[Self]) -> bool {
        let has_style = |nodes: &[Self]| nodes.iter().any(Self::has_style);
        has_style(wish)
            || has_style(release)
            || !Self::fields(wish).is_disjoint(&Self::fields(release))
    }

    /// A line beside a task can be about it.
    const HAS_NEIGHBORS: bool = true;

    fn size(&self) -> usize {
        match self {
            Self::Element(element) => 1 + element.inside.iter().map(Self::size).sum::<usize>(),
            Self::Text(_)
            | Self::Comment(_)
            | Self::Doctype(_)
            | Self::Instruction(_)
            | Self::Shared(_) => 1,
        }
    }

    fn same_until(&self, other: &Self) -> usize {
        match (self, other) {
            (Self::Element(one), Self::Element(other))
                if one.name == other.name && one.attributes == other.attributes =>
            {
                1 + is_like(&one.inside, &other.inside).err().unwrap_or(0)
            }
            _ => 0,
        }
    }
}

impl<'a> Node<'a> {
    /// A style or a script, or something with one inside.
    fn has_style(&self) -> bool {
        match self {
            Self::Element(element) => {
                let [_, name] = element.name;
                ["link", "script", "style"].contains(&name)
                    || element.inside.iter().any(Self::has_style)
            }
            Self::Text(_)
            | Self::Comment(_)
            | Self::Doctype(_)
            | Self::Instruction(_)
            | Self::Shared(_) => false,
        }
    }

    /// The names of the fields among these nodes and inside of them. A form of its own is another matter.
    fn fields(nodes: &[Self]) -> BTreeSet<&'a str> {
        let mut names = BTreeSet::new();
        for node in nodes {
            if let Self::Element(element) = node
                && element.name != [HTML, "form"]
            {
                names.extend(element.attributes.get(&["", "name"]).copied().flatten());
                names.extend(Self::fields(&element.inside));
            }
        }
        names
    }

    /// Each attribute, each word of its value, and each word of a text or a comment, until there are enough.
    fn add_words<'n>(&'n self, words: &mut Vec<(&'n str, &'n str)>) {
        match self {
            Self::Element(element) => {
                for ([_, name], value) in &element.attributes {
                    if words.len() < MAX_WORDS {
                        words.push((name, ""));
                        add_words_of(value.unwrap_or_default(), name, words);
                    }
                }
                for node in &element.inside {
                    if words.len() < MAX_WORDS {
                        node.add_words(words);
                    }
                }
            }
            Self::Text(text) => add_words_of(text, "", words),
            Self::Comment(text) => add_words_of(text, "", words),
            Self::Doctype(_) | Self::Instruction(_) | Self::Shared(_) => {}
        }
    }
}

fn add_words_of<'n>(text: &'n str, name: &'n str, words: &mut Vec<(&'n str, &'n str)>) {
    let parts = text.split(|letter: char| !letter.is_alphanumeric());
    let parts = parts.take(MAX_WORDS.saturating_sub(words.len()));
    let found = parts.filter(|word| !word.is_empty());
    words.extend(found.map(|word| (name, word)));
}

/// A part of a page that is compared on its own.
#[derive(Default, PartialEq, Eq, Hash)]
struct Part<'a> {
    nodes: Vec<Node<'a>>,
    /// How often the parser found something wrong. What it leaves out shows only here.
    left_out: usize,
}

/// A part that all pages share, or one that looks like it.
#[derive(Default, PartialEq, Eq, Hash)]
struct SharedPart<'a> {
    part: Part<'a>,
    /// The closest ID around it. It can say whose part this is, for example which task has this title.
    id: Option<&'a str>,
}

/// A page without the parts that all pages share, and these parts.
struct Parts<'a> {
    rest: Part<'a>,
    /// By the number of the selector, and by its place among all that this selector found.
    shared: BTreeMap<(usize, usize), SharedPart<'a>>,
}

/// What is wrong with the pages of a step, in each part of them. `shared` has the selectors of the parts that
/// all pages share, with their text.
pub(super) fn judge(
    five: [&(Tree, &[u8]); 5],
    shared: &[(&str, Selector)],
) -> Vec<(Found, String)> {
    let five = five.map(|(tree, body)| parts(tree, body, shared));
    let [a, _, a_plus, ..] = &five;
    let is_touched = a.rest != a_plus.rest;
    let rest = judge_part(five.each_ref().map(|page| &page.rest));
    let mut all: Vec<_> = rest.into_iter().collect();
    for (selector, (name, _)) in shared.iter().enumerate() {
        let of_it = five.each_ref().map(|page| {
            let of_it = page.shared.range((selector, 1)..(selector + 1, 1));
            of_it.map(|(_, part)| part).collect::<Vec<_>>()
        });
        for (before, found, node) in judge_shared(of_it.each_ref().map(|all| &all[..]), is_touched)
        {
            let number = if before > 0 {
                format!(" {}", before + 1)
            } else {
                String::new()
            };
            all.push((found, format!("{name}{number}, {node}")));
        }
    }
    all
}

/// The same for all that one selector found: how many come before this part, what is wrong and where.
///
/// A new release can bring such a part on one page only, for example a `header` around the title of a task. Then
/// nobody can know two things, and a person decides:
/// - Does the wish change this part? The old pages have none there. So it is like the page around it: if the wish
///   changes that one, it could change this part too.
/// - Which part is which? If one has come or gone, or several have changed, a part can have got another number. If the
///   new app has the same one more often, or if another ID stands around it, it can be another one with its number.
///   That matters if the wish changes one of them.
fn judge_shared(five: [&[&SharedPart]; 5], is_page_touched: bool) -> Vec<(usize, Found, String)> {
    let nothing = SharedPart::default();
    let [a, _, a_plus, b, _] = five;
    let [by_wish, by_release] = [a_plus, b].map(|new| {
        let changed = zip(a, new).filter(|(old, new)| old != new).count();
        a.len() != new.len() || changed > 1
    });
    let has_new_numbers = by_release && a != a_plus;
    let [in_old, in_new] = [a, b].map(|parts| {
        let mut numbers = HashMap::new();
        for part in parts {
            *numbers.entry(*part).or_insert(0) += 1;
        }
        numbers
    });
    let most = five.iter().map(|parts| parts.len()).max().unwrap_or(0);
    let judged = (0..most).filter_map(|before| {
        let parts = five.map(|parts| parts.get(before).copied().unwrap_or(&nothing));
        let [old, _, wish, new, _] = parts;
        let is_new = before >= a.len().max(a_plus.len());
        let is_another = old.id.is_some() && old.id != new.id;
        let has_copy = in_new.get(old) > in_old.get(old);
        let different = Found::Look(Look::LooksDifferent);
        match judge_part(parts.map(|shared| &shared.part)) {
            Some((Found::Fault(_), node)) if has_new_numbers || is_new && is_page_touched => {
                Some((before, different, node))
            }
            Some((found, node)) => Some((before, found, node)),
            // The wish changed the part with this number. Is it still the same one?
            None if old != wish
                && (old != new && (by_wish || by_release) || is_another || has_copy) =>
            {
                Some((before, different, "node 1".to_owned()))
            }
            None => None,
        }
    });
    judged.collect()
}

/// What is wrong with this part, and where.
fn judge_part([a, a2, a_plus, b, b_plus]: [&Part; 5]) -> Option<(Found, String)> {
    let place = |fits: Result<(), usize>| match fits {
        Err(before) => format!("node {}", before + 1),
        Ok(()) => "something that a browser leaves out".to_owned(),
    };
    let differs = |right: &Part, found: &Part| place(is_like(&right.nodes, &found.nodes));
    if a != a2 {
        return Some((Found::Look(Look::Noise), differs(a, a2)));
    }
    if a == a_plus {
        return (b != b_plus).then(|| (Found::Fault(Fault::Content), differs(b, b_plus)));
    }
    let nodes = same_difference([a, a_plus, b, b_plus].map(|part| &part.nodes[..]));
    let left_out = b_plus.left_out + a.left_out == a_plus.left_out + b.left_out;
    let is_same = nodes.is_ok() && left_out;
    (!is_same).then(|| (Found::Look(Look::LooksDifferent), place(nodes)))
}

fn parts<'a>(tree: &'a Tree, body: &[u8], selectors: &[(&str, Selector)]) -> Parts<'a> {
    let mut reader = Reader {
        selectors,
        shared: BTreeMap::new(),
        found: BTreeMap::new(),
        id: None,
    };
    let nodes = reader.inside(tree.html.tree.root(), false);
    // The parser also leaves out this mark, and doesn't count it.
    let mark = body.starts_with("\u{feff}".as_bytes());
    Parts {
        rest: Part {
            nodes,
            left_out: tree.errors + usize::from(mark),
        },
        shared: reader.shared,
    }
}

/// A node of the parser's tree. Its type has a name only in the library that scraper uses.
type Source<'a> = <ElementRef<'a> as Deref>::Target;

struct Reader<'a, 's> {
    selectors: &'s [(&'s str, Selector)],
    shared: BTreeMap<(usize, usize), SharedPart<'a>>,
    /// How many each selector has found.
    found: BTreeMap<usize, usize>,
    /// The closest ID around the place where it is.
    id: Option<&'a str>,
}

impl<'a> Reader<'a, '_> {
    /// It calls itself for each element inside. `yours_pages::tree` limits how deep that goes.
    fn inside(&mut self, around: Source<'a>, is_exact: bool) -> Vec<Node<'a>> {
        let mut nodes = Vec::new();
        for child in around.children() {
            match child.value() {
                Parsed::Text(text) if is_exact => nodes.push(Node::Text(text.to_string())),
                Parsed::Text(text) => nodes.extend(line(text, edges(child)).map(Node::Text)),
                Parsed::Comment(comment) => nodes.push(Node::Comment(comment)),
                Parsed::Doctype(doctype) => nodes.push(Node::Doctype([
                    doctype.name(),
                    doctype.public_id(),
                    doctype.system_id(),
                ])),
                Parsed::ProcessingInstruction(instruction) => {
                    nodes.push(Node::Instruction([&instruction.target, &instruction.data]));
                }
                Parsed::Element(_) => {
                    nodes
                        .extend(ElementRef::wrap(child).map(|child| self.element(child, is_exact)));
                }
                // The parser puts one of these around what stands in a `template`.
                Parsed::Fragment | Parsed::Document => nodes.extend(self.inside(child, is_exact)),
            }
        }
        nodes
    }

    fn element(&mut self, source: ElementRef<'a>, is_exact: bool) -> Node<'a> {
        let element = source.value();
        let name = [&*element.name.ns, &*element.name.local];
        let attributes = element.attrs.iter();
        let attributes =
            attributes.map(|(name, value)| ([&*name.ns, &*name.local], Some(&**value)));
        let mut attributes: BTreeMap<_, _> = attributes.collect();
        if name == [HTML, "input"] && is_form_id(&attributes) {
            attributes.insert(["", "value"], None);
        }
        let mut selectors = self.selectors.iter();
        let shared = selectors.position(|(_, selector)| selector.matches(&source));
        // It counts from the outside to the inside, in the order of the page.
        let place = shared.map(|selector| {
            let found = self.found.entry(selector).or_default();
            *found += 1;
            (selector, *found)
        });
        let [namespace, local] = name;
        let is_exact = is_exact || namespace != HTML || EXACT.contains(&local);
        let around = self.id;
        self.id = attributes.get(&["", "id"]).copied().flatten().or(around);
        let inside = self.inside(*source, is_exact);
        self.id = around;
        let node = Node::Element(Element {
            name,
            attributes,
            inside,
        });
        let Some(place) = place else {
            return node;
        };
        let part = Part {
            nodes: vec![node],
            left_out: 0,
        };
        self.shared.insert(place, SharedPart { part, id: around });
        Node::Shared(place.0)
    }
}

/// The hidden field that the router fills in. A value that is no ID counts like all others.
fn is_form_id(attributes: &BTreeMap<Name, Option<&str>>) -> bool {
    let value = |name| attributes.get(&["", name]).copied().flatten();
    value("type") == Some("hidden")
        && value("name") == Some("_form_id")
        && value("value").is_some_and(|id| FormId::new(id).is_ok())
}

/// Is there the edge of a block right before this text, and right after it?
fn edges(text: Source) -> [bool; 2] {
    let around = text.parent();
    // Between the parts of a `head` there is no line of text.
    let in_head = around.is_some_and(|around| is_one_of(around, &["head"]));
    let beside = [text.prev_sibling(), text.next_sibling()];
    beside.map(|beside| {
        in_head
            || match beside {
                Some(beside) => is_one_of(beside, &BLOCKS) && !is_out_of_line(beside),
                None => around.is_some_and(|around| is_one_of(around, &BLOCKS)),
            }
    })
}

/// HTML itself shows these at the side, on top or not at all. So the texts before and after them are one line.
fn is_out_of_line(node: Source) -> bool {
    node.value().as_element().is_some_and(|element| {
        let has = |name| element.attr(name).is_some();
        let is_at_side = element.name() == "table" && has("align");
        element.name() == "dialog" || has("hidden") || has("popover") || is_at_side
    })
}

fn is_one_of(node: Source, names: &[&str]) -> bool {
    let element = node.value().as_element();
    element.is_some_and(|element| *element.name.ns == *HTML && names.contains(&element.name()))
}

/// A text with one space for several, and none at the edge of a block. `None`: nothing is left of it.
fn line(text: &str, [starts_block, ends_block]: [bool; 2]) -> Option<String> {
    let words = text.split(SPACES).filter(|word| !word.is_empty());
    let words = words.collect::<Vec<_>>().join(" ");
    let before = !starts_block && text.starts_with(SPACES);
    let after = !ends_block && text.ends_with(SPACES);
    if words.is_empty() {
        return (before && after).then(|| " ".to_owned());
    }
    let space = |is_there| if is_there { " " } else { "" };
    Some(format!("{}{words}{}", space(before), space(after)))
}
