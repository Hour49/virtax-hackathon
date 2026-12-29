//! A page in parts that can be compared with those of another page. Everything on it counts, also what nobody
//! sees. Only three things are left out: the order of attributes, spaces that mean nothing, and the value of
//! the form ID.

use super::Found;
use super::became::{MAX_WORDS, Place, WORD, Way, Word};
use super::columns::Column;
use super::lists::{
    self, Item, Looks, Order, Reading, how_often, is_like, same_difference, value_fits,
};
use super::types::{Fault, Look};
use super::unrecorded::{self, Unrecorded};
use scraper::{ElementRef, Node as Parsed, Selector};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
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

/// These only stand between two links or words. Any other sign can be a mark, such as a star.
const BETWEEN: [char; 10] = ['|', '/', '-', '–', '—', '·', ',', '.', ':', ';'];

/// No row has so many cells. So the second cell of a table that stands in the third cell of a row has a number of its own.
const CELLS: Column = 1 << 20;

/// A namespace and a name in it. An `a` in a drawing is not the `a` of a page.
pub(super) type Name<'a> = [&'a str; 2];

/// Each way in the five pages has a number: the one around an element, and the name of that element. 0 is outside of all.
type Ways<'a> = HashMap<(usize, Name<'a>), usize>;

/// It has people's words, so it can't be printed.
#[derive(PartialEq, Eq, Hash)]
pub(super) enum Node<'a> {
    Element(Element<'a>),
    Text(String),
    Comment(&'a str),
    Doctype([&'a str; 3]),
    Instruction([&'a str; 2]),
    /// A shared part stood here, which is compared on its own. It has the number of its selector.
    Shared(usize),
}

pub(super) struct Element<'a> {
    /// Of all the rest. Every list around this element asks for it, and there can be 256 of them. So it is made only once.
    hash: u64,
    /// The number of its way, from the start of the page or of a part that is compared on its own. Only rows at one place are
    /// compared, and there the names around them are the same. So for the words of a row this says as much as the way from the
    /// row on, and it is asked only once.
    way: usize,
    /// Which cell of its row it is, counted from 1. 0: it is no cell.
    cell: Column,
    /// How many nodes it is with all that is in it, and if any of them says something. Every list around it asks for these too.
    size: usize,
    says_something: bool,
    pub name: Name<'a>,
    /// `None`: it is the form ID, which is another one each time.
    pub attributes: BTreeMap<Name<'a>, Option<&'a str>>,
    pub inside: Vec<Node<'a>>,
}

impl Element<'_> {
    /// Or a script, which can change all that stands before it too.
    fn is_style(&self) -> bool {
        let [_, name] = self.name;
        ["link", "script", "style"].contains(&name)
    }
}

/// It is the same one wherever it stands: a script that the wish has put into another element is no new script.
impl PartialEq for Element<'_> {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            hash,
            way: _,
            cell: _,
            size: _,
            says_something: _,
            name,
            attributes,
            inside,
        } = self;
        *hash == other.hash
            && *name == other.name
            && *attributes == other.attributes
            && *inside == other.inside
    }
}

impl Eq for Element<'_> {}

impl Hash for Element<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

impl<'a> Item for Node<'a> {
    /// Its name and its ID. So what has an ID never becomes something else. The class app gives one to a task, a
    /// message, a person and a piece of work, but not to a class, and not to each link to one of these. A text has no name.
    type Kind = (Name<'a>, Option<&'a str>);

    fn kind(&self) -> Option<Self::Kind> {
        match self {
            Self::Element(element) => {
                let id = element.attributes.get(&["", "id"]);
                Some((element.name, id.copied().flatten()))
            }
            Self::Text(_) if self.says_something() => Some((["", ""], None)),
            Self::Text(_)
            | Self::Comment(_)
            | Self::Doctype(_)
            | Self::Instruction(_)
            | Self::Shared(_) => None,
        }
    }

