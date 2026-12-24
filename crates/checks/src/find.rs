//! What the names in a check mean on a page. There must be exactly one thing that fits.

use crate::page::{Element, Page};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::check::{FailureReason, FormTarget, LinkTarget, Place, WholePage, Within};
use yours_core::formats::{DataId, Label};

pub type Found<T> = Result<T, FailureReason>;

/// It never takes the first of several.
pub fn only<T>(fitting: impl IntoIterator<Item = T>) -> Found<T> {
    let mut fitting = fitting.into_iter();
    match (fitting.next(), fitting.next()) {
        (Some(one), None) => Ok(one),
        (None, _) => Err(FailureReason::NotFound),
        (Some(_), Some(_)) => Err(FailureReason::AmbiguousTarget),
    }
}

/// What an element is in a form.
#[derive(PartialEq, Eq)]
pub enum Kind {
    /// An `input` with a text, also a hidden one.
    Text,
    Area,
    Box,
    Radio,
    List,
    File,
    Submit,
    /// It sends nothing.
    OtherButton,
}

pub fn kind(element: &Element) -> Option<Kind> {
    let kind = element.attribute("type").unwrap_or_default();
    match (element.name(), &*kind.to_ascii_lowercase()) {
        ("textarea", _) => Some(Kind::Area),
        ("select", _) => Some(Kind::List),
        ("button", "button" | "reset") => Some(Kind::OtherButton),
        ("button", _) | ("input", "submit") => Some(Kind::Submit),
        ("input", "button" | "reset" | "image") => Some(Kind::OtherButton),
        ("input", "checkbox") => Some(Kind::Box),
        ("input", "radio") => Some(Kind::Radio),
        ("input", "file") => Some(Kind::File),
        ("input", _) => Some(Kind::Text),
        _ => None,
    }
}

/// What a label or a caption means: one element, or the radio buttons of a group.
pub struct Control<'p> {
    pub first: &'p Element,
    /// The other radio buttons, in the order of the page.
    pub others: Vec<&'p Element>,
}

impl<'p> Control<'p> {
    fn new(first: &'p Element) -> Self {
        let others = Vec::new();
        Self { first, others }
    }

    pub fn holds(&self, element: &Element) -> bool {
        let others = &self.others;
        self.first.index == element.index
            || others
                .binary_search_by_key(&element.index, |one| one.index)
                .is_ok()
    }
}

pub fn main(page: &Page) -> Found<&Element> {
    only(page.visible().filter(|element| element.name() == "main"))
}

/// The `section` or `main` that starts with this heading.
pub fn section<'p>(page: &'p Page, heading: &Label) -> Found<&'p Element> {
    let is_heading =
        |child: &&Element| matches!(child.name(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
    only(page.visible().filter(|place| {
        let first = page.children(place).find(is_heading);
        matches!(place.name(), "section" | "main")
            && first.is_some_and(|first| page.text_of(first) == heading.as_str())
    }))
}

pub fn by_id<'p>(page: &'p Page, id: &DataId) -> Found<&'p Element> {
    let has = |element: &&Element| element.attribute("id") == Some(id.as_str());
    only(page.visible().filter(has))
}

/// The element itself, or else the only one inside it.
fn at_or_in<'p>(page: &'p Page, place: &'p Element, name: &str) -> Found<&'p Element> {
    if place.name() == name {
        return Ok(place);
    }
    let inside = page.inside(place).iter();
    only(inside.filter(|element| element.visible && element.name() == name))
}

/// The place that a target is limited to.
fn place<'p>(page: &'p Page, within: Option<&Within>) -> Found<Option<&'p Element>> {
    match within {
        None => Ok(None),
        Some(Within::DataId(id)) => by_id(page, id).map(Some),
        Some(Within::Item(words)) => only(innermost(page, words.as_str())).map(Some),
    }
}

