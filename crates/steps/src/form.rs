//! What fields hold, and what a browser sends when somebody fills in a form.

use crate::address::escape;
use crate::cleaned::cleaned;
use crate::find::{self, Control, Found, Kind, kind, only};
use std::borrow::Cow;
use std::collections::BTreeMap;
use yours_core::formats::Label;
use yours_core::formats::check::{FailureReason, Field, Submit, Target, WholePage};
use yours_pages::{Element, Page};

/// The text of a target. For a field that is its value.
pub fn text<'p>(page: &'p Page, target: &Target) -> Found<Cow<'p, str>> {
    let element = match target {
        Target::Label { label, within } => {
            return value(page, &find::control(page, label, within.as_ref())?);
        }
        Target::Link { link, within } => find::link(page, link, within.as_ref())?,
        Target::Heading { heading } => find::section(page, heading)?,
        Target::DataId { data_id } => find::by_id(page, data_id)?,
        Target::Page { page: WholePage } => find::main(page)?,
    };
    Ok(page.text_of(element).into())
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
fn value<'p>(page: &'p Page, control: &Control<'p>) -> Found<Cow<'p, str>> {
    let field = control.first;
    let has = |name| field.attribute(name).is_some();
    let value = match kind(field) {
        Some(Kind::Text) => return Ok(written(field)),
        Some(Kind::Area) => page.text_of(field),
        Some(Kind::Box) => {
            if has("checked") {
                "on"
            } else {
                ""
            }
        }
        Some(Kind::Radio) => {
            // The same group can go on under another legend.
            let on = radio_on(page, field).filter(|on| control.holds(on));
            on.map_or("", |on| find::label_of(page, on))
        }
        Some(Kind::List) if !has("multiple") => {
            let chosen = chosen(page, field);
            chosen.first().map_or("", |option| page.text_of(option))
        }
        Some(Kind::Submit) => find::caption(page, field),
        Some(Kind::List | Kind::File | Kind::OtherButton) | None => {
            return Err(FailureReason::InvalidFieldValue);
        }
    };
    Ok(value.into())
}

/// What the page writes into an `input` with a text.
fn written(field: &Element) -> Cow<'_, str> {
    cleaned(field, field.attribute("value").unwrap_or_default())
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

/// Nothing may be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotFilled<'a> {
    /// The page doesn't have what the step needs.
    Failed(FailureReason),
    /// The step sets this field twice, under the same name. That is wrong on every page.
    FieldTwice(&'a Label),
}

impl From<FailureReason> for NotFilled<'_> {
    fn from(reason: FailureReason) -> Self {
        Self::Failed(reason)
    }
}