    fn words(&self, looks: &Looks) -> Vec<Word<'_>> {
        let mut words = Vec::with_capacity(MAX_WORDS);
        self.add_words(0, 0, &mut words, looks);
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

    /// If one of the two is a mark and the other one a record, nobody knows: a line below the name of a task belongs to
    /// that task. So both have to be of one kind, unless one side has added neither. Two cells of a table never are: only its
    /// place says to which column a cell belongs, also if it is empty.
    ///
    /// The last style wins, a script can change all that stands before it, and of two fields with one name PHP takes the
    /// last one.
    fn order(wish: &[Self], release: &[Self]) -> Order {
        let kinds = |new: &[Self]| {
            let marks = new
                .iter()
                .filter(|node| node.is_cell() || node.can_be_a_mark());
            let names = marks.map(|node| match node {
                Self::Element(element) => Some(element.name),
                Self::Shared(_) => None,
                // All texts are of one kind.
                Self::Text(_) | Self::Comment(_) | Self::Doctype(_) | Self::Instruction(_) => {
                    Some(["", ""])
                }
            });
            names.collect::<BTreeSet<_>>()
        };
        let [of_wish, of_release] = [wish, release].map(kinds);
        let is_alone = of_wish.is_empty() || of_release.is_empty();
        let is_one_kind =
            of_wish.union(&of_release).count() == 1 && !wish.iter().any(Self::is_cell);
        if !is_alone && !is_one_kind {
            Order::Unknown
        } else if wish.iter().chain(release).any(Self::has_style)
            || !Self::fields(wish).is_disjoint(&Self::fields(release))
        {
            Order::WishLast
        } else {
            Order::Any
        }
    }

    fn says_something(&self) -> bool {
        match self {
            Self::Element(element) => element.says_something,
            Self::Text(text) => text.contains(char::is_alphanumeric),
            Self::Shared(_) => true,
            Self::Comment(_) | Self::Doctype(_) | Self::Instruction(_) => false,
        }
    }

