//! What fields hold, and what a browser sends when somebody fills in a form.

use crate::address::escape;
use crate::document::{Problem, Stop};
use crate::find::{self, Control, Found, Kind, kind, only};
use crate::page::{Element, Page};
use std::collections::BTreeMap;
use yours_core::formats::check::{FailureReason, Field, Submit, Target, WholePage};

/// The text of a target. For a field that is its value.
pub fn text<'p>(page: &'p Page, target: &Target) -> Found<&'p str> {
    let element = match target {
        Target::Label { label, within } => {
            return value(page, &find::control(page, label, within.as_ref())?);
        }
        Target::Link { link, within } => find::link(page, link, within.as_ref())?,
        Target::Heading { heading } => find::section(page, heading)?,
        Target::DataId { data_id } => find::by_id(page, data_id)?,
        Target::Page { page: WholePage } => find::main(page)?,
    };
    Ok(page.text_of(element))
}

/// Does the field hold what the check says?
pub fn holds(page: &Page, field: &Field) -> Found<bool> {
    let control = find::field(page, &field.label, field.within.as_ref(), None)?;
    if kind(control.first) == Some(Kind::Box) {
        is_on(&field.value)?;
    }
    Ok(value(page, &control)? == field.value)
}

/// `on` or nothing for a box, the text of what is chosen, or else the exact text.
fn value<'p>(page: &'p Page, control: &Control<'p>) -> Found<&'p str> {
    let field = control.first;
    let has = |name| field.attribute(name).is_some();
    match kind(field) {
        Some(Kind::Text) => Ok(field.attribute("value").unwrap_or_default()),
        Some(Kind::Area) => Ok(page.text_of(field)),
        Some(Kind::Box) => Ok(if has("checked") { "on" } else { "" }),
        Some(Kind::Radio) => {
            // The same group can go on under another legend.
            let on = radio_on(page, field).filter(|on| control.holds(on));
            Ok(on.map_or("", |on| find::label_of(page, on)))
        }
        Some(Kind::List) if !has("multiple") => {
            let chosen = chosen(page, field);
            Ok(chosen.first().map_or("", |option| page.text_of(option)))
        }
        Some(Kind::Submit) => Ok(find::caption(page, field)),
        Some(Kind::List | Kind::File | Kind::OtherButton) | None => {
            Err(FailureReason::InvalidFieldValue)
        }
    }
}

/// The value of a box in a check.
fn is_on(value: &str) -> Found<bool> {
    match value {
        "on" => Ok(true),
        "" => Ok(false),
        _ => Err(FailureReason::InvalidFieldValue),
    }
}

/// Only one radio button of a group can be on.
fn same_group(one: &Element, other: &Element) -> bool {
    kind(one) == Some(Kind::Radio)
        && (one.form, one.attribute("name")) == (other.form, other.attribute("name"))
}

/// The radio button that is on in the group of this one. Of several, a browser takes the last.
fn radio_on<'p>(page: &'p Page, radio: &Element) -> Option<&'p Element> {
    let mut elements = page.elements().iter().rev();
    elements.find(|one| same_group(one, radio) && one.attribute("checked").is_some())
}

/// The options of a list that the page chose. Of several marks the last one counts. Without a mark it is
/// the first one that can be chosen, unless the list shows several at once.
fn chosen<'p>(page: &'p Page, list: &Element) -> Vec<&'p Element> {
    let options = page.inside(list).iter();
    let mut options = options.filter(|element| element.name() == "option");
    let marked = options
        .clone()
        .filter(|o| o.attribute("selected").is_some());
    let mut marked: Vec<_> = marked.collect();
    if list.attribute("multiple").is_some() {
        return marked;
    }
    let size = list.attribute("size").and_then(|size| size.parse().ok());
    let first = options.find(|o| !o.disabled && size.unwrap_or(1) <= 1);
    marked.pop().or(first).into_iter().collect()
}

