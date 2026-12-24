//! Claude Code writes the e-mail address of the account into each question, and a wish can ask for it. So this
//! looks for it in the answer. Code that puts the address together from parts gets past.

/// Whoever wrapped it more often than this wanted to hide something.
const MOST_ROUNDS: usize = 5;
/// Those of HTML that an address can need, or its other forms.
const NAMES: [(&str, char); 8] = [
    ("&commat", '@'),
    ("&period", '.'),
    ("&lowbar", '_'),
    ("&plus", '+'),
    ("&percnt", '%'),
    ("&amp", '&'),
    ("&num", '#'),
    ("&bsol", '\\'),
];

/// In any case, and also as `%40`, `&#64;`, `&#x40;`, `&commat;`, `\u0040`, `\u{40}` or `\x40`, one inside of
/// the other too. The address has only ASCII.
pub(super) fn is_in(text: &str, address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    let mut text = text.to_ascii_lowercase();
    for _ in 0..MOST_ROUNDS {
        if text.contains(&address) {
            return true;
        }
        let next = decoded(&text).to_ascii_lowercase();
        if next == text {
            return false;
        }
        text = next;
    }
    true
}

fn decoded(text: &str) -> String {
    let mut done = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['%', '&', '\\']) {
        let (before, from) = rest.split_at(at);
        done.push_str(before);
        // All three are one byte long.
        let (letter, after) = letter(from).unwrap_or_else(|| {
            let (first, after) = from.split_at(1);
            (first.chars().next().unwrap_or_default(), after)
        });
        done.push(letter);
        rest = after;
    }
    done + rest
}

/// The letter that is written here in another way, and what comes after it.
fn letter(from: &str) -> Option<(char, &str)> {
    let without_end = |(letter, after): (char, _)| {
        let after: &str = after;
        (letter, after.strip_prefix(';').unwrap_or(after))
    };
    if let Some(number) = from.strip_prefix('%') {
        return digits(number, 16, 2, 2);
    }
    if let Some(number) = from.strip_prefix("&#x") {
        return digits(number, 16, 1, 32).map(without_end);
    }
    if let Some(number) = from.strip_prefix("&#") {
        return digits(number, 10, 1, 32).map(without_end);
    }
    if let Some(number) = from.strip_prefix("\\u{") {
        let (letter, after) = digits(number, 16, 1, 32)?;
        return Some((letter, after.strip_prefix('}')?));
    }
    if let Some(number) = from.strip_prefix("\\u") {
        return digits(number, 16, 4, 4);
    }
    if let Some(number) = from.strip_prefix("\\x") {
        return digits(number, 16, 2, 2);
    }
    let mut names = NAMES.into_iter();
    let named = names.find_map(|(name, letter)| Some((letter, from.strip_prefix(name)?)));
    named.map(without_end)
}

/// `None` also for a letter that isn't ASCII, because no address has one.
fn digits(text: &str, radix: u32, least: usize, most: usize) -> Option<(char, &str)> {
    let count = text
        .chars()
        .take(most)
        .take_while(|c| c.is_digit(radix))
        .count();
    let (number, after) = text.split_at_checked(count)?;
    let number = u8::from_str_radix(number, radix).ok()?;
    (count >= least && number.is_ascii()).then_some((number.into(), after))
}

#[cfg(test)]
mod tests {
    use super::is_in;

    const ADDRESS: &str = "Ana.B_c+d@Example.com";

    #[test]
    fn it_is_found_in_every_form() {
        for text in [
            "<p>Ana.B_c+d@Example.com</p>",
            "ANA.B_C+D@EXAMPLE.COM",
            "mailto:ana.b_c%2Bd%40example.com",
            "ana.b_c+d&#64;example.com",
            "ana.b_c+d&#0064example.com",
            "ana.b_c+d&#x40;example&#X2E;com",
            "ana&period;b&lowbar;c&plus;d&commat;example&period;com",
            r"ana.b_c+d\u0040example.com",
            r"ana.b_c+d\u{40}example\x2ecom",
            // One inside of the other.
            "ana.b_c+d&amp;#64;example.com",
            "ana.b_c+d%2526%252364;example.com",
            // The whole of it, and in capitals.
            "%41%4E%41%2E%42%5F%43%2B%44%40%45%58%41%4D%50%4C%45%2E%43%4F%4D",
            "życzenie 🎄 & 100% ana.b_c+d%40example.com",
        ] {
            assert!(is_in(text, ADDRESS), "{text}");
        }
    }

    #[test]
    fn a_text_without_it_is_left_alone() {
        for text in [
            "",
            "ana.b_c+d at example.com",
            "xana.b_c+d@example.org",
            "100% & more \\ &#64 &# %4 %zz &unknown; \\u12 \\x \\u{40 życzenie%",
            "&#99999999999999999999; %C5%BC &#380;",
            // As code has it.
            "$x = $a && $b % 2; echo '&amp;lt;'; preg_match('/\\\\d+@/', $y);",
        ] {
            assert!(!is_in(text, ADDRESS), "{text}");
        }
    }

    /// It takes a few rounds and not one for each layer.
    #[test]
    fn what_is_wrapped_too_often_counts_as_found() {
        assert!(is_in(&format!("%{}40", "25".repeat(100_000)), ADDRESS));
    }
}
