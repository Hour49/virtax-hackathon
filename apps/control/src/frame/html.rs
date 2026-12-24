//! How our pages look. Every text from outside goes through `escape`, and no page has a script.

/// The name of the whole thing. It ends the title of each page of ours, so that a tab says it.
const NAME: &str = "Wishtree";

/// The name with what it is about, above the first heading.
pub(super) fn name() -> String {
    format!("<p class=\"name\"><b>{NAME}</b> Apps that become yours</p>")
}

/// Plain and small: system fonts, light and dark, and one column that also fits a phone. In a wide window the
/// column has a surface of its own, and the bar above it begins and ends with it. The app below our bar
/// (`.app`) fills the window as before.
///
/// In `.steps`, a ring goes out from the present step once, when the page has been loaded. So whoever watches
/// sees that it looks again. Nothing moves for people who don't want motion.
const OUTSIDE: &str = "\
:root{color-scheme:light dark;--line:light-dark(#c9ced6,#4a515c);--soft:light-dark(#f3f5f8,#1f242b);\
--strong:light-dark(#0b57c2,#8ab8ff);--on-strong:light-dark(#fff,#0c1420);--trial:light-dark(#fff3cd,#3d3209)}\
*{box-sizing:border-box}\
body{margin:0;font:1rem/1.5 system-ui,sans-serif;background:Canvas;color:CanvasText;overflow-wrap:anywhere}\
main{max-width:36rem;margin:0 auto;padding:1.5rem 1rem}\
h1{font-size:1.4rem;line-height:1.3;margin:0 0 .75rem}\
h2{font-size:1.15rem;line-height:1.3;margin:1.5rem 0 .5rem}\
p{margin:0 0 1rem}\
.name{margin:0 0 1.5rem;color:var(--quiet)}\
.name b{margin-inline-end:.5rem;font-size:1.25rem;color:var(--strong)}\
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
.people{display:grid;gap:1.25rem}\
.people fieldset{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(14rem,100%),1fr));gap:.5rem;\
min-width:0;margin:0;padding:0;border:0}\
.people legend{padding:0;margin:0 0 .5rem;font-weight:600}\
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
.people button{width:100%}\
.sentence{margin:0;padding:.4rem 1rem;border-bottom:1px solid var(--line);background:var(--soft);font-size:.875rem}\
body:has(>.sentence+.app){height:100vh;height:100dvh;display:flex;flex-direction:column}\
.sentence+.app{flex:1;height:auto;min-height:0}\
:root{--quiet:light-dark(#565e6b,#aab2be);--field:light-dark(#767e8b,#8b94a2)}\
form>label{display:block;font-weight:600;margin:0 0 .25rem}\
textarea{display:block;width:100%;margin:0 0 .75rem;padding:.6rem .75rem;font:inherit;\
border:1px solid var(--field);border-radius:.5rem;background:Canvas;color:inherit;resize:vertical;\
field-sizing:content;min-height:5.9rem;max-height:24rem}\
textarea[readonly]{background:var(--soft)}\
summary{padding:.65rem 0;cursor:pointer;color:var(--strong)}\
.quiet{color:var(--quiet)}\
.problem{padding:.6rem .75rem;border-left:4px solid var(--strong);background:var(--trial);font-weight:600}\
.said{margin:0 0 1rem;padding-inline-start:.75rem;border-inline-start:3px solid var(--line);white-space:pre-wrap}\
.wish{max-height:9.75rem;overflow:auto}\
.act{display:flex;flex-wrap:wrap;align-items:center;gap:.5rem .75rem;margin:0 0 1rem}\
.act form{display:contents}\
.inline{display:inline-flex;align-items:center;min-height:2.75rem}\
.steps,.apps{list-style:none;margin:0 0 1rem;padding:0}\
.steps{margin:1.25rem 0}\
.steps li{position:relative;display:flex;gap:.75rem;margin:0;padding:0 0 1.25rem}\
.steps li:last-child{padding:0}\
.steps li::before{content:'';position:absolute;inset-block:1.5rem 0;inset-inline-start:.6875rem;width:2px;\
background:var(--strong)}\
.steps .now::before,.steps .later::before{background:var(--line)}\
.steps li:last-child::before{content:none}\
.steps span{position:relative;flex:none;display:grid;place-items:center;width:1.5rem;height:1.5rem;\
border:2px solid var(--strong);border-radius:50%;color:var(--strong);line-height:1}\
.steps .now{font-weight:600}\
.steps .now span{border-width:.5rem;box-shadow:0 0 0 .25rem color-mix(in srgb,var(--strong) 20%,transparent)}\
.steps .later{color:var(--quiet)}\
.steps .later span{border-color:var(--line)}\
.steps .now span,.steps .later span{font-size:0}\
.apps li{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:.25rem 1rem;\
min-height:3.5rem;margin:0;padding:.4rem 0;border-top:1px solid var(--line)}\
.apps p{flex:1 1 14rem;margin:0}\
.apps [dir]{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden}\
.apps .quiet{flex-basis:60%}\
.apps .using{flex:none;font-weight:600}\
body>.bar{padding-inline:max(1rem,50% - 17rem)}\
@media (min-width:48rem){\
body:has(>main){min-height:100vh;min-height:100dvh;display:flex;flex-direction:column;background:var(--soft)}\
main{flex:1;width:100%;max-width:39rem;padding:2rem 2.5rem;background:Canvas;box-shadow:0 0 0 1px var(--line)}}\
button,.button{transition:transform 120ms cubic-bezier(.23,1,.32,1)}\
button:active,.button:active{transform:scale(.97)}\
@media (prefers-reduced-motion:reduce){button,.button{transition:none}\
button:active,.button:active{transform:none}}\
@media (prefers-reduced-motion:no-preference){.steps .now span::after{content:'';position:absolute;inset:-.5rem;\
border-radius:50%;box-shadow:0 0 0 2px var(--strong);opacity:0;animation:looked .9s cubic-bezier(.23,1,.32,1)}}\
@keyframes looked{from{opacity:.7}to{opacity:0;transform:scale(1.9)}}";

/// For the pages in the frame. They can stand in place of any answer, so they stay small.
const INSIDE: &str = "\
:root{color-scheme:light dark}\
body{max-width:36rem;margin:0 auto;padding:1rem;font:1rem/1.5 system-ui,sans-serif;overflow-wrap:anywhere}\
a{display:inline-block;padding:.5rem 0}h1{font-size:1.4rem}h2{font-size:1.1rem}b{display:block}\
textarea{box-sizing:border-box;width:100%;font:inherit}";

/// The sentence of whoever runs this, above everything else on the page. `sentence` is text.
pub(super) fn on_top(sentence: &str) -> String {
    format!("<p class=\"sentence\">{}</p>", escape(sentence))
}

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

/// For a page of our own address. `nonce` lets the style in, and `more` is what this page adds to it.
pub(super) fn outside(title: &str, nonce: &str, more: &'static str, body: &str) -> String {
    let style = format!("<style nonce=\"{}\">{OUTSIDE}{more}</style>", escape(nonce));
    document(&format!("{title} · {NAME}"), &style, body)
}

/// For a page in a frame, in place of the app or of a kept page of one.
pub(crate) fn inside(title: &str, body: &str) -> String {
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