fn is_item(page: &Page, element: &Element) -> bool {
    element.name() == "li"
        || element.name() == "tr" && page.children(element).any(|cell| cell.name() == "td")
}

/// The items with these words, without those that have such an item inside. It searches the text of the
/// page only once, however many items lie inside each other.
fn innermost<'p>(page: &'p Page, words: &str) -> Vec<&'p Element> {
    let mut places = Vec::new();
    let mut from = 0;
    while let Some(next) = page.text().get(from..).and_then(|rest| rest.find(words)) {
        places.push(from + next);
        // The next place can overlap this one.
        from += next + words.chars().next().map_or(1, char::len_utf8);
    }
    let has_words = |item: &Element| {
        let next = places.partition_point(|place| *place < item.text.start);
        let next = places.get(next);
        next.is_some_and(|place| place + words.len() <= item.text.end)
    };
    let mut found: Vec<&Element> = Vec::new();
    for item in page.visible().filter(|element| is_item(page, element)) {
        if has_words(item) {
            found.pop_if(|outer| outer.holds(item));
            found.push(item);
        }
    }
    found
}

/// The rows and list items in a place, in order, without those inside another one.
pub fn items<'p>(page: &'p Page, place: &Place) -> Found<Vec<&'p Element>> {
    let place = match place {
        Place::Heading(heading) => section(page, heading)?,
        Place::DataId(id) => by_id(page, id)?,
        Place::Page(WholePage) => main(page)?,
    };
    let mut items: Vec<&Element> = Vec::new();
    for element in page.inside(place) {
        let inside = items.last().is_some_and(|item| item.holds(element));
        if !inside && element.visible && is_item(page, element) {
            items.push(element);
        }
    }
    Ok(items)
}

pub fn link<'p>(page: &'p Page, text: &Label, within: Option<&Within>) -> Found<&'p Element> {
    let place = place(page, within)?;
    only(page.visible().filter(|link| {
        link.name() == "a"
            && page.text_of(link) == text.as_str()
            && place.is_none_or(|place| place.holds(link))
    }))
}

/// The address of a link.
pub fn address<'p>(page: &'p Page, target: &LinkTarget) -> Found<&'p str> {
    let link = match target {
        LinkTarget::Link { link: text, within } => link(page, text, within.as_ref())?,
        LinkTarget::DataId { data_id } => at_or_in(page, by_id(page, data_id)?, "a")?,
    };
    link.attribute("href").ok_or(FailureReason::NotFound)
}

/// The elements with a label of this text. Its `for` means the first element with that ID, whatever it is.
/// A label without `for` is around them.
fn labelled<'p>(page: &'p Page, text: &str) -> impl Iterator<Item = &'p Element> {
    let is_label =
        move |element: &&Element| element.name() == "label" && page.label_text_of(element) == text;
    let labels = page.visible().filter(is_label);
    let mut ids: BTreeSet<&str> = labels.filter_map(|label| label.attribute("for")).collect();
    // Up to this place everything is inside of such a label.
    let mut end = 0;
    page.elements().iter().filter(move |element| {
        let is_first = element.attribute("id").is_some_and(|id| ids.remove(id));
        if is_label(element) && element.attribute("for").is_none() {
            end = end.max(element.end);
        }
        element.visible && (element.index < end || is_first)
    })
}

/// The text of the label of a control.
pub fn label_of<'p>(page: &'p Page, control: &Element) -> &'p str {
    let own = control.attribute("id");
    let mut before = page.elements().iter().take(control.index);
    // The first one with an ID gets all of its labels.
    let own = own.filter(|_| before.all(|element| element.attribute("id") != own));
    let is_its = |label: &&Element| {
        label.name() == "label"
            && match label.attribute("for") {
                Some(id) => own == Some(id),
                None => label.holds(control),
            }
    };
    let label = page.visible().find(is_its);
    label.map_or("", |label| page.label_text_of(label))
}