/// The one option that fits, if a person can choose it.
fn choose<'p>(fitting: impl IntoIterator<Item = &'p Element>) -> Found<&'p Element> {
    match only(fitting) {
        Ok(option) if !option.disabled => Ok(option),
        Err(FailureReason::AmbiguousTarget) => Err(FailureReason::AmbiguousTarget),
        Ok(_) | Err(_) => Err(FailureReason::InvalidFieldValue),
    }
}

/// A form with everything in it, and the address that the page gives it.
pub struct Filled<'p> {
    pub address: &'p str,
    pub body: String,
}

/// Fills in a form and presses its button. The first thing that is wrong gives the reason.
pub fn fill<'p, 'a>(page: &'p Page, submit: &'a Submit) -> Result<Filled<'p>, Stop<'a>> {
    let (form, found_by) = find::form(page, &submit.form)?;
    let mut state = State::new(page, form);
    for field in submit.fields.as_slice() {
        let within = field.within.as_ref();
        let control = find::field(page, &field.label, within, Some(form))?;
        if state.set.contains_key(&control.first.index) {
            return Err(Problem::FieldTwice(&field.label).into());
        }
        state.set(&control, &field.value)?;
    }
    let button = match (&submit.button, found_by) {
        (None, Some(button)) => button,
        (caption, _) => find::button(page, form, caption.as_ref())?,
    };
    if button.disabled {
        return Err(FailureReason::InvalidFieldValue.into());
    }
    let of_both = |on_button: &str, on_form: &str| {
        let on_button = button.attribute(on_button);
        on_button.or(form.attribute(on_form)).unwrap_or_default()
    };
    let encoding = of_both("formenctype", "enctype").to_ascii_lowercase();
    let other_encoding = ["multipart/form-data", "text/plain"].contains(&&*encoding);
    if other_encoding || !of_both("formmethod", "method").eq_ignore_ascii_case("post") {
        return Err(FailureReason::RequestFailed.into());
    }
    Ok(Filled {
        address: of_both("formaction", "action"),
        body: state.body(button),
    })
}

/// The controls of a form while it is filled in.
struct State<'s> {
    page: &'s Page,
    form: &'s Element,
    /// What the controls send that the check set. A box that is off sends nothing.
    set: BTreeMap<usize, Option<&'s str>>,
    /// The radio button that the page has on, for each name.
    radios: BTreeMap<Option<&'s str>, usize>,
}

impl<'s> State<'s> {
    fn new(page: &'s Page, form: &'s Element) -> Self {
        let mut state = Self {
            page,
            form,
            set: BTreeMap::new(),
            radios: BTreeMap::new(),
        };
        for control in state.controls() {
            if kind(control) == Some(Kind::Radio) && control.attribute("checked").is_some() {
                // Of several, a browser takes the last.
                let name = control.attribute("name");
                state.radios.insert(name, control.index);
            }
        }
        state
    }

    fn controls(&self) -> impl Iterator<Item = &'s Element> + use<'s> {
        let form = self.form.index;
        let elements = self.page.elements().iter();
        elements.filter(move |element| element.form == Some(form))
    }

    fn set(&mut self, control: &Control<'s>, value: &'s str) -> Found<()> {
        let field = control.first;
        let has = |name| field.attribute(name).is_some();
        let sent = match kind(field) {
            Some(Kind::Radio) => {
                let on = choose(find::options(self.page, control, value))?;
                for radio in self.controls().filter(|radio| same_group(radio, on)) {
                    let sent = (radio.index == on.index).then(|| of_box(radio));
                    self.set.insert(radio.index, sent);
                }
                return Ok(());
            }
            Some(Kind::Text | Kind::Area) if !field.disabled && !has("readonly") => Some(value),
            Some(Kind::Box) if !field.disabled => is_on(value)?.then(|| of_box(field)),
            Some(Kind::List) if !field.disabled && !has("multiple") => {
                let options = self.page.inside(field).iter();
                let options = options.filter(|o| o.visible && o.name() == "option");
                let option = choose(options.filter(|o| self.page.text_of(o) == value))?;
                Some(self.of_option(option))
            }
            Some(
                Kind::Text
                | Kind::Area
                | Kind::Box
                | Kind::List
                | Kind::File
                | Kind::Submit
                | Kind::OtherButton,
            )
            | None => return Err(FailureReason::InvalidFieldValue),
        };
        self.set.insert(field.index, sent);
        Ok(())
    }

