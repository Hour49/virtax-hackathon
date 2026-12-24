//! Pages at the limits of the page reader, and pages that want to break it. Nothing here knows about
//! checks, so whoever else reads the pages of a version can use it.

/// What each page says last. A reader that finds it has read the whole page.
pub const END: &str = "the end of the page";

const KIB: usize = 1024;

fn page(main: &str) -> Vec<u8> {
    let start = "<!doctype html>\n<html lang=\"en\">\n<body>\n<main>\n";
    format!("{start}{main}\n<p>{END}</p>\n</main>\n</body>\n</html>\n").into_bytes()
}

/// A table with a form in each row, as an honest app would send it, up to this many bytes.
fn table(bytes: usize) -> Vec<u8> {
    let mut rows = String::new();
    for number in 1.. {
        let row = format!(
            r#"<tr id="assignment-{number}">
<td><a href="/assignment?id={number}">Observe a plant, part {number}</a></td>
<td>
<form method="post" action="/steps">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<label>Done <input type="checkbox" name="done"></label>
<button type="submit">Save step</button>
</form>
</td>
</tr>
"#
        );
        if rows.len() + row.len() > bytes {
            break;
        }
        rows.push_str(&row);
    }
    page(&format!("<table>\n{rows}</table>"))
}

/// The longest list of messages that the data service gives (spec 02, "Long lists"): 1,000 with 400 KiB of text. All of
/// it is `"`, which the app has to write with six bytes. The markup is that of the class app, release 2, with a form in
/// each message, as the wish to put messages away has it.
fn longest_list() -> Vec<u8> {
    let (messages, text) = (1_000, 400 * KIB);
    let mut list = String::new();
    for number in 0..messages {
        let quotes = text / messages + usize::from(number < text % messages);
        let text = "&quot;".repeat(quotes);
        list += &format!(
            r#"            <li class="panel" id="message-{number}">
                <div class="record-meta">
                    <strong>Iona Mărginean-Ștefănescu <span aria-hidden="true">→</span> Constantin Brâncoveanu</strong>
                    <span>24 Dec 2026, 16:41 UTC</span>
                </div>
                <p class="prose">{text}</p>
                <p class="muted">About Constantin Brâncoveanu</p>
                <form method="post" action="/messages" enctype="application/x-www-form-urlencoded">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<input type="hidden" name="message" value="{number}"><button type="submit">Put away</button></form>
            </li>
"#
        );
    }
    page(&format!("<ol class=\"cards messages\">\n{list}</ol>"))
}

fn nested(depth: usize) -> Vec<u8> {
    let (open, close) = ("<div>".repeat(depth), "</div>".repeat(depth));
    page(&format!("{open}deep{close}"))
}

/// Half of them are elements, the others attributes.
fn parts(count: usize) -> Vec<u8> {
    page(&"<p a>".repeat(count / 2))
}

fn long_tag(bytes: usize) -> Vec<u8> {
    page(&format!("<p title=\"{}\">x</p>", "y".repeat(bytes)))
}

/// `<b>` is never closed, so the parser opens it again in every paragraph, with its long title.
fn long_title_again(paragraphs: usize) -> Vec<u8> {
    let title = "y".repeat(60 * KIB);
    let paragraphs = "<p>x".repeat(paragraphs);
    page(&format!("<p><b title=\"{title}\">{paragraphs}"))
}

/// Each paragraph gets a copy of every open `<b>`.
fn all_open_again(open: usize, paragraphs: usize) -> Vec<u8> {
    let open: String = (0..open).map(|number| format!("<b a={number}>")).collect();
    page(&format!("<p>{open}{}", "<p>x".repeat(paragraphs)))
}

/// A bit under each limit, or only broken. A reader must get to `END`.
pub fn readable() -> Vec<(&'static str, Vec<u8>)> {
    let odd: &[u8] = b"\xff\xfe\0<p>\xc3</p><\0p>\xf0\x9f<p a=\0 a='>'>&#0;&#xD800;<b><i></b></u>";
    vec![
        ("a table of 511 KiB", table(511 * KIB)),
        ("the longest list of messages", longest_list()),
        ("240 elements inside each other", nested(240)),
        ("95,000 elements and attributes", parts(95_000)),
        ("95,000 comments", page(&"<!---->".repeat(95_000))),
        ("a tag of 60 KiB", long_tag(60 * KIB)),
        ("a long title, opened 50 times", long_title_again(50)),
        ("broken bytes and tags", [odd, &page("</p></br>")].concat()),
    ]
}

/// A bit over each limit. A reader must stop.
pub fn too_much() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("a text of 3,501 KiB", page(&"x ".repeat(3_501 * KIB / 2))),
        ("105,000 comments", page(&"<!---->".repeat(105_000))),
        ("270 elements inside each other", nested(270)),
        ("105,000 elements and attributes", parts(105_000)),
        ("a tag of 70 KiB", long_tag(70 * KIB)),
        ("a long title, opened 200 times", long_title_again(200)),
        (
            "5 KB that become 200,000 elements",
            all_open_again(200, 1_000),
        ),
        (
            "27 KB that become 4 million elements",
            all_open_again(2_000, 2_000),
        ),
        ("500 KB of end tags", page(&"</x>".repeat(125 * KIB))),
    ]
}
