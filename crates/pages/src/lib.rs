//! Reads a page that nobody trusts: its elements in document order, and the text that a person sees.
//! It stops as soon as a page costs too much. Nothing here knows about checks.

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, Tag, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use html5ever::tree_builder::{
    ElementFlags, NodeOrText, QuirksMode, TreeBuilder, TreeBuilderOpts, TreeSink,
};
use html5ever::{Attribute, LocalName, QualName, TokenizerResult, ns};
use scraper::{ElementRef, Html, HtmlTreeSink};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::iter::{from_fn, successors};
use std::ops::Range;

pub mod point;

/// The largest page. The longest list of messages has to fit (spec 02, "Long lists"): 400 KiB of text, in which each
/// `"` needs six bytes (`&quot;`), 1 KiB of markup for each of the 1,000 messages, and 100 KiB for the rest of the page.
const MAX_BYTES: usize = (6 * 400 + 1_000 + 100) * 1024;
/// Elements, attributes and comments together. Whatever costs the parser more than others counts more.
const MAX_PARTS: usize = 100_000;
/// Elements inside each other.
const MAX_DEPTH: usize = 256;
/// Source that adds nothing to the page, such as one huge tag.
const MAX_IDLE: usize = 64 * 1024;
/// Different names of over 7 bytes. The parser keeps those in a table with short lists, and a page can
/// choose names that all end up in the same list.
const MAX_NAMES: usize = 500;
/// The parser gets this much at once, and then we count. A few bytes can make it copy every open
/// element, so a piece is small.
const PIECE: usize = 256;

/// The parser compares each new one of these with all open ones of its name, attribute by attribute.
const COMPARED: [&str; 14] = [
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u",
];

/// The contract's list of elements inside a line of text. All others separate words.
const IN_A_LINE: [&str; 25] = [
    "a", "abbr", "b", "bdi", "bdo", "cite", "code", "data", "dfn", "em", "i", "kbd", "mark", "q",
    "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr",
];

/// No browser shows what stands in these.
const UNSEEN: [&str; 16] = [
    "audio", "canvas", "datalist", "head", "iframe", "meter", "noembed", "noframes", "noscript",
    "progress", "rp", "script", "style", "template", "title", "video",
];
/// The same for these, but only in an SVG.
const UNSEEN_IN_SVG: [&str; 2] = ["desc", "metadata"];

/// The page is over one of the limits.
pub struct TooMuch;

/// Only `read` makes one with something in it, so no page gets around the limits.
#[derive(Default)]
pub struct Page {
    elements: Vec<Element>,
    seen: String,
    /// The text of what nobody sees, and what stands in fields. Forms send some of it.
    unseen: String,
    /// What a person sees outside of fields and buttons.
    labels: String,
}

pub struct Element {
    /// Its name in HTML. What belongs to an SVG has none, except for a link and a `style`.
    name: LocalName,
    attributes: Vec<(LocalName, String)>,
    /// Its place in the page, and the first place after everything inside it.
    pub index: usize,
    pub end: usize,
    /// A person sees it, as far as HTML decides that. Styles don't count.
    pub visible: bool,
    /// By itself, or by a `fieldset` or `optgroup` around it.
    pub disabled: bool,
    /// The place of the form that it belongs to.
    pub form: Option<usize>,
    fieldset: Option<usize>,
    legend: Option<usize>,
    /// Its text is on the page: a person sees it, and it is not the value of a field.
    shown: bool,
    /// Where its text stands in `Page::text`, if it is shown.
    pub text: Range<usize>,
    label: Range<usize>,
}

impl Element {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        let (_, value) = attributes.find(|(found, _)| **found == *name)?;
        Some(value)
    }

    /// Is the other one inside it, or the same?
    pub fn holds(&self, other: &Self) -> bool {
        (self.index..self.end).contains(&other.index)
    }
}

impl Page {
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    pub fn visible(&self) -> impl Iterator<Item = &Element> {
        self.elements.iter().filter(|element| element.visible)
    }

    /// Everything inside this element, at any depth.
    pub fn inside(&self, element: &Element) -> &[Element] {
        let inside = element.index + 1..element.end;
        self.elements.get(inside).unwrap_or_default()
    }