    fn of_option(&self, option: &'s Element) -> &'s str {
        let value = option.attribute("value");
        value.unwrap_or_else(|| self.page.text_of(option))
    }

    /// What a browser sends, in the order of the page.
    fn body(&self, pressed: &Element) -> String {
        let mut pairs = Vec::new();
        for control in self.controls().filter(|control| !control.disabled) {
            let name = control.attribute("name").unwrap_or_default();
            if !name.is_empty() {
                for value in self.sent(control, pressed) {
                    pairs.push(format!("{}={}", encoded(name), encoded(value)));
                }
            }
        }
        pairs.join("&")
    }

    /// The values that one control sends.
    fn sent(&self, control: &'s Element, pressed: &Element) -> Vec<&'s str> {
        if let Some(sent) = self.set.get(&control.index) {
            return sent.iter().copied().collect();
        }
        let value = control.attribute("value").unwrap_or_default();
        match kind(control) {
            Some(Kind::Text) => vec![value],
            Some(Kind::Area) => vec![self.page.text_of(control)],
            Some(Kind::Box) if control.attribute("checked").is_some() => vec![of_box(control)],
            Some(Kind::Radio) => {
                let on = self.radios.get(&control.attribute("name")) == Some(&control.index);
                on.then(|| of_box(control)).into_iter().collect()
            }
            Some(Kind::List) => {
                let options = chosen(self.page, control).into_iter();
                let options = options.filter(|option| !option.disabled);
                options.map(|option| self.of_option(option)).collect()
            }
            Some(Kind::Submit) if control.index == pressed.index => vec![value],
            // A browser sends the name of an empty file field, too. We don't, as there are no uploads.
            Some(Kind::Box | Kind::File | Kind::Submit | Kind::OtherButton) | None => vec![],
        }
    }
}

/// What a box or a radio button sends if it is on.
fn of_box(element: &Element) -> &str {
    element.attribute("value").unwrap_or("on")
}

/// As a form writes it: line breaks as CRLF, and a space as a plus.
fn encoded(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    escape(&text.replace('\n', "\r\n"), "*-._ ").replace(' ', "+")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, from_value, json};

    fn page(main: &str) -> Page {
        let html = format!("<!doctype html><main>{main}</main>");
        crate::page::read(html.as_bytes()).ok().unwrap()
    }

    /// What is sent when these fields are set and "Go" is pressed, or why nothing is sent.
    fn sent(fields: &str, set: Value) -> String {
        let page = page(&format!(
            "<form method=\"post\">{fields}<button>Go</button></form>"
        ));
        let submit = json!({"form": {"label": "Go"}, "fields": set});
        let submit: Submit = from_value(submit).unwrap();
        match fill(&page, &submit) {
            Ok(filled) => filled.body,
            Err(Stop::Failed(reason)) => format!("{reason:?}"),
            Err(Stop::BadCheck(problem)) => problem.to_string(),
            Err(Stop::Visit(error)) => error.to_string(),
        }
    }

    /// The bodies come from Chromium 147: a script gave it these forms and asked what it would send.
    #[test]
    fn rare_controls_are_sent_like_a_browser() {
        for (fields, body) in [
            (
                "<div hidden><textarea name=\"t\">\n two  words</textarea>\
                 <select name=\"l\"><option>Fern  leaf</option></select></div>",
                "t=+two++words&l=Fern+leaf",
            ),
            (
                "<input type=\"radio\" name=\"r\" value=\"1\" checked>\
                 <input type=\"radio\" name=\"r\" value=\"2\" checked>",
                "r=2",
            ),
            (
                "<input type=\"radio\" name=\"r\" value=\"1\" checked>\
                 <input type=\"radio\" name=\"r\" value=\"2\" checked disabled>",
                "",
            ),
            // Only the first legend of a closed fieldset stays open.
            (
                "<fieldset disabled><legend><input name=\"first\" value=\"1\"></legend>\
                 <legend><input name=\"second\" value=\"1\"></legend>\
                 <input name=\"out\" value=\"1\">\
                 <fieldset><legend><input name=\"inner\" value=\"1\"></legend></fieldset></fieldset>",
                "first=1",
            ),
            (
                "<input name=\"a\" value=\"1\" form=\"gone\"> <input name=\"b\" value=\"1\" form=\"p\">\
                 <p id=\"p\"></p> <input name=\"c\" value=\"1\">",
                "c=1",
            ),
            (
                "<select name=\"s\" size=\"3\"><option>x</option></select>\
                 <select name=\"one\" size=\"1\"><option>x</option></select>",
                "one=x",
            ),
            (
                "<select name=\"o\"><optgroup disabled><option selected>x</option></optgroup>\
                 <option>y</option></select>",
                "",
            ),
            ("<input type=\"CHECKBOX\" name=\"c\" checked>", "c=on"),
            (
                "<input type=\"image\" name=\"i\"> <input type=\"reset\" name=\"r\" value=\"1\">\
                 <input type=\"button\" name=\"b\" value=\"1\">",
                "",
            ),
            (
                "<input type=\"hidden\" name=\"h\" value=\"a&#13;b&#13;&#10;c&#10;d\">",
                "h=a%0D%0Ab%0D%0Ac%0D%0Ad",
            ),
        ] {
            assert_eq!(sent(fields, json!([])), body, "{fields}");
        }
    }

    /// For a browser this is one group, and only the last button is on.
    const TWO_LEGENDS: &str = r#"<fieldset><legend>Plant</legend>
<input type="radio" name="x" value="f" id="f" checked> <label for="f">Fern</label></fieldset>
<fieldset><legend>Colour</legend>
<label><input type="radio" name="x" value="r" checked> Red</label></fieldset>"#;

    #[test]
    fn a_group_can_go_on_under_another_legend() {
        let page = page(TWO_LEGENDS);
        let holds = |label: &str, value: &str| {
            let field = json!({"label": label, "value": value});
            holds(&page, &from_value(field).unwrap()) == Ok(true)
        };
        assert!(holds("Colour", "Red") && holds("Plant", ""));
        let fern = json!({"label": "Plant", "value": "Fern"});
        let red = json!({"label": "Colour", "value": "Red"});
        assert_eq!(sent(TWO_LEGENDS, json!([])), "x=r");
        assert_eq!(sent(TWO_LEGENDS, json!([fern])), "x=f");
        let twice = "the field \"Colour\" is set twice.";
        assert_eq!(sent(TWO_LEGENDS, json!([fern, red])), twice);
    }

    /// A page can show a hint that way. It is there, and nobody can choose it.
    #[test]
    fn a_hidden_option_is_shown_and_not_chosen() {
        let list = "<label>Class <select><option hidden>Choose</option></select></label>";
        let hint = json!({"label": "Class", "value": "Choose"});
        let field = from_value(hint.clone()).unwrap();
        assert_eq!(holds(&page(list), &field), Ok(true));
        assert_eq!(sent(list, json!([hint])), "InvalidFieldValue");
    }

    /// `disabled` on a fieldset closes the list, and its options stay as they are.
    #[test]
    fn a_closed_list_still_shows_its_option() {
        let list = "<fieldset disabled><label>Class <select name=\"c\"><option>7a</option></select>\
                    </label></fieldset>";
        let class = json!({"label": "Class", "value": "7a"});
        let field = from_value(class.clone()).unwrap();
        assert_eq!(holds(&page(list), &field), Ok(true));
        assert_eq!(sent(list, json!([class])), "InvalidFieldValue");
    }
}