/// Fills in a form and presses its button. The first thing that is wrong gives the reason. `chosen` gets the
/// fields that take no text, such as lists and boxes, as far as the page shows them.
pub fn fill<'p, 'a>(
    page: &'p Page,
    submit: &'a Submit,
    chosen: &mut Vec<&'a Field>,
) -> Result<Filled<'p>, NotFilled<'a>> {
    let (form, found_by) = find::form(page, &submit.form)?;
    let mut state = State::new(page, form);
    for field in submit.fields.as_slice() {
        let within = field.within.as_ref();
        let control = find::field(page, &field.label, within, Some(form))?;
        if !matches!(kind(control.first), Some(Kind::Text | Kind::Area)) {
            chosen.push(field);
        }
        if let Some((label, _)) = state.set.get(&control.first.index) {
            // Two names for one thing come from the page, and one name twice from the check.
            return Err(if *label == &field.label {
                NotFilled::FieldTwice(&field.label)
            } else {
                FailureReason::AmbiguousTarget.into()
            });
        }
        state.set(&control, field)?;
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
    /// The controls that the check set: the label that it used, and what they send. A box that is off
    /// sends nothing.
    set: BTreeMap<usize, (&'s Label, Option<Cow<'s, str>>)>,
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

    fn set(&mut self, control: &Control<'s>, asked: &'s Field) -> Found<()> {
        let (label, value) = (&asked.label, &*asked.value);
        let field = control.first;
        let has = |name| field.attribute(name).is_some();
        let sent = match kind(field) {
            Some(Kind::Radio) => {
                let on = choose(find::options(self.page, control, value))?;
                for radio in self.controls().filter(|radio| same_group(radio, on)) {
                    let sent = (radio.index == on.index).then(|| of_box(radio).into());
                    self.set.insert(radio.index, (label, sent));
                }
                return Ok(());
            }
            Some(Kind::Text) if !field.disabled && !has("readonly") => {
                let kept = cleaned(field, value);
                if kept.is_empty() && !value.is_empty() {
                    return Err(FailureReason::InvalidFieldValue);
                }
                Some(kept)
            }
            Some(Kind::Area) if !field.disabled && !has("readonly") => Some(value.into()),
            Some(Kind::Box) if !field.disabled => is_on(value)?.then(|| of_box(field).into()),
            Some(Kind::List) if !field.disabled && !has("multiple") => {
                let options = self.page.inside(field).iter();
                let options = options.filter(|o| o.visible && o.name() == "option");
                let option = choose(options.filter(|o| self.page.text_of(o) == value))?;
                Some(self.of_option(option).into())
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
        self.set.insert(field.index, (label, sent));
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
                    pairs.push(format!("{}={}", encoded(name), encoded(&value)));
                }
            }
        }
        pairs.join("&")
    }

    /// The values that one control sends.
    fn sent(&self, control: &'s Element, pressed: &Element) -> Vec<Cow<'s, str>> {
        if let Some((_, sent)) = self.set.get(&control.index) {
            return sent.iter().cloned().collect();
        }
        match kind(control) {
            Some(Kind::Text) => vec![written(control)],
            Some(Kind::Area) => vec![self.page.text_of(control).into()],
            Some(Kind::Box) if control.attribute("checked").is_some() => {
                vec![of_box(control).into()]
            }
            Some(Kind::Radio) => {
                let on = self.radios.get(&control.attribute("name")) == Some(&control.index);
                on.then(|| of_box(control).into()).into_iter().collect()
            }
            Some(Kind::List) => {
                let options = chosen(self.page, control).into_iter();
                let options = options.filter(|option| !option.disabled);
                options
                    .map(|option| self.of_option(option).into())
                    .collect()
            }
            Some(Kind::Submit) if control.index == pressed.index => {
                vec![control.attribute("value").unwrap_or_default().into()]
            }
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
        yours_pages::read(html.as_bytes()).ok().unwrap()
    }

    /// What is sent when these fields are set and "Go" is pressed, or why nothing is sent.
    fn sent(fields: &str, set: Value) -> String {
        let page = page(&format!(
            "<form method=\"post\">{fields}<button>Go</button></form>"
        ));
        let submit = json!({"form": {"label": "Go"}, "fields": set});
        let submit: Submit = from_value(submit).unwrap();
        match fill(&page, &submit, &mut Vec::new()) {
            Ok(filled) => filled.body,
            Err(NotFilled::Failed(reason)) => format!("{reason:?}"),
            Err(why @ NotFilled::FieldTwice(_)) => format!("{why:?}"),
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

    /// The kind of an `input`, what the page writes into it, and what Chromium 147 shows and sends.
    const CLEANED: &str = "
date           | 2026-12-24                | 2026-12-24
date           | 2024-02-29                | 2024-02-29
date           | 2000-02-29                | 2000-02-29
date           | 12026-01-01               | 12026-01-01
date           | 2026-12-24T16:00          |
date           | 2026-2-3                  |
date           | 2023-02-29                |
date           | 2100-02-29                |
date           | 2026-04-31                |
date           | 0000-01-01                |
date           | 226-01-01                 |
date           | 2026-13-01                |
date           | 2026-12-00                |
date           | +2026-12-24               |
date           | 24.12.2026                |
DATE           | 2026-2-3                  |
month          | 2026-12                   | 2026-12
month          | 2026-13                   |
month          | 2026-12-01                |
week           | 2026-W53                  | 2026-W53
week           | 2004-W53                  | 2004-W53
week           | 2020-W53                  | 2020-W53
week           | 2027-W53                  |
week           | 2021-W53                  |
week           | 2026-W00                  |
week           | 2026-W1                   |
week           | 2026-w01                  |
time           | 16:00                     | 16:00
time           | 16:00:00                  | 16:00:00
time           | 23:59:59.123              | 23:59:59.123
time           | 16:00:00.1234             |
time           | 16:00:00.                 |
time           | 24:00                     |
time           | 23:60                     |
time           | 23:59:60                  |
time           | 4:00                      |
time           | 16:00Z                    |
datetime-local | 2026-12-24T16:00          | 2026-12-24T16:00
datetime-local | 2026-12-24T16:00:01       | 2026-12-24T16:00:01
datetime-local | 2026-12-24 16:00          | 2026-12-24T16:00
datetime-local | 2026-12-24T16:00:00       | 2026-12-24T16:00
datetime-local | 2026-12-24T16:00:00.000   | 2026-12-24T16:00
datetime-local | 2026-12-24T16:00:10.500   | 2026-12-24T16:00:10.5
datetime-local | 2026-12-24T16:00:00Z      |
datetime-local | 2026-12-24T16:00+01:00    |
datetime-local | 2026-12-24                |
datetime-local | 2026-02-30T16:00          |
number         | 3                         | 3
number         | -.5                       | -.5
number         | 1.5e3                     | 1.5e3
number         | +3                        |
number         | 3.                        |
number         | 3,5                       |
number         | 0x10                      |
number         | 1e400                     |
number         | inf                       |
text           | 2026-2-3                  | 2026-2-3
text           | a&#10;b&#13;&#10;c        | abc
unknown        | a&#10;b                   | ab
hidden         | a&#10;b                   | a%0D%0Ab
";

    #[test]
    fn a_browser_keeps_only_what_fits_the_field() {
        for row in CLEANED.lines().filter(|row| !row.is_empty()) {
            let cells: Vec<_> = row.split('|').map(str::trim).collect();
            let [kind, written, kept] = cells.try_into().unwrap();
            let field = format!("<input type=\"{kind}\" name=\"v\" value=\"{written}\">");
            let body = format!("v={}", kept.replace(':', "%3A"));
            assert_eq!(sent(&field, json!([])), body, "{row}");
            if kind != "hidden" {
                let main = format!("<label>Field {field}</label>");
                let shown = from_value(json!({"label": "Field", "value": kept})).unwrap();
                assert_eq!(holds(&page(&main), &shown), Ok(true), "{row}");
            }
        }
    }

    /// Nobody can type these, so nothing was saved.
    #[test]
    fn a_check_can_type_only_what_the_field_keeps() {
        let set = |kind: &str, value: &str| {
            let field = format!("<label>Field <input type=\"{kind}\" name=\"v\"></label>");
            sent(&field, json!([{"label": "Field", "value": value}]))
        };
        let utc = "2026-12-24T16:00:00Z";
        assert_eq!(set("datetime-local", utc), "InvalidFieldValue");
        assert_eq!(set("number", "many"), "InvalidFieldValue");
        assert_eq!(set("date", "2026-12-24"), "v=2026-12-24");
        assert_eq!(set("date", ""), "v=");
        assert_eq!(set("text", "one\ntwo"), "v=onetwo");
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
        assert_eq!(sent(TWO_LEGENDS, json!([fern, red])), "AmbiguousTarget");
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

    /// Chromium 147 shows nothing else of a list. An option can stand deeper in it.
    #[test]
    fn a_person_sees_only_the_options_of_a_list() {
        let list = "<label>Class <select name=\"c\"><a href=\"/a\">Open</a>\
                    <div><option>7a</option><option>7b</option></div></select></label>";
        let link = from_value(json!({"link": "Open"})).unwrap();
        assert_eq!(text(&page(list), &link), Err(FailureReason::NotFound));
        let class = json!({"label": "Class", "value": "7b"});
        assert_eq!(sent(list, json!([class])), "c=7b");
    }

    /// Both labels belong to the first button, so the one that is on has no text.
    #[test]
    fn a_repeated_id_names_the_first_radio_button() {
        let group = "<fieldset><legend>Colour</legend>\
                     <label for=\"c\">Red</label> <input type=\"radio\" name=\"x\" value=\"r\" id=\"c\">\
                     <label for=\"c\">Green</label> <input type=\"radio\" name=\"x\" value=\"g\" id=\"c\" checked>\
                     </fieldset>";
        let nothing = from_value(json!({"label": "Colour", "value": ""})).unwrap();
        assert_eq!(holds(&page(group), &nothing), Ok(true));
        let green = json!({"label": "Colour", "value": "Green"});
        assert_eq!(sent(group, json!([green])), "x=r");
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
