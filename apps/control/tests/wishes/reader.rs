//! A page as a person reads it, from top to bottom, so that a test can say what stands there without a word
//! about the markup. Each heading, text, quote, list item and field has a line of its own:
//!
//! ```text
//! # a heading            ## a smaller one       > a quote           - an item | its next part
//! ! a problem            + a line that opens    [what is in a field]        [to copy: text]
//! [Try it](https://…)    a link, and [*Try it*](https://…) the bright one
//! <Keep it>(/trial/yes; yes steps; version=steps)   a button: where it goes, its deed, its other fields
//! ```

use control::frame::FORM_ID;
use scraper::{ElementRef, Html, Node, Selector};

fn select(what: &str) -> Selector {
    Selector::parse(what).unwrap()
}

/// What stands in `<main>`.
pub fn read(body: &str) -> String {
    let page = Html::parse_document(body);
    let main = page.select(&select("main")).next();
    let main = main.unwrap_or_else(|| panic!("there is no <main> in {body:?}"));
    let mut lines = Vec::new();
    blocks(main, "", &mut lines);
    lines.join("\n")
}

fn blocks(of: ElementRef<'_>, indent: &str, lines: &mut Vec<String>) {
    for one in of.child_elements() {
        let mark = match one.value().name() {
            "form" => {
                blocks(one, indent, lines);
                continue;
            }
            "ul" | "ol" => {
                let items = one.child_elements();
                lines.extend(items.map(|item| format!("{indent}- {}", inline(item))));
                continue;
            }
            "details" => {
                let deeper = format!("{indent}  ");
                blocks(one, &deeper, lines);
                continue;
            }
            // What opens stands before what it opens.
            "summary" => {
                lines.push(format!("{}+ {}", &indent[2..], inline(one)));
                continue;
            }
            "input" => continue,
            "h1" => "# ",
            "h2" => "## ",
            "blockquote" => "> ",
            "p" if one.value().classes().any(|class| class == "problem") => "! ",
            _ => "",
        };
        lines.push(format!("{indent}{mark}{}", inline(one)));
    }
}

/// The parts of a list item are kept apart, because on the page they stand apart.
fn inline(of: ElementRef<'_>) -> String {
    let name = of.value().name();
    let is_bright = of.value().classes().any(|class| class == "main");
    let text = |of: ElementRef<'_>| {
        let words: Vec<_> = of.text().flat_map(str::split_whitespace).collect();
        let words = words.join(" ");
        if is_bright {
            format!("*{words}*")
        } else {
            words
        }
    };
    match name {
        "a" => format!("[{}]({})", text(of), of.attr("href").unwrap()),
        "button" => format!("<{}>({})", text(of), sends(of)),
        "textarea" if of.attr("readonly").is_some() => format!("[to copy: {}]", text(of)),
        "textarea" => format!("[{}]", text(of)),
        _ => {
            let parts = of.children().filter_map(|child| match child.value() {
                Node::Text(text) => {
                    let words: Vec<_> = text.split_whitespace().collect();
                    Some(words.join(" ")).filter(|words| !words.is_empty())
                }
                Node::Element(_) => {
                    let child = ElementRef::wrap(child).unwrap();
                    (child.value().name() != "input").then(|| inline(child))
                }
                Node::Document
                | Node::Fragment
                | Node::Doctype(_)
                | Node::Comment(_)
                | Node::ProcessingInstruction(_) => None,
            });
            let between = if name == "li" { " | " } else { " " };
            parts.collect::<Vec<_>>().join(between)
        }
    }
}

/// Where a button goes, the deed in its form and the other hidden fields.
fn sends(button: ElementRef<'_>) -> String {
    let form = button.ancestors().filter_map(ElementRef::wrap);
    let form = form.into_iter().find(|one| one.value().name() == "form");
    let form = form.unwrap_or_else(|| panic!("a button without a form: {}", button.html()));
    assert_eq!(form.attr("method"), Some("post"), "{}", form.html());
    let mut parts = vec![form.attr("action").unwrap().to_owned()];
    let fields = select("input");
    let fields = form.select(&fields).map(|field| {
        let of = |name| field.attr(name).unwrap_or_default().to_owned();
        (of("name"), of("value"))
    });
    let (deeds, others): (Vec<_>, Vec<_>) = fields.partition(|(name, _)| name == FORM_ID);
    parts.extend(deeds.into_iter().map(|(_, deed)| deed));
    parts.extend(others.iter().map(|(name, value)| format!("{name}={value}")));
    parts.join("; ")
}

/// What somebody hears who can't see the page: the name of each link, button and field.
pub fn names(body: &str) -> Vec<String> {
    let page = Html::parse_document(body);
    let text = |of: ElementRef<'_>| {
        let words: Vec<_> = of.text().flat_map(str::split_whitespace).collect();
        words.join(" ")
    };
    let all = select("main a, main button, main textarea");
    let names = page.select(&all).map(|one| {
        if let Some(name) = one.attr("aria-label") {
            return name.to_owned();
        }
        if one.value().name() != "textarea" {
            return text(one);
        }
        let label = format!("label[for=\"{}\"]", one.attr("id").unwrap_or_default());
        page.select(&select(&label))
            .next()
            .map(text)
            .unwrap_or_default()
    });
    names.collect()
}

/// No text from outside became markup, wherever it stands.
pub fn assert_harmless(body: &str) {
    let page = Html::parse_document(body);
    for one in page.select(&select("*")) {
        let name = one.value().name();
        let bad = [
            "script", "img", "object", "embed", "base", "iframe", "style",
        ];
        assert!(!bad.contains(&name), "<{name}> in {body}");
        for (attribute, _) in one.value().attrs() {
            assert!(!attribute.starts_with("on"), "{attribute} in {body}");
            assert!(attribute != "http-equiv", "{attribute} in {body}");
        }
    }
}

/// Every value of an attribute, and every text, as a browser has them.
pub fn everything(body: &str) -> Vec<String> {
    let page = Html::parse_document(body);
    let mut all: Vec<String> = Vec::new();
    for one in page.select(&select("*")) {
        all.extend(one.value().attrs().map(|(_, value)| value.to_owned()));
        all.extend(one.text().map(str::to_owned));
    }
    all
}