    fn size(&self) -> usize {
        match self {
            Self::Element(element) => element.size,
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
    /// Could this be a mark or a record? Not a style or a script, an empty line, or what only stands between two others.
    /// But a star can, although it says nothing.
    fn can_be_a_mark(&self) -> bool {
        match self {
            Self::Element(element) => {
                let mut inside = element.inside.iter();
                !element.is_style()
                    && (!element.attributes.is_empty() || inside.any(Self::can_be_a_mark))
            }
            Self::Text(text) => {
                text.contains(|sign: char| !sign.is_whitespace() && !BETWEEN.contains(&sign))
            }
            Self::Shared(_) => true,
            Self::Comment(_) | Self::Doctype(_) | Self::Instruction(_) => false,
        }
    }

    fn is_cell(&self) -> bool {
        matches!(self, Self::Element(element) if element.cell > 0)
    }

    /// A style or a script, or something with one inside.
    fn has_style(&self) -> bool {
        match self {
            Self::Element(element) => {
                element.is_style() || element.inside.iter().any(Self::has_style)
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
            node.add_fields(&mut names);
        }
        names
    }

    fn add_fields(&self, names: &mut BTreeSet<&'a str>) {
        if let Self::Element(element) = self
            && element.name != [HTML, "form"]
        {
            names.extend(element.attributes.get(&["", "name"]).copied().flatten());
            for node in &element.inside {
                node.add_fields(names);
            }
        }
    }

    /// Each attribute, each word of its value, and each word of a text or a comment, until there are enough. `around` is the
    /// number of the way to this node, and `column` the one of the cells around it.
    fn add_words<'n>(
        &'n self,
        around: usize,
        column: Column,
        words: &mut Vec<Word<'n>>,
        looks: &Looks,
    ) {
        looks.update(|looks| looks + WORD);
        let way = |place, around, column| Way {
            place,
            around,
            column,
        };
        match self {
            Self::Element(element) => {
                let column = match element.cell {
                    0 => column,
                    // Of more than three tables inside each other, the outer ones don't count.
                    cell => column.wrapping_mul(CELLS).wrapping_add(cell),
                };
                for (name, value) in &element.attributes {
                    if words.len() < MAX_WORDS {
                        let way = way(Place::Attribute(*name), element.way, column);
                        let [_, name] = name;
                        let bare = [name, ""];
                        words.push(Word { way, bare });
                        add_words_of(value.unwrap_or_default(), way, words, looks);
                    }
                }
                for node in &element.inside {
                    if words.len() < MAX_WORDS {
                        node.add_words(element.way, column, words, looks);
                    }
                }
            }
            Self::Text(text) => add_words_of(text, way(Place::Text, around, column), words, looks),
            Self::Comment(text) => {
                add_words_of(text, way(Place::Comment, around, column), words, looks)
            }
            Self::Doctype(_) | Self::Instruction(_) | Self::Shared(_) => {}
        }
    }
}

/// Only its first parts are looked at, because a text can have a million signs and no word.
fn add_words_of<'n>(text: &'n str, way: Way<'n>, words: &mut Vec<Word<'n>>, looks: &Looks) {
    let (before, mut read) = (words.len(), 0);
    let parts = text.split(|letter: char| !letter.is_alphanumeric());
    let mut parts = parts.inspect(|part| read += part.len() + 1);
    let found = parts.by_ref().take(MAX_WORDS);
    let found = found.filter(|word| !word.is_empty());
    let found = found.take(MAX_WORDS.saturating_sub(before));
    let found = found.map(|word| ["", word]);
    words.extend(found.map(|bare| Word { way, bare }));
    // A word can stand behind so many signs. So this place counts as there, or another one could be taken for it.
    if before < MAX_WORDS && words.len() == before && parts.next().is_some() {
        let bare = ["", ""];
        words.push(Word { way, bare });
    }
    looks.update(|looks| looks + read);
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
    /// What each selector found, in the order of the page.
    shared: Vec<Vec<SharedPart<'a>>>,
}

/// What is wrong with the pages of a step, in each part of them. `shared` has the selectors of the parts that
/// all pages share, with their text.
///
/// A row of a list can have a `header` too. By its number alone nobody knows which row that is, and the rest of the
/// row doesn't say what its title was. So only a part that is surely the same one is cut out. All others stay in
/// their place, and what is around them has to be right together with them.
pub(super) fn judge(
    five: [&(Tree, &[u8]); 5],
    shared: &[(&str, Selector)],
) -> Vec<(Found, String)> {
    let (hashes, mut ways) = (RandomState::new(), Ways::new());
    let pages = five.map(|page| parts(page, shared, &BTreeSet::new(), &hashes, &mut ways));
    let is_unclear = |selector: &usize| !is_clear(pages.each_ref().map(|page| page.of(*selector)));
    let in_place: BTreeSet<_> = (0..shared.len()).filter(is_unclear).collect();
    let [.., in_app, in_version] = &pages;
    let new = unrecorded::judge([in_app, in_version].map(Parts::unrecorded));
    let mut all: Vec<_> = new.collect();
    if in_place.is_empty() {
        all.extend(judge_parts(&pages, shared));
        return all;
    }
    all.extend(sure_faults(&pages, shared));
    all.extend(copies(&pages, shared));
    drop(pages);
    let pages = five.map(|page| parts(page, shared, &in_place, &hashes, &mut ways));
    all.extend(judge_parts(&pages, shared));
    all
}

/// Is a part with this selector surely the same one in all worlds? There is only one, and if an ID stood around it, then
/// it is the same ID. If there was none, that says nothing, because a release can put an element around its whole page.
fn is_clear([a, _, a_plus, b, _]: [&[SharedPart]; 5]) -> bool {
    let is_same = match (a, b) {
        ([], []) => true,
        ([a], [b]) => a.id.is_none() || a.id == b.id,
        _ => false,
    };
    is_same && a_plus.len() <= 1
}

/// The rest of the page, and the one part of each selector.
fn judge_parts(pages: &[Parts; 5], selectors: &[(&str, Selector)]) -> Vec<(Found, String)> {
    let (nothing, looks) = (Part::default(), Looks::default());
    let rest = judge_part(pages.each_ref().map(|page| &page.rest), &looks);
    let shared = selectors.iter().enumerate();
    let shared = shared.filter_map(|(selector, (name, _))| {
        // If only the version has more of them, there is a mark that is too much.
        let part = pages.each_ref().map(|page| page.of(selector).first());
        let part = part.map(|one| one.map_or(&nothing, |one| &one.part));
        let (found, node) = judge_part(part, &looks)?;
        Some((found, format!("{name}, {node}")))
    });
    rest.into_iter().chain(shared).collect()
}

/// What the wish has surely left alone, and the version has changed. Each part is known by its number here, so it isn't
/// sure if the numbers can have moved, or the rows that the parts stand in.
fn sure_faults(pages: &[Parts; 5], selectors: &[(&str, Selector)]) -> Vec<(Found, String)> {
    let (nothing, looks) = (SharedPart::default(), Looks::default());
    let [a, _, a_plus, ..] = pages;
    // The same number of parts, and at most one is another one.
    let stay = |old: &[SharedPart], new: &[SharedPart]| {
        old.len() == new.len() && zip(old, new).filter(|(old, new)| old != new).count() < 2
    };
    let is_touched = a.rest != a_plus.rest || a.shared != a_plus.shared;
    let rows_stay = zip(&a.shared, &a_plus.shared).all(|(old, wish)| stay(old, wish));
    let rest = pages.each_ref().map(|page| &page.rest);
    let mut all = Vec::new();
    if a.rest == a_plus.rest && rows_stay {
        all.extend(judge_part(rest, &looks));
    }
    for (selector, (name, _)) in selectors.iter().enumerate() {
        let five = pages.each_ref().map(|page| page.of(selector));
        let [old, _, wish, new, _] = five;
        let numbers = numbers(old);
        let has_numbers = old == wish || stay(old, new);
        let most = five.map(<[_]>::len).into_iter().max().unwrap_or(0);
        for before in 0..most {
            let part = five.map(|parts| &parts.get(before).unwrap_or(&nothing).part);
            let [old, _, wish, ..] = part;
            let is_sure = !is_touched || has_numbers && numbers.get(old) == Some(&1);
            if old == wish && is_sure {
                let wrong = judge_part(part, &looks);
                all.extend(wrong.map(|(found, node)| (found, place(name, before, &node))));
            }
        }
    }
    all
}

/// The new app has a part more often that the wish changes, for example its menu once more for phones. Only its style
/// says who sees which one.
fn copies(pages: &[Parts; 5], selectors: &[(&str, Selector)]) -> Vec<(Found, String)> {
    let mut all = Vec::new();
    for (selector, (name, _)) in selectors.iter().enumerate() {
        let [a, _, a_plus, b, _] = pages.each_ref().map(|page| page.of(selector));
        let [in_old, in_new] = [a, b].map(numbers);
        for (before, old) in a.iter().enumerate() {
            let is_changed = a_plus.get(before).is_none_or(|wish| wish.part != old.part);
            if is_changed && in_new.get(&old.part) > in_old.get(&old.part) {
                let found = Found::Look(Look::LooksDifferent);
                all.push((found, place(name, before, "node 1")));
            }
        }
    }
    all
}

/// How often each of them is there, whatever ID is around it.
fn numbers<'p, 'a>(parts: &'p [SharedPart<'a>]) -> HashMap<&'p Part<'a>, usize> {
    how_often(parts.iter().map(|shared| &shared.part))
}

