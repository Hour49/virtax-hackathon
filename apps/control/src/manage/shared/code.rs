//! The code change of a version, as the owner reads it before their yes (spec 13, rule 2).

use crate::frame::escape;
use std::fmt::Write as _;
use yours_core::formats::change::{Block, Change};
use yours_core::text::is_never_seen;

/// The whole change as markup: each file by its name, style files too, and all of its text, however long. In an edit both
/// what goes and what comes. **Each character that nobody sees (`text::is_never_seen`), and each control character but tab and
/// line end, stands there as its number, such as `U+202E`,** or the owner reads other code than the one that runs.
pub fn whole(change: &Change) -> String {
    let files = change.as_slice().iter().map(|block| match block {
        Block::New { file, content } => {
            format!("<h3>New: {}</h3>{}", seen(file.as_str()), text(content))
        }
        Block::Edit {
            file,
            find,
            replace,
        } => format!(
            "<h3>Changed: {}</h3><p>This goes:</p>{}<p>This comes:</p>{}",
            seen(file.as_str()),
            text(find.as_str()),
            text(replace)
        ),
    });
    files.collect()
}

/// A browser drops the first line break in a `pre`, so it gets one of ours. It scrolls, also with the keyboard alone.
fn text(code: &str) -> String {
    format!("<pre class=\"code\" tabindex=\"0\">\n{}</pre>", seen(code))
}

fn seen(code: &str) -> String {
    let mut markup = String::new();
    let mut plain = String::new();
    for letter in code.chars() {
        let is_hidden = is_never_seen(letter) || (letter.is_control() && !"\t\n".contains(letter));
        if is_hidden {
            markup += &escape(&plain);
            plain.clear();
            // Writing into a `String` can't fail.
            let _ = write!(markup, "<strong>U+{:04X}</strong>", u32::from(letter));
        } else {
            plain.push(letter);
        }
    }
    markup + &escape(&plain)
}