/// The radio buttons of a group with a label of this text.
pub fn options<'p>(
    page: &'p Page,
    group: &Control,
    text: &str,
) -> impl Iterator<Item = &'p Element> {
    labelled(page, text).filter(|element| group.holds(element))
}

/// The fields with this label, and the groups of radio buttons with this legend. With a form, only
/// those of this form.
fn fields<'p>(
    page: &'p Page,
    label: &Label,
    place: Option<&Element>,
    form: Option<&Element>,
) -> Vec<Control<'p>> {
    let fits = |element: &&Element| {
        place.is_none_or(|place| place.holds(element))
            && form.is_none_or(|form| element.form == Some(form.index))
    };
    let is_field = |element: &&Element| match kind(element) {
        Some(Kind::Text | Kind::Area | Kind::Box | Kind::List | Kind::File) => true,
        Some(Kind::Radio | Kind::Submit | Kind::OtherButton) | None => false,
    };
    let is_radio = |element: &&Element| {
        let legend = page.legend_of(element);
        legend.is_some_and(|legend| page.label_text_of(legend) == label.as_str())
            && kind(element) == Some(Kind::Radio)
    };
    let fields = labelled(page, label.as_str()).filter(is_field).filter(fits);
    let mut groups = BTreeMap::new();
    for radio in page.visible().filter(is_radio).filter(fits) {
        groups
            .entry((radio.form, radio.attribute("name")))
            .and_modify(|group: &mut Control| group.others.push(radio))
            .or_insert_with(|| Control::new(radio));
    }
    fields
        .map(Control::new)
        .chain(groups.into_values())
        .collect()
}

/// A field or a group of radio buttons. A button with the same name doesn't count.
pub fn field<'p>(
    page: &'p Page,
    label: &Label,
    within: Option<&Within>,
    form: Option<&Element>,
) -> Found<Control<'p>> {
    let place = place(page, within)?;
    only(fields(page, label, place, form))
}

/// What stands on a button.
pub fn caption<'p>(page: &'p Page, button: &'p Element) -> &'p str {
    if button.name() == "input" {
        button.attribute("value").unwrap_or_default()
    } else {
        page.text_of(button)
    }
}

fn buttons(page: &Page) -> impl Iterator<Item = &Element> {
    let elements = page.visible();
    elements.filter(|element| kind(element) == Some(Kind::Submit))
}

/// The button of a form: with this caption, or else the only one.
pub fn button<'p>(page: &'p Page, form: &Element, text: Option<&Label>) -> Found<&'p Element> {
    only(buttons(page).filter(|button| {
        button.form == Some(form.index)
            && text.is_none_or(|text| caption(page, button) == text.as_str())
    }))
}

/// Anything that a label names: a field, a group of radio buttons or a button.
pub fn control<'p>(page: &'p Page, label: &Label, within: Option<&Within>) -> Found<Control<'p>> {
    let place = place(page, within)?;
    let buttons = buttons(page).filter(|button| {
        caption(page, button) == label.as_str() && place.is_none_or(|place| place.holds(button))
    });
    let fields = fields(page, label, place, None);
    only(fields.into_iter().chain(buttons.map(Control::new)))
}