    /// The visible elements directly inside this one.
    pub fn children(&self, element: &Element) -> impl Iterator<Item = &Element> {
        let first = self.inside(element).first();
        let next = move |child: &&Element| self.elements.get(child.end);
        successors(first, next)
            .take_while(|child| element.holds(child))
            .filter(|child| child.visible)
    }

    /// All that a person sees, without what stands in text fields and lists. That is their value.
    pub fn text(&self) -> &str {
        &self.seen
    }

    pub fn text_of(&self, element: &Element) -> &str {
        let text = if element.shown {
            &self.seen
        } else {
            &self.unseen
        };
        text.get(element.text.clone()).unwrap_or_default()
    }

    /// Its text without what stands in fields and buttons.
    pub fn label_text_of(&self, element: &Element) -> &str {
        self.labels.get(element.label.clone()).unwrap_or_default()
    }

    pub fn form_of(&self, control: &Element) -> Option<&Element> {
        self.elements.get(control.form?)
    }

    /// The `legend` of the nearest `fieldset`.
    pub fn legend_of(&self, control: &Element) -> Option<&Element> {
        let legend = self.elements.get(control.fieldset?)?.legend?;
        self.elements.get(legend).filter(|legend| legend.visible)
    }
}

pub fn read(html: &[u8]) -> Result<Page, TooMuch> {
    let parsed = parse(html)?;
    collect(&parsed.tree.finish(), &parsed.forms.into_inner())
}

/// All that the parser made of a page, for whoever compares two of them.
pub struct Tree {
    /// With the doctype, the comments and the contents of templates. At most `MAX_DEPTH` elements lie
    /// inside each other.
    pub html: Html,
    /// How often the parser found something wrong with a tag. What it leaves out shows only here, such as
    /// the second attribute of one name, or a form in a form.
    pub errors: usize,
}

/// It has the limits of `read`.
pub fn tree(html: &[u8]) -> Result<Tree, TooMuch> {
    let parsed = parse(html)?;
    // The end of a page can bring elements, too.
    if parsed.too_much() {
        return Err(TooMuch);
    }
    let errors = parsed.errors.get();
    let html = parsed.tree.finish();
    Ok(Tree { html, errors })
}

/// `forms` has the form of each control that the parser gave to one.
fn collect(html: &Html, forms: &HashMap<NodeId, NodeId>) -> Result<Page, TooMuch> {
    let mut reader = Reader {
        forms,
        by_node: HashMap::new(),
        page: Page::default(),
        seen: Words::default(),
        unseen: Words::default(),
        labels: Words::default(),
    };
    for element in html.tree.root().children().filter_map(ElementRef::wrap) {
        reader.element(element, Around::default())?;
    }
    Ok(reader.finish())
}

fn parse(html: &[u8]) -> Result<Counted, TooMuch> {
    if html.len() > MAX_BYTES {
        return Err(TooMuch);
    }
    // The parser would drop this mark at the start of every piece, and not only at the start.
    let html = html.strip_prefix("\u{feff}".as_bytes()).unwrap_or(html);
    let html = String::from_utf8_lossy(html);
    let options = TokenizerOpts {
        discard_bom: false,
        ..TokenizerOpts::default()
    };
    let tree = TreeBuilder::new(Counted::new(), TreeBuilderOpts::default());
    let parser = Tokenizer::new(Tags(tree), options);
    let input = BufferQueue::default();
    let mut idle = 0;
    for piece in pieces(&html) {
        input.push_back(StrTendril::from(piece));
        // It also stops after each script. We run none.
        while !matches!(parser.feed(&input), TokenizerResult::Done) {}
        let counted = &parser.sink.0.sink;
        idle = if counted.grew.take() {
            0
        } else {
            idle + piece.len()
        };
        if idle > MAX_IDLE || counted.too_much() {
            return Err(TooMuch);
        }
    }
    parser.end();
    Ok(parser.sink.0.sink)
}

/// It never cuts a character.
fn pieces(mut text: &str) -> impl Iterator<Item = &str> {
    from_fn(move || {
        let (piece, rest) = text.split_at_checked(text.floor_char_boundary(PIECE))?;
        text = rest;
        Some(piece).filter(|piece| !piece.is_empty())
    })
}

