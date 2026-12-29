//! The drawing of the page as a picture that stands alone, for the README.
//!
//! It is cut out of the page, so it can't show anything else than the page. The style of the tree and the page's
//! colours come along: it follows light and dark by itself, grows once, and is the finished tree wherever nothing
//! moves. Only the last update grows, and faster than on the page: nobody looks at a README for long. The rest of the
//! page's style stays behind, so a change there doesn't make another picture.

/// Where the tree's own style begins in the page's.
const TREE: &str = include_str!("../../../src/manage/map/tree/style.css");
/// The page has a drawing for each size of screen. Alone there is only one, so nothing may hide it.
const ALONE: &str = "svg{display:block!important;width:100%;height:auto;max-height:none!important}\
    svg text{font-family:system-ui,-apple-system,'Segoe UI',sans-serif}";
/// What a picture in a README may not have: it runs nothing and loads nothing.
const NEVER: [&str; 5] = ["<script", "href=", "url(", "http:", "https:"];

/// Everything below the top level stands there from the beginning. The top level begins as soon as the trunk is there.
fn only_the_last_update_grows(drawing: &str) -> String {
    let top = (0..=12)
        .rev()
        .find(|level| drawing.contains(&format!(" L{level}\"")));
    let top = top.unwrap_or(0);
    let below: Vec<_> = (0..top)
        .map(|level| format!(".L{level},.L{level} *"))
        .collect();
    let below = if below.is_empty() {
        String::new()
    } else {
        format!("{}{{animation:none!important}}", below.join(","))
    };
    format!(
        "@media (prefers-reduced-motion:no-preference){{{below}\
         .trunk{{animation:go-on .6s linear backwards!important}}\
         .L{top}{{animation-delay:.4s!important}}[data-at].L{top} *{{animation-delay:.9s!important}}\
         .leaves.L{top},.l.L{top},.num.L{top}{{animation-delay:1.3s!important}}}}"
    )
}

fn between<'a>(text: &'a str, begin: &str, end: &str) -> Result<&'a str, String> {
    let found = text.split_once(begin);
    let found = found.and_then(|(_, rest)| rest.split_once(end));
    found
        .map(|(inside, _)| inside)
        .ok_or_else(|| format!("the page has no {begin}...{end}"))
}

/// The colours that the page names, and everything from the tree's own style on.
fn style_of_the_tree(page: &str) -> Result<String, String> {
    let begin = page.find(TREE).ok_or("the page has no style of the tree")?;
    let (before, tree) = page.split_at(begin);
    let colours = before.split(":root{").skip(1);
    let colours = colours.filter_map(|rest| rest.split_once('}'));
    let mut style: String = colours
        .map(|(inside, _)| format!(":root{{{inside}}}"))
        .collect();
    style.push_str(tree);
    // Without its value, a colour is black or nothing, and nobody would hear of it.
    for used in style.split("var(").skip(1) {
        let name = used.split([')', ',']).next().unwrap_or(used);
        if !style.contains(&format!("{name}:")) {
            return Err(format!("the picture has no {name}"));
        }
    }
    Ok(style)
}

pub fn picture(html: &str) -> Result<String, String> {
    let (_, style) = between(html, "<style", "</style>")?
        .split_once('>')
        .ok_or("the page has another style")?;
    let style = style_of_the_tree(style)?;
    let drawing = between(html, "<svg class=\"middle", "</svg>")?;
    let (class, inside) = drawing
        .split_once("\" data-tree=\"middle\" viewBox=\"0 0 1200 660\" aria-hidden=\"true\">")
        .ok_or("the drawing has another form")?;
    for never in NEVER {
        if style.contains(never) || inside.contains(never) {
            return Err(format!("the drawing has {never}"));
        }
    }
    let grows = only_the_last_update_grows(inside);
    // On the page a long label may reach over the edge. A picture cuts it off, so this one has a margin.
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" class=\"middle{class}\" viewBox=\"-60 0 1320 670\" \
         width=\"1320\" height=\"670\"><style><![CDATA[{style}{ALONE}{grows}]]></style>{inside}</svg>\n"
    ))
}