/// In which part, if several have its selector.
fn place(name: &str, before: usize, node: &str) -> String {
    match before {
        0 => format!("{name}, {node}"),
        _ => format!("{name} {}, {node}", before + 1),
    }
}

/// What is wrong with this part, and where.
fn judge_part([a, a2, a_plus, b, b_plus]: [&Part; 5], looks: &Looks) -> Option<(Found, String)> {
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
    let nodes = same_difference([a, a_plus, b, b_plus].map(|part| &part.nodes[..]), looks);
    let left_out = b_plus.left_out + a.left_out == a_plus.left_out + b.left_out;
    let is_same = nodes.is_ok() && left_out;
    (!is_same).then(|| (Found::Look(Look::LooksDifferent), place(nodes)))
}

/// The parts of the selectors with the numbers `in_place` stay where they are. All five pages need the same `hashes` and
/// `ways`, or equal elements would count as different ones.
fn parts<'a>(
    (tree, body): &'a (Tree, &[u8]),
    selectors: &[(&str, Selector)],
    in_place: &BTreeSet<usize>,
    hashes: &RandomState,
    ways: &mut Ways<'a>,
) -> Parts<'a> {
    let mut reader = Reader {
        selectors,
        in_place,
        hashes,
        ways,
        shared: BTreeMap::new(),
        found: BTreeMap::new(),
        id: None,
        way: 0,
    };
    let nodes = reader.inside(tree.html.tree.root(), false);
    // The parser also leaves out this mark, and doesn't count it.
    let mark = body.starts_with("\u{feff}".as_bytes());
    let mut shared: Vec<_> = selectors.iter().map(|_| Vec::new()).collect();
    for ((selector, _), part) in reader.shared {
        if let Some(of_it) = shared.get_mut(selector) {
            of_it.push(part);
        }
    }
    Parts {
        rest: Part {
            nodes,
            left_out: tree.errors + usize::from(mark),
        },
        shared,
    }
}