type NodeId = <HtmlTreeSink as TreeSink>::Handle;

/// Counts every tag before the parser uses it. An end tag can have attributes too, and some tags add
/// nothing to the page.
struct Tags(TreeBuilder<NodeId, Counted>);

impl TokenSink for Tags {
    type Handle = NodeId;

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<NodeId> {
        let counted = &self.0.sink;
        if let Token::TagToken(tag) = &token {
            counted.count_tag(tag);
        }
        let is_text = matches!(token, Token::CharacterTokens(_));
        let errors = counted.errors.get();
        let result = self.0.process_token(token, line);
        // It says what is wrong with a text once for each part, and the parts come from our pieces.
        if is_text {
            counted.errors.set(errors);
        }
        result
    }

    fn end(&self) {
        self.0.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        let tree = &self.0;
        tree.adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// scraper's tree, which counts what the parser does to it.
struct Counted {
    tree: HtmlTreeSink,
    /// The form of each control. In `<tr><form><td>` only the parser knows it.
    forms: RefCell<HashMap<NodeId, NodeId>>,
    names: RefCell<HashSet<LocalName>>,
    parts: Cell<usize>,
    too_deep: Cell<bool>,
    grew: Cell<bool>,
    errors: Cell<usize>,
}

impl Counted {
    fn new() -> Self {
        Self {
            tree: HtmlTreeSink::new(Html::new_document()),
            forms: RefCell::default(),
            names: RefCell::default(),
            parts: Cell::default(),
            too_deep: Cell::default(),
            grew: Cell::default(),
            errors: Cell::default(),
        }
    }

    fn too_much(&self) -> bool {
        self.parts.get() > MAX_PARTS || self.too_deep.get() || self.names.borrow().len() > MAX_NAMES
    }

    fn count(&self, parts: usize) {
        self.parts.set(self.parts.get().saturating_add(parts));
    }

    /// The parser looks up each name, and it compares each attribute with all others of its tag.
    fn count_tag(&self, tag: &Tag) {
        let names = tag.attrs.iter().map(|attribute| &attribute.name.local);
        let long = names.chain([&tag.name]).filter(|name| name.len() > 7);
        self.names.borrow_mut().extend(long.cloned());
        self.count(tag.attrs.len() * (tag.attrs.len() / 1000));
    }

    /// 64 bytes of an attribute count as one more, because the parser copies some elements.
    fn count_attributes(&self, attributes: &[Attribute], each: usize) {
        for attribute in attributes {
            self.count(each + (attribute.name.local.len() + attribute.value.len()) / 64);
        }
    }

    /// Something new comes into this node, or beside it.
    fn grow(&self, place: &NodeId, new: &NodeOrText<NodeId>) {
        self.grew.set(true);
        let NodeOrText::AppendNode(new) = new else {
            return;
        };
        let html = self.tree.0.borrow();
        let new = html.tree.get(*new).and_then(|new| new.value().as_element());
        let compared = new.filter(|new| COMPARED.contains(&new.name()));
        let (mut depth, mut compares) = (0, 0);
        let around = successors(html.tree.get(*place), |node| node.parent());
        for node in around.take(MAX_DEPTH + 1) {
            depth += 1;
            if let (Some(new), Some(open)) = (compared, node.value().as_element())
                && new.name == open.name
            {
                compares += 1 + open.attrs.len();
            }
        }
        self.count(compares / 16);
        if depth > MAX_DEPTH {
            self.too_deep.set(true);
        }
    }
}

/// Calls that go to scraper's tree as they are.
macro_rules! pass_on {
    ($($name:ident($($argument:ident: $kind:ty),*) $(-> $answer:ty)?;)*) => {$(
        fn $name(&self, $($argument: $kind),*) $(-> $answer)? {
            self.tree.$name($($argument),*)
        }
    )*};
}

impl TreeSink for Counted {
    type Handle = NodeId;
    type Output = Self;
    type ElemName<'a> = <HtmlTreeSink as TreeSink>::ElemName<'a>;

    pass_on! {
        get_document() -> NodeId;
        append_doctype_to_document(name: StrTendril, public: StrTendril, system: StrTendril);
        get_template_contents(template: &NodeId) -> NodeId;
        same_node(one: &NodeId, other: &NodeId) -> bool;
        set_quirks_mode(mode: QuirksMode);
        remove_from_parent(node: &NodeId);
        reparent_children(from: &NodeId, to: &NodeId);
    }

    fn finish(self) -> Self {
        self
    }

    /// Seven bytes are enough for one, and it takes as much memory as an element.
    fn create_comment(&self, text: StrTendril) -> NodeId {
        self.count(1);
        self.tree.create_comment(text)
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> NodeId {
        self.count(1);
        self.tree.create_pi(target, data)
    }

    fn parse_error(&self, _: Cow<'static, str>) {
        self.errors.set(self.errors.get() + 1);
    }

    fn elem_name<'a>(&'a self, element: &'a NodeId) -> Self::ElemName<'a> {
        self.tree.elem_name(element)
    }

    fn create_element(
        &self,
        name: QualName,
        attributes: Vec<Attribute>,
        flags: ElementFlags,
    ) -> NodeId {
        self.count(1);
        self.count_attributes(&attributes, 1);
        self.tree.create_element(name, attributes, flags)
    }

    /// For a second `<html>` or `<body>`. Each attribute moves all others of the element.
    fn add_attrs_if_missing(&self, element: &NodeId, attributes: Vec<Attribute>) {
        self.count_attributes(&attributes, 100);
        if !self.too_much() {
            self.tree.add_attrs_if_missing(element, attributes);
        }
    }

    fn append(&self, parent: &NodeId, new: NodeOrText<NodeId>) {
        self.grow(parent, &new);
        self.tree.append(parent, new);
    }

    fn append_before_sibling(&self, sibling: &NodeId, new: NodeOrText<NodeId>) {
        self.grow(sibling, &new);
        self.tree.append_before_sibling(sibling, new);
    }

    fn append_based_on_parent_node(
        &self,
        table: &NodeId,
        before: &NodeId,
        new: NodeOrText<NodeId>,
    ) {
        self.grow(table, &new);
        self.tree.append_based_on_parent_node(table, before, new);
    }

    fn associate_with_form(&self, control: &NodeId, form: &NodeId, _: (&NodeId, Option<&NodeId>)) {
        self.forms.borrow_mut().insert(*control, *form);
    }
}

/// Text as a person reads it: white space and the edges of elements become one space, and none stands
/// at the ends.
#[derive(Default)]
struct Words {
    text: String,
    /// The next word needs a space before it.
    gap: bool,
}

impl Words {
    fn add(&mut self, text: &str, exact: bool) {
        if exact {
            return self.word(text);
        }
        for (number, word) in text.split(|c: char| c.is_ascii_whitespace()).enumerate() {
            self.gap |= number > 0;
            self.word(word);
        }
    }

    fn word(&mut self, word: &str) {
        if word.is_empty() {
            return;
        }
        if self.gap && !self.text.is_empty() {
            self.text.push(' ');
        }
        self.gap = false;
        self.text.push_str(word);
    }

    /// What came since then, without the space before it.
    fn since(&self, start: usize) -> Range<usize> {
        let new = self.text.get(start..).unwrap_or_default();
        let space = start > 0 && new.starts_with(' ');
        start + usize::from(space)..self.text.len()
    }
}

/// What an element gets from the ones around it.
#[derive(Clone, Copy)]
struct Around {
    depth: usize,
    visible: bool,
    /// White space stays as it is.
    exact: bool,
    /// Inside of a field or a button.
    in_control: bool,
    /// Inside of a text field or a list. Text is a value there.
    in_field: bool,
    disabled: bool,
    /// The same outside of the nearest `fieldset`. It holds in its `legend`, too.
    disabled_outside: bool,
    parent: Option<usize>,
    form: Option<usize>,
    fieldset: Option<usize>,
}

impl Default for Around {
    fn default() -> Self {
        Self {
            depth: 0,
            visible: true,
            exact: false,
            in_control: false,
            in_field: false,
            disabled: false,
            disabled_outside: false,
            parent: None,
            form: None,
            fieldset: None,
        }
    }
}

/// Goes through the parser's tree once.
struct Reader<'a> {
    forms: &'a HashMap<NodeId, NodeId>,
    /// The places of the forms, and of the controls that the parser gave to one.
    by_node: HashMap<NodeId, usize>,
    page: Page,
    seen: Words,
    unseen: Words,
    labels: Words,
}

impl Reader<'_> {
    /// It calls itself for each element inside, and `MAX_DEPTH` ends that.
    fn element(&mut self, node: ElementRef<'_>, around: Around) -> Result<(), TooMuch> {
        if around.depth == MAX_DEPTH {
            return Err(TooMuch);
        }
        let mut element = self.start(node, around);
        let inner = self.inner(&element, around);
        // Of all that can stand in a list, a person sees only the options.
        element.visible &= !around.in_field || matches!(element.name(), "option" | "optgroup");
        element.shown = element.visible && !inner.in_field;
        let (index, shown) = (element.index, element.shown);
        self.page.elements.push(element);
        if node.value().name() == "form" || self.forms.contains_key(&node.id()) {
            self.by_node.insert(node.id(), index);
        }
        let separates = !IN_A_LINE.contains(&node.value().name());
        self.separate(separates);
        let start = self.words(shown).text.len();
        let label = self.labels.text.len();
        for child in node.children() {
            if let Some(text) = child.value().as_text() {
                self.words(shown).add(text, inner.exact);
                if shown && !inner.in_control {
                    self.labels.add(text, inner.exact);
                }
            } else if let Some(child) = ElementRef::wrap(child) {
                self.element(child, inner)?;
            }
        }
        self.separate(separates);
        let text = self.words(shown).since(start);
        let label = self.labels.since(label);
        let end = self.page.elements.len();
        if let Some(element) = self.page.elements.get_mut(index) {
            (element.end, element.text, element.label) = (end, text, label);
        }
        Ok(())
    }

    fn start(&self, node: ElementRef<'_>, around: Around) -> Element {
        let element = node.value();
        let attributes = element.attrs.iter();
        let index = self.page.elements.len();
        let in_html = element.name.ns == ns!(html);
        let unseen =
            UNSEEN.contains(&element.name()) || !in_html && UNSEEN_IN_SVG.contains(&element.name());
        let mut element = Element {
            name: if in_html || matches!(element.name(), "a" | "style") {
                element.name.local.clone()
            } else {
                LocalName::default()
            },
            attributes: attributes
                .map(|(name, value)| (name.local.clone(), value.to_string()))
                .collect(),
            index,
            end: index + 1,
            visible: around.visible,
            disabled: around.disabled,
            form: around.form,
            fieldset: around.fieldset,
            legend: None,
            shown: false,
            text: 0..0,
            label: 0..0,
        };
        let has = |name| element.attribute(name).is_some();
        let kind = element.attribute("type").unwrap_or_default();
        let dialog = element.name() == "dialog";
        let hidden = unseen
            || has("hidden")
            || dialog && !has("open")
            || !dialog && has("popover")
            || element.name() == "input" && kind.eq_ignore_ascii_case("hidden");
        let disabled = has("disabled");
        element.visible &= !hidden;
        element.disabled |= disabled;
        element
    }

    fn inner(&mut self, element: &Element, around: Around) -> Around {
        let place = Some(element.index);
        let mut inner = Around {
            depth: around.depth + 1,
            visible: element.visible,
            parent: place,
            ..around
        };
        match element.name() {
            // In a style file, the end of a line means something else than a space.
            "pre" | "style" => inner.exact = true,
            "textarea" => (inner.exact, inner.in_control, inner.in_field) = (true, true, true),
            "button" => inner.in_control = true,
            "select" => {
                (inner.in_control, inner.in_field) = (true, true);
                // Its options can be chosen or not by themselves.
                inner.disabled = false;
            }
            "optgroup" => inner.disabled = element.disabled,
            "form" => inner.form = place,
            "fieldset" => {
                inner.fieldset = place;
                inner.disabled_outside = around.disabled;
                inner.disabled = element.disabled;
            }
            "legend" if around.parent == around.fieldset => {
                let fieldset = around
                    .fieldset
                    .and_then(|at| self.page.elements.get_mut(at));
                if let Some(fieldset) = fieldset.filter(|fieldset| fieldset.legend.is_none()) {
                    fieldset.legend = place;
                    inner.disabled = around.disabled_outside;
                }
            }
            _ => {}
        }
        inner
    }

    fn words(&mut self, shown: bool) -> &mut Words {
        if shown {
            &mut self.seen
        } else {
            &mut self.unseen
        }
    }

    fn separate(&mut self, separates: bool) {
        for words in [&mut self.seen, &mut self.unseen, &mut self.labels] {
            words.gap |= separates;
        }
    }

    /// Only now every form is known: one that a control names can stand after it.
    fn finish(mut self) -> Page {
        let mut ids = HashMap::new();
        for element in &self.page.elements {
            if let Some(id) = element.attribute("id") {
                ids.entry(id).or_insert(element);
            }
        }
        let by_parser = self.forms.iter().filter_map(|(control, form)| {
            let form = self.by_node.get(form)?;
            Some((*self.by_node.get(control)?, Some(*form)))
        });
        // A `form` attribute goes before what the parser says.
        let by_name = self.page.elements.iter().filter_map(|control| {
            let form = ids.get(control.attribute("form")?);
            let form = form.filter(|form| form.name() == "form");
            Some((control.index, form.map(|form| form.index)))
        });
        for (control, form) in by_parser.chain(by_name).collect::<Vec<_>>() {
            if let Some(control) = self.page.elements.get_mut(control) {
                control.form = form;
            }
        }
        self.page.seen = self.seen.text;
        self.page.unseen = self.unseen.text;
        self.page.labels = self.labels.text;
        self.page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_read(html: &str) -> bool {
        read(html.as_bytes()).is_ok()
    }

    /// The parser would work on some of these for seconds, and they keep every limit but one.
    #[test]
    fn work_that_the_page_does_not_show_counts() {
        let many =
            |count: usize, unit: fn(usize) -> String| (0..count).map(unit).collect::<String>();
        let open = |count| many(count, |n| format!("<b a{n}>")) + &"<b></b>".repeat(20_000);
        let names = |count| many(count, |n| format!("<p a-name-{n}>"));
        let one_tag = |count| format!("<p {}>", many(count, |n| format!("a{n} ")));
        let again = |count| "<body>".to_owned() + &many(count, |n| format!("<html a{n}>x"));
        let at_the_end = |count| many(count, |n| format!("</p a-name-{n}>x"));
        let ends = |count| many(count, |n| format!("</a-name-{n}>x"));
        let left_out = |count| "<body>".to_owned() + &many(count, |n| format!("<td a-name-{n}>x"));
        let one_end = |count| format!("</p {}>", many(count, |n| format!("a{n:x} ")));
        for (name, fine, too_much) in [
            (
                "every <b> is compared with all open ones",
                open(20),
                open(200),
            ),
            ("new names have to be looked up", names(400), names(600)),
            (
                "attributes of one tag are compared",
                one_tag(2_000),
                one_tag(10_000),
            ),
            (
                "a second <html> is sorted into the first",
                again(900),
                again(1_100),
            ),
            // The parser reads these tags like all others, and then leaves out all or a part of them.
            ("names in end tags", at_the_end(400), at_the_end(600)),
            ("names of end tags", ends(400), ends(600)),
            (
                "names in a cell without a table",
                left_out(400),
                left_out(600),
            ),
            ("attributes of one end tag", one_end(2_000), one_end(10_500)),
        ] {
            assert!(is_read(&fine), "{name}");
            assert!(!is_read(&too_much), "{name}");
        }
    }

    /// While the parser works, a limit saves time. Then it saves us from calling ourselves too often. Each
    /// has to hold without the other.
    #[test]
    fn the_depth_is_limited_twice() {
        for (depth, fine) in [(MAX_DEPTH, true), (MAX_DEPTH + 1, false)] {
            // `html` and `body` are around them.
            let html = "<div>".repeat(depth - 2);
            assert_eq!(parse(html.as_bytes()).is_ok(), fine, "{depth}");
            let html = Html::parse_document(&html);
            assert_eq!(collect(&html, &HashMap::new()).is_ok(), fine, "{depth}");
        }
    }

    /// Asked of Chromium 147, as what follows.
    #[test]
    fn what_no_browser_shows_is_no_text() {
        let text = |main: &str| {
            let page = read(format!("<main>{main}</main>").as_bytes());
            page.ok().unwrap().text().to_owned()
        };
        for element in [
            "title", "canvas", "video", "audio", "progress", "meter", "noframes", "noembed", "rp",
        ] {
            let main = format!("<{element}>Ana</{element}>");
            assert_eq!(text(&main), "", "{main}");
        }
        for element in ["title", "desc", "metadata"] {
            let link = format!("<a href=\"/a\"><svg><{element}>Ana</{element}></svg> Open</a>");
            assert_eq!(text(&link), "Open", "{link}");
        }
        for (main, seen) in [
            ("<p popover>Ana</p>", false),
            ("<p popover=\"manual\"><b>Ana</b></p>", false),
            ("<dialog popover>Ana</dialog>", false),
            ("<dialog open popover>Ana</dialog>", true),
            // Only a drawing has these two.
            ("<desc>Ana</desc>", true),
            ("<metadata>Ana</metadata>", true),
            ("<svg><text>Ana</text></svg>", true),
        ] {
            assert_eq!(text(main) == "Ana", seen, "{main}");
        }
    }

    fn tree_of(html: &str) -> Tree {
        tree(html.as_bytes()).ok().unwrap()
    }

    #[test]
    fn a_tree_has_what_no_person_sees() {
        let page = "<!doctype html><!--a--><template><b title=\"b\">c</b></template><p>d";
        assert_eq!(
            tree_of(page).html.html(),
            "<!DOCTYPE html><!--a--><html><head><template><b title=\"b\">c</b></template></head>\
             <body><p>d</p></body></html>"
        );
    }

    /// The tree is the same with and without it, so only the number tells.
    #[test]
    fn what_the_parser_leaves_out_is_counted() {
        for (page, more) in [
            (
                "<!doctype html><p a>x</p>",
                "<!doctype html><p a a=\"b\">x</p>",
            ),
            ("<!doctype html><p>x</p>", "<!doctype html><p>x</p a>"),
            ("<!doctype html><p>x</p>", "<!doctype html><p>x<td a></p>"),
            (
                "<!doctype html><form></form>",
                "<!doctype html><form><form a></form>",
            ),
        ] {
            let (page, more) = (tree_of(page), tree_of(more));
            assert_eq!(page.html, more.html);
            assert_eq!((page.errors, more.errors), (0, 1));
        }
    }

    /// The parser complains about a text once for each part that it gets. This one has no place in a
    /// table, and we cut it into two or three.
    #[test]
    fn the_number_of_errors_does_not_depend_on_our_pieces() {
        let text = "a".repeat(PIECE + 100);
        let errors = |before| {
            let before = " ".repeat(before);
            tree_of(&format!("<!--{before}--><table><b>{text}")).errors
        };
        assert!((1..PIECE).all(|before| errors(before) == errors(0)));
    }

    /// Only the end of this page shows that a text stands in its table. The parser puts it in front of
    /// the table, and opens every `<b>` again for it.
    #[test]
    fn a_tree_keeps_its_depth_to_the_end() {
        let many: String = (0..240).map(|n| format!("<b a{n}>")).collect();
        let page = format!("<p>{many}</p>{}<table>", "<div>".repeat(240));
        assert!(tree(page.as_bytes()).is_ok());
        assert!(tree((page + "x").as_bytes()).is_err());
    }

    #[test]
    fn a_mark_between_two_pieces_stays() {
        let mark = "\u{feff}";
        let first = format!("<p>{}", "a".repeat(PIECE - 3));
        let page = read(format!("{mark}{first}{mark}b").as_bytes())
            .ok()
            .unwrap();
        assert_eq!(page.text(), format!("{}{mark}b", "a".repeat(PIECE - 3)));
    }
}