/// A form, and the button if one found it.
pub fn form<'p>(page: &'p Page, target: &FormTarget) -> Found<(&'p Element, Option<&'p Element>)> {
    let place = match target {
        FormTarget::Heading { heading } => section(page, heading)?,
        FormTarget::DataId { data_id } => by_id(page, data_id)?,
        FormTarget::Label { label, within } => {
            let part = control(page, label, within.as_ref())?.first;
            let form = page.form_of(part).ok_or(FailureReason::NotFound)?;
            let is_button = kind(part) == Some(Kind::Submit);
            return Ok((form, is_button.then_some(part)));
        }
    };
    Ok((at_or_in(page, place, "form")?, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    fn page(main: &str) -> Page {
        let html = format!("<!doctype html><main>{main}</main>");
        crate::page::read(html.as_bytes()).ok().unwrap()
    }

    #[test]
    fn places_of_the_same_words_can_overlap() {
        // The first place starts before the item and ends in it. The second one is inside.
        let page = page("<p>Ana</p><ul><li>Ana Ana</li><li>Ana</li></ul>");
        let found = innermost(&page, "Ana Ana");
        let texts = found.iter().map(|item| page.text_of(item));
        assert_eq!(texts.collect::<Vec<_>>(), ["Ana Ana"]);
    }

    #[test]
    fn a_form_is_found_by_any_of_its_labels() {
        let page = page(
            "<form id=\"f\"><fieldset><legend>Colour</legend>\
             <label><input type=\"radio\" name=\"c\"> Red</label></fieldset>\
             <label>Search <input></label> <button>Search</button> <button>Save</button></form>",
        );
        let by = |label: &str| {
            let target: FormTarget = from_value(json!({"label": label})).unwrap();
            let (form, button) = form(&page, &target)?;
            Ok((form.attribute("id"), button.is_some()))
        };
        assert_eq!(by("Colour"), Ok((Some("f"), false)));
        assert_eq!(by("Save"), Ok((Some("f"), true)));
        // The field and the button are both named so.
        assert_eq!(by("Search"), Err(FailureReason::AmbiguousTarget));
    }

    /// Asked of Chromium 147. With the same ID in each row, every label ticks the box of the first row.
    #[test]
    fn a_label_means_the_first_element_with_its_id() {
        let find = |main: &str, item: &str| {
            let within = from_value(json!({"item": item})).unwrap();
            let label = from_value(json!("Done")).unwrap();
            let page = page(main);
            let field = field(&page, &label, Some(&within), None)?.first;
            Ok(field.attribute("name").unwrap_or_default().to_owned())
        };
        let row = |text: &str, name: &str| {
            format!(
                "<li>{text} <label for=\"d\">Done</label> <input id=\"d\" name=\"{name}\"></li>"
            )
        };
        let rows = row("Plant", "first") + &row("Map", "second");
        assert_eq!(find(&rows, "Plant"), Ok("first".to_owned()));
        assert_eq!(find(&rows, "Map"), Err(FailureReason::NotFound));
        for first in [
            "<p id=\"d\"></p>",
            "<input type=\"hidden\" id=\"d\">",
            "<input id=\"d\" hidden>",
            "<svg><input id=\"d\"></svg>",
        ] {
            let rows = first.to_owned() + &row("Plant", "second");
            let found = find(&rows, "Plant");
            assert_eq!(found, Err(FailureReason::NotFound), "{first}");
        }
    }

    /// A browser neither fills in nor sends them.
    #[test]
    fn a_form_in_a_drawing_is_none() {
        let form = "<form method=\"post\"><label>Day <input></label> <button>Save</button></form>";
        let by = |main: &str, target: serde_json::Value| {
            let page = page(&format!("<section><h2>Plan</h2>{main}</section>"));
            let (form, _) = super::form(&page, &from_value(target).unwrap())?;
            Ok(form.attribute("id").map(str::to_owned))
        };
        let real = form.replace("<form", "<form id=\"real\"");
        for target in [
            json!({"heading": "Plan"}),
            json!({"label": "Day"}),
            json!({"label": "Save"}),
        ] {
            let drawn = by(&format!("<svg>{form}</svg>"), target.clone());
            assert_eq!(drawn, Err(FailureReason::NotFound), "{target}");
            let both = by(&format!("<svg>{form}</svg>{real}"), target.clone());
            assert_eq!(both, Ok(Some("real".to_owned())), "{target}");
        }
        // A link in a drawing leads somewhere.
        let page = page("<svg><a href=\"/a\"><text>Open</text></a></svg>");
        let link: LinkTarget = from_value(json!({"link": "Open"})).unwrap();
        assert_eq!(address(&page, &link), Ok("/a"));
    }
}
