//! How our pages look. Every text from outside goes through `escape`, and no page has a script.

/// Plain and small: system fonts, light and dark, and one column that also fits a phone.
const OUTSIDE: &str = "\
:root{color-scheme:light dark;--line:light-dark(#c9ced6,#4a515c);--soft:light-dark(#f3f5f8,#1f242b);\
--strong:light-dark(#0b57c2,#8ab8ff);--on-strong:light-dark(#fff,#0c1420);--trial:light-dark(#fff3cd,#3d3209)}\
*{box-sizing:border-box}\
body{margin:0;font:1rem/1.5 system-ui,sans-serif;background:Canvas;color:CanvasText;overflow-wrap:anywhere}\
main{max-width:36rem;margin:0 auto;padding:1.5rem 1rem}\
h1{font-size:1.4rem;line-height:1.3;margin:0 0 .75rem}\
h2{font-size:1.15rem;line-height:1.3;margin:1.5rem 0 .5rem}\
p{margin:0 0 1rem}\
li{margin:0 0 .75rem}\
input{width:100%;min-height:2.75rem;padding:.4rem .75rem;font:inherit;border:1px solid var(--line);\
border-radius:.5rem;background:Canvas;color:inherit}\
a{color:var(--strong)}\
:focus-visible{outline:3px solid var(--strong);outline-offset:2px}\
button,.button{display:inline-flex;align-items:center;min-height:2.75rem;padding:.4rem 1rem;font:inherit;\
border:1px solid var(--line);border-radius:.5rem;background:var(--soft);color:inherit;text-decoration:none;\
text-align:left;cursor:pointer}\
button:hover,.button:hover{border-color:var(--strong)}\
.main{background:var(--strong);color:var(--on-strong);border-color:var(--strong)}\
.people{display:grid;gap:.5rem}\
.app{height:100vh;height:100dvh;display:flex;flex-direction:column}\
.app iframe{flex:1;width:100%;min-height:0;border:0}\
.bar{display:flex;flex-wrap:wrap;align-items:center;gap:.25rem 1rem;padding:.25rem 1rem;\
border-bottom:1px solid var(--line);background:var(--soft)}\
.bar p,.bar h1{margin:0}\
.bar nav{display:flex;flex-wrap:wrap;align-items:center;gap:0 1rem;margin-left:auto}\
.bar nav a{display:inline-flex;align-items:center;min-height:2.75rem}\
.trial{background:var(--trial);padding:.75rem 1rem;flex-direction:column;align-items:stretch;gap:.5rem}\
.trial h1{font-size:1.1rem}\
.trial blockquote{margin:0;padding-left:.75rem;border-left:3px solid var(--line);max-height:4.5rem;overflow:auto;\
white-space:pre-wrap}\
.trial nav{margin:0;gap:.25rem .75rem}\
.notice{margin:0;padding:.5rem 1rem;background:var(--trial);border-bottom:1px solid var(--line)}\
.people button{width:100%}";

/// For the pages in the frame. They can stand in place of any answer, so they stay small.
const INSIDE: &str = "\
:root{color-scheme:light dark}\
body{max-width:36rem;margin:0 auto;padding:1rem;font:1rem/1.5 system-ui,sans-serif;overflow-wrap:anywhere}\
a{display:inline-block;padding:.5rem 0}h1{font-size:1.4rem}h2{font-size:1.1rem}b{display:block}\
textarea{box-sizing:border-box;width:100%;font:inherit}";

/// For text and for values in double quotes.
pub fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            // A browser would make a plain line end of it.
            '\r' => safe.push_str("&#13;"),
            c => safe.push(c),
        }
    }
    safe
}

/// For a page of our own address. `nonce` lets the style in.
pub(super) fn outside(title: &str, nonce: &str, body: &str) -> String {
    let style = format!("<style nonce=\"{}\">{OUTSIDE}</style>", escape(nonce));
    document(title, &style, body)
}

/// For a page in the frame, in place of the app.
pub(super) fn inside(title: &str, body: &str) -> String {
    document(title, &format!("<style>{INSIDE}</style>"), body)
}

/// `title` is text, the others are markup.
fn document(title: &str, style: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{}</title>{style}</head><body>{body}</body></html>",
        escape(title)
    )
}