impl<'a> Parts<'a> {
    fn of(&self, selector: usize) -> &[SharedPart<'a>] {
        self.shared.get(selector).map_or(&[], Vec::as_slice)
    }

    fn unrecorded(&self) -> Unrecorded<'_, 'a> {
        let mut all = Unrecorded::default();
        let shared = self.shared.iter().flatten();
        let shared = shared.flat_map(|shared| &shared.part.nodes);
        for node in self.rest.nodes.iter().chain(shared) {
            all.add(node);
        }
        all
    }
}

/// A node of the parser's tree. Its type has a name only in the library that scraper uses.
type Source<'a> = <ElementRef<'a> as Deref>::Target;

struct Reader<'a, 's> {
    selectors: &'s [(&'s str, Selector)],
    in_place: &'s BTreeSet<usize>,
    hashes: &'s RandomState,
    ways: &'s mut Ways<'a>,
    shared: BTreeMap<(usize, usize), SharedPart<'a>>,
    /// How many each selector has found.
    found: BTreeMap<usize, usize>,
    /// The closest ID around the place where it is.
    id: Option<&'a str>,
    /// The way to that place.
    way: usize,
}

impl<'a> Reader<'a, '_> {
    /// It calls itself for each element inside. `yours_pages::tree` limits how deep that goes.
    fn inside(&mut self, around: Source<'a>, is_exact: bool) -> Vec<Node<'a>> {
        let (mut nodes, mut cells) = (Vec::new(), 0);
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
                    let is_cell = is_one_of(child, &["td", "th"]);
                    cells += Column::from(is_cell);
                    let cell = if is_cell { cells } else { 0 };
                    let child = ElementRef::wrap(child);
                    nodes.extend(child.map(|child| self.element(child, is_exact, cell)));
                }
                // The parser puts one of these around what stands in a `template`.
                Parsed::Fragment | Parsed::Document => nodes.extend(self.inside(child, is_exact)),
            }
        }
        nodes
    }

    fn element(&mut self, source: ElementRef<'a>, is_exact: bool, cell: Column) -> Node<'a> {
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
        let shared = shared.filter(|selector| !self.in_place.contains(selector));
        // It counts from the outside to the inside, in the order of the page.
        let place = shared.map(|selector| {
            let found = self.found.entry(selector).or_default();
            *found += 1;
            (selector, *found)
        });
        let [namespace, local] = name;
        let is_exact = is_exact || namespace != HTML || EXACT.contains(&local);
        let (around, way_around) = (self.id, self.way);
        self.id = attributes.get(&["", "id"]).copied().flatten().or(around);
        // The new app can have a part that is compared on its own inside of other elements.
        let from = if place.is_some() { 0 } else { way_around };
        let next = self.ways.len() + 1;
        let way = *self.ways.entry((from, name)).or_insert(next);
        self.way = way;
        let inside = self.inside(*source, is_exact);
        (self.id, self.way) = (around, way_around);
        let node = Node::Element(Element {
            hash: self.hashes.hash_one((name, &attributes, &inside)),
            way,
            cell,
            size: 1 + inside.iter().map(Node::size).sum::<usize>(),
            says_something: !attributes.is_empty() || inside.iter().any(Node::says_something),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An attribute itself can be the last word that counts. Then nobody reads its value any more, also if that is empty.
    #[test]
    fn a_row_has_no_more_words_than_count() {
        let names: Vec<_> = (0..=MAX_WORDS).map(|name| format!("a{name}")).collect();
        let attributes = names.iter().map(|name| (["", &**name], Some("")));
        let row = Node::Element(Element {
            hash: 0,
            way: 1,
            cell: 0,
            size: 1,
            says_something: true,
            name: [HTML, "li"],
            attributes: attributes.collect(),
            inside: vec![],
        });
        assert_eq!(row.words(&Looks::default()).len(), MAX_WORDS);
    }

    /// If one of these doesn't count, a page full of it takes minutes. Both sides change all rows, so each row is read in the
    /// old and in the new list, for the wish and for the release, in four readings: 16 times.
    #[test]
    fn all_that_takes_long_counts() {
        for (name, rows, cells, at_least) in [
            ("letters", 2, "x".repeat(10_000), 16 * 2 * 10_000),
            ("words", 2, "x ".repeat(190), 16 * 2 * 190 * WORD),
            ("nodes", 2, "<i></i>".repeat(1_000), 16 * 2 * 1_000 * WORD),
            // Each old row with each new one, and with each of the five words that they have in common.
            ("rows", 300, "a b c d e".to_owned(), 8 * 300 * 300 * 6),
            // Each old column with each new one, and with the word that they have in common. One of these counts for eight.
            ("columns", 2, "x<td>".repeat(90), 8 * 90 * 90 * 2 * 8),
        ] {
            let page = |w: &str, r: &str| {
                let row = |row: usize| format!("<tr><td>{cells}<td>{w}{row}{r}");
                format!("<table>{}</table>", (0..rows).map(row).collect::<String>())
            };
            let [w, r] = ["<b>W</b>", "<i>7a</i>"];
            let looks = looks_at([page("", ""), page(w, ""), page("", r), page(w, r)]);
            assert!(looks >= at_least, "{name}: {looks} and not {at_least}");
        }
    }

    fn looks_at(four: [String; 4]) -> usize {
        let trees = four.each_ref().map(|page| {
            let body = page.as_bytes();
            (yours_pages::tree(body).ok().unwrap(), body)
        });
        let (hashes, mut ways, looks) = (RandomState::new(), Ways::new(), Looks::default());
        let pages = trees
            .each_ref()
            .map(|page| parts(page, &[], &BTreeSet::new(), &hashes, &mut ways));
        let four = pages.each_ref().map(|page| &page.rest.nodes[..]);
        assert_eq!(same_difference(four, &looks), Ok(()));
        looks.get()
    }
}
