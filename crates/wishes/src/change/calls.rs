//! What the app must never call: a clock of its own, random numbers, sessions, and whatever keeps something itself or
//! connects to somebody (spec 07, "Safe to fork"). The prompt forbids it, and this finds where the AI forgot that.
//!
//! **It finds an honest mistake and protects nobody.** `$f = 'ti' . 'me'; $f()` gets through, and so does a call inside of
//! a string, as in `"{$a[time()]}"`. So do `$_SERVER['REQUEST_TIME']`, `new DateTime(null)`, `new DateTime(timezone: $zone)`,
//! `new Random\Randomizer`, and code behind `<?` alone, which the image runs. What protects people are the walls around a
//! version.
//!
//! **What a call is.** Only `.php` files are read, and as PHP. No code is what stands outside `<?php` and `<?=`, or in a
//! string, a heredoc or a comment. If one of these has no end, it goes on to the end of the file. A call is a name and then
//! `(`, in upper or lower case. Blanks, line breaks and comments may stand between the two, and a `\` before the name.
//! `$x->date(…)`, `X::date(…)`, `function date(…)` and `new Date(…)` are something else. What the end of the file cuts off
//! is no call.
//!
//! **Which lines count.** Those that the change adds: the file has such a line more often than before. Blanks around it
//! don't make another line of it. So a call that was there before is no reason, also if the change moves its line, or
//! repeats it in a block. The line of a call is the one with its name.
//!
//! **Dates.** `new DateTime`, `new DateTimeImmutable`, `date_create`, `date_create_immutable` and `strtotime` ask the clock
//! if they get nothing, or a fixed text that doesn't begin with a whole date, such as `'now'`, `''`, `'+1 day'` or `'12:30'`.
//! `'2026-12-24'` is fine, also with more behind it. Of anything that is no fixed text, nobody can tell here, so it passes:
//! `$me['now']`, `'2026-' . $month`.
//!
//! `mktime` and `gmmktime` ask the clock for every part behind the hour that is missing or `null`. So they are fine only with
//! all six arguments, as in `mktime(0, 0, 0, $month, 1, $year)`, and without a fixed `null` among them, also one with a name,
//! such as `year: null`. A comma behind the last argument adds none. Here too, what nobody can tell passes: `$year ?? null`,
//! `...$parts`, and arguments that go on for longer than anybody writes by mistake.
//!
//! **Formats.** `createFromFormat` of the two classes, `date_create_from_format` and `date_create_immutable_from_format`
//! take from the clock what the format leaves out: the time of day with `'Y-m-d'`, and today's date with `'H:i'`. A fixed
//! format leaves nothing out if it has a `!`, a `|` or a `U`, or a year, a month, a day and a time of day. A letter behind a
//! `\` is only a letter. What is no fixed text passes.
//!
//! **The list** stands here and nowhere else in this crate. It is that of `guests/class-app/tests/test_source.py`, and the
//! calls that read a format. What stands in a text and not in code (`<script`, `style=`, `onclick=`) is left out. There, every
//! name counts that begins with `session_` or `apcu_`. **Here only the functions of PHP 8.5 and of APCu do, each by its
//! name,** as their manuals have them: a page may have a `session_row()` of its own. So the reason has no word that the AI
//! chose, apart from the path of its file.
//!
//! `fopen` counts only with a fixed mode that writes: it begins with `w`, `a`, `x` or `c`. It is fine if its path is a fixed
//! text that begins with `php://output`, `php://memory` or `php://temp`, in upper or lower case, because no file is written
//! there. So a page can make a CSV text with `fputcsv`, which is not on the list. `fwrite` and `fputs` are on it, also for
//! such a place.

use Forbidden::{Clock, Format, Keeps, NoDate, Random, Waits};
use std::collections::HashMap;
use std::ops::Range;
use yours_core::formats::change::{FilePath, SourceFile};

/// A call that the app must not have, in a line that a change adds. The text goes to the AI with its next try. The name in it
/// comes from the list, so nothing of the code is in it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{call}()` in {file}: {why}")]
pub struct ForbiddenCall {
    /// As the list has it, however the code writes it: `time`, `new DateTime`, `createFromFormat`.
    pub call: String,
    pub file: FilePath,
    pub why: Forbidden,
}

/// Why the app must not have it, and what to use instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Forbidden {
    /// All test worlds have the same fixed time, and a version has to show the same in each of them.
    #[error("the app has no clock of its own. Use `$me['now']`.")]
    Clock,
    #[error(
        "the app has no clock of its own. Use `$me['now']`, or a text that begins with a whole date, such as 2026-12-24."
    )]
    NoDate,
    #[error(
        "what the format leaves out comes from the clock. Begin the format with `!`, as in `!Y-m-d`."
    )]
    Format,
    /// Two forks of one point can get the same ones, and two test worlds get different ones.
    #[error("the app has no random numbers. Choose by the data, for example by an ID.")]
    Random,
    /// Sessions, cookies, files, shared memory and connections.
    #[error(
        "the app keeps nothing itself and connects to nothing. Everything goes through `$api`, such as `$api->saveExtra()`."
    )]
    Keeps,
    #[error("a page has to answer at once. Leave it out.")]
    Waits,
}

/// Names the first such call in the lines that a change adds, in the order of `after`. `before` is the app without the
/// change, and `after` is what `apply` made of it.
pub fn no_forbidden_call(before: &[SourceFile], after: &[SourceFile]) -> Result<(), ForbiddenCall> {
    let is_php = |file: &&SourceFile| file.path.as_str().ends_with(".php");
    for SourceFile { path, content } in after.iter().filter(is_php) {
        let old = before.iter().find(|old| old.path == *path);
        let old = old.map_or([].as_slice(), |old| old.content.as_slice());
        if let Some((call, why)) = first_call(content, &added(old, content)) {
            let file = path.clone();
            return Err(ForbiddenCall { call, file, why });
        }
    }
    Ok(())
}

/// Where the lines stand that the file has more often than before.
fn added(before: &[u8], after: &[u8]) -> Vec<Range<usize>> {
    let lines = |text| <[u8]>::split_inclusive(text, |byte| *byte == b'\n');
    let mut more = HashMap::new();
    for line in lines(after) {
        *more.entry(line.trim_ascii()).or_insert(0) += 1;
    }
    for line in lines(before) {
        *more.entry(line.trim_ascii()).or_insert(0) -= 1;
    }
    let mut end = 0;
    let places = lines(after).filter_map(|line| {
        let start = end;
        end += line.len();
        let is_added = more.get(line.trim_ascii()) > Some(&0);
        is_added.then_some(start..end)
    });
    places.collect()
}

/// The first call of the list whose name stands in one of these lines.
fn first_call(code: &[u8], lines: &[Range<usize>]) -> Option<(String, Forbidden)> {
    let pieces = pieces(code);
    (0..pieces.len()).find_map(|place| {
        let (before, [Piece::Name(name, at), behind @ ..]) = pieces.split_at(place) else {
            return None;
        };
        let (call, arguments) = call(before, name, behind)?;
        let why = forbidden(&call, arguments)?;
        let is_added = lines.iter().any(|line| line.contains(at));
        is_added.then_some((call, why))
    })
}

/// The call with this name, written as in the list, and the code behind its bracket.
fn call<'a>(
    before: &[Piece],
    name: &[u8],
    behind: &'a [Piece<'a>],
) -> Option<(String, &'a [Piece<'a>])> {
    let is = |one: &[u8], other: &str| one.eq_ignore_ascii_case(other.as_bytes());
    let arguments = match behind {
        [Piece::Other(b"("), arguments @ ..] => Some(arguments),
        _ => None,
    };
    match before {
        [.., Piece::Name(new, _)] if is(new, "new") => {
            let mut classes = ["DateTime", "DateTimeImmutable", "PDO"].into_iter();
            let class = classes.find(|class| is(name, class))?;
            // A class needs no brackets. Then it gets nothing, as with `()`.
            let nothing: &[Piece] = &[Piece::Other(b")")];
            let nothing = (!behind.is_empty()).then_some(nothing);
            Some((format!("new {class}"), arguments.or(nothing)?))
        }
        [.., Piece::Name(class, _), Piece::Other(b"::")]
            if is(name, "createFromFormat")
                && (is(class, "DateTime") || is(class, "DateTimeImmutable")) =>
        {
            Some(("createFromFormat".to_owned(), arguments?))
        }
        [.., Piece::Other(b"->" | b"::")] => None,
        [.., Piece::Name(function, _)] | [.., Piece::Name(function, _), Piece::Other(b"&")]
            if is(function, "function") =>
        {
            None
        }
        _ => {
            let name = String::from_utf8_lossy(name).to_ascii_lowercase();
            Some((name, arguments?))
        }
    }
}

/// All functions that PHP 8.5 has for sessions.
const SESSIONS: &[&str] = &[
    "session_abort",
    "session_cache_expire",
    "session_cache_limiter",
    "session_commit",
    "session_create_id",
    "session_decode",
    "session_destroy",
    "session_encode",
    "session_gc",
    "session_get_cookie_params",
    "session_id",
    "session_module_name",
    "session_name",
    "session_regenerate_id",
    "session_register_shutdown",
    "session_reset",
    "session_save_path",
    "session_set_cookie_params",
    "session_set_save_handler",
    "session_start",
    "session_status",
    "session_unset",
    "session_write_close",
];

/// All functions of APCu.
const APCU: &[&str] = &[
    "apcu_add",
    "apcu_cache_info",
    "apcu_cas",
    "apcu_clear_cache",
    "apcu_dec",
    "apcu_delete",
    "apcu_enabled",
    "apcu_entry",
    "apcu_exists",
    "apcu_fetch",
    "apcu_inc",
    "apcu_key_info",
    "apcu_sma_info",
    "apcu_store",
];

/// The list: why the app must not have this call, if it must not.
fn forbidden(call: &str, arguments: &[Piece]) -> Option<Forbidden> {
    match call {
        "time" | "microtime" | "hrtime" | "date" | "gmdate" | "getdate" | "idate" | "localtime"
        | "gettimeofday" => Some(Clock),
        "mktime" | "gmmktime" => lacks_a_part(arguments).then_some(Clock),
        "new DateTime"
        | "new DateTimeImmutable"
        | "date_create"
        | "date_create_immutable"
        | "strtotime" => {
            let is_empty = matches!(arguments, [Piece::Other(b")"), ..]);
            let is_now = is_empty || fixed(arguments).is_some_and(|text| !begins_with_date(text));
            is_now.then_some(NoDate)
        }
        "createFromFormat" | "date_create_from_format" | "date_create_immutable_from_format" => {
            (!leaves_nothing_out(fixed(arguments)?)).then_some(Format)
        }
        "mt_rand"
        | "mt_srand"
        | "rand"
        | "srand"
        | "uniqid"
        | "shuffle"
        | "str_shuffle"
        | "array_rand"
        | "random_int"
        | "random_bytes"
        | "openssl_random_pseudo_bytes"
        | "lcg_value" => Some(Random),
        "setcookie" | "setrawcookie" | "file_put_contents" | "fwrite" | "fputs" | "mkdir"
        | "unlink" | "rename" | "touch" | "copy" | "move_uploaded_file" | "pfsockopen"
        | "mysqli_connect" | "pg_pconnect" | "curl_init" | "new PDO" => Some(Keeps),
        "fopen" => {
            let (arguments, _) = split(arguments);
            let [path, mode, ..] = arguments.as_slice() else {
                return None;
            };
            let writes = matches!(fixed(mode)?, [b'w' | b'a' | b'x' | b'c', ..]);
            (writes && !fixed(path).is_some_and(is_no_file)).then_some(Keeps)
        }
        "sleep" | "usleep" => Some(Waits),
        _ if SESSIONS.contains(&call) || APCU.contains(&call) => Some(Keeps),
        _ => None,
    }
}

/// The argument that begins here, if it is a fixed text and nothing else.
fn fixed<'a>(arguments: &[Piece<'a>]) -> Option<&'a [u8]> {
    match arguments {
        [Piece::Text(text), Piece::Other(b"," | b")"), ..] => Some(text),
        _ => None,
    }
}

/// So many pieces of code are looked at for the arguments of a call. With no limit, each `fopen(` or `mktime(` in a long row
/// of them would look at all that follow. (guess)
const MOST_PIECES: usize = 1_000;

/// The code from each argument on, and whether the end of the last one was found.
fn split<'a>(code: &'a [Piece<'a>]) -> (Vec<&'a [Piece<'a>]>, bool) {
    let mut open = 0;
    let mut arguments = vec![code];
    for (place, piece) in code.iter().enumerate().take(MOST_PIECES) {
        let Piece::Other(sign) = piece else { continue };
        match *sign {
            b"(" | b"[" | b"{" => open += 1,
            b")" | b"]" | b"}" if open == 0 => return (arguments, true),
            b")" | b"]" | b"}" => open -= 1,
            b"," if open == 0 => arguments.extend(code.get(place + 1..)),
            _ => {}
        }
    }
    (arguments, false)
}

/// Whether `mktime` takes a part of its date from the clock.
fn lacks_a_part(arguments: &[Piece]) -> bool {
    let (mut arguments, has_end) = split(arguments);
    // Nothing stands between the brackets, or behind the last comma.
    arguments.retain(|argument| !matches!(argument, [Piece::Other(b")"), ..]));
    // `...$parts` can be all the others.
    let mut begins = arguments.iter().filter_map(|argument| argument.first());
    let has_more = begins.any(|piece| matches!(piece, Piece::Other(b"...")));
    let is_short = arguments.len() < 6 && !has_more;
    has_end && (is_short || arguments.iter().any(|argument| is_null(argument)))
}

/// Whether the argument that begins here is a fixed `null`, also with its name, as in `year: null`.
fn is_null(argument: &[Piece]) -> bool {
    let value = match argument {
        [Piece::Name(..), Piece::Other(b":"), value @ ..] => value,
        value => value,
    };
    match value {
        [Piece::Name(name, _), Piece::Other(b"," | b")"), ..] => name.eq_ignore_ascii_case(b"null"),
        _ => false,
    }
}

/// Whether this place of `fopen` is the page itself or the memory.
fn is_no_file(path: &[u8]) -> bool {
    let places = ["php://output", "php://memory", "php://temp"];
    places.iter().any(|place| {
        let begin = path.get(..place.len());
        begin.is_some_and(|begin| begin.eq_ignore_ascii_case(place.as_bytes()))
    })
}

/// With a year, a month and a day, as in `2026-12-24`.
fn begins_with_date(text: &[u8]) -> bool {
    let form = b"0000-00-00";
    let fits = |(byte, like): (&u8, &u8)| match like {
        b'0' => byte.is_ascii_digit(),
        _ => byte == like,
    };
    text.len() >= form.len() && text.iter().zip(form).all(fits)
}

/// Whether PHP takes nothing from the clock for this format, which is written as in the code.
fn leaves_nothing_out(format: &[u8]) -> bool {
    // In quotes, `\\` is one `\`.
    let format = String::from_utf8_lossy(format).replace(r"\\", r"\");
    let mut letters = format.chars();
    let mut parts = String::new();
    while let Some(letter) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else {
            parts.push(letter);
        }
    }
    let has = |any: &str| parts.contains(|letter: char| any.contains(letter));
    has("!|U") || ["Yy", "mnMF", "dj", "GHghis"].into_iter().all(has)
}

/// PHP code without its blanks and comments, and without what stands outside of it.
enum Piece<'a> {
    /// With its namespace, but without a `\` before it. And where it stands.
    Name(&'a [u8], usize),
    /// What stands between two quotes, with no variable in it.
    Text(&'a [u8]),
    /// Anything else: `(`, `->`, `...`, `$me`, `?>`. A text with a variable is a `$`.
    Other(&'a [u8]),
}

fn pieces(code: &[u8]) -> Vec<Piece<'_>> {
    let mut reader = Reader {
        code,
        at: 0,
        open: Vec::new(),
    };
    let mut pieces = Vec::new();
    reader.skip_html();
    while reader.at < code.len() {
        let is_in_text = reader.open.last().is_some_and(|text| text.braces == 0);
        let piece = if is_in_text {
            reader.text()
        } else {
            reader.code()
        };
        // Code inside of a text is read only to find the end of the text.
        if reader.open.is_empty() {
            pieces.extend(piece);
        }
    }
    pieces
}

/// Goes through a file from left to right. Whatever stands there, each step goes on, so it always ends.
struct Reader<'a> {
    code: &'a [u8],
    at: usize,
    /// The texts around this place. Each stands in the code of the one before it, as in `"{$a["{$b}"]}"`.
    open: Vec<Text<'a>>,
}

struct Text<'a> {
    from: usize,
    end: End<'a>,
    /// In `'…'` and `<<<'TEXT'`, a `$` is only a letter.
    is_raw: bool,
    has_variable: bool,
    /// How many are open in its code, which begins with `{$` or `${`. With none, the text itself goes on.
    braces: usize,
}

enum End<'a> {
    Quote(u8),
    /// Of a heredoc.
    Label(&'a [u8]),
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a [u8] {
        self.code.get(self.at..).unwrap_or_default()
    }

    fn take(&mut self, length: usize) -> &'a [u8] {
        let piece = self.rest().get(..length).unwrap_or_default();
        self.at += length;
        piece
    }

    /// Goes on behind the next `end`. If there is none, the file ends here.
    fn skip(&mut self, end: &[u8]) {
        let mut places = self.rest().windows(end.len());
        let more = places.position(|place| place == end);
        self.at = more.map_or(self.code.len(), |more| self.at + more + end.len());
    }

    /// Goes to the next code.
    fn skip_html(&mut self) {
        while self.at < self.code.len() {
            self.skip(b"<?");
            if let [b'=', ..] | [b'p', b'h', b'p', b' ' | b'\t' | b'\r' | b'\n', ..] = self.rest() {
                return;
            }
        }
    }

    /// Reads on in code.
    fn code(&mut self) -> Option<Piece<'a>> {
        if let Some(text) = self.begins() {
            self.at = text.from;
            self.open.push(text);
            return None;
        }
        let (rest, at) = (self.rest(), self.at);
        match rest {
            [] => None,
            [b' ' | b'\t' | b'\r' | b'\n', ..] => {
                self.at += 1;
                None
            }
            [b'/', b'*', ..] => {
                self.at += 2;
                self.skip(b"*/");
                None
            }
            // An attribute begins with `#[`.
            [b'/', b'/', ..] | [b'#', ..] if !rest.starts_with(b"#[") => {
                let mut places = rest.windows(2);
                let end = places.position(|place| matches!(place, [b'\n', _] | b"?>"));
                self.at += end.unwrap_or(rest.len());
                None
            }
            [b'?', b'>', ..] => {
                self.skip_html();
                Some(Piece::Other(b"?>"))
            }
            [byte, ..] if is_name(*byte) || *byte == b'\\' => {
                let name = self.take(count(rest, |byte| is_name(byte) || byte == b'\\'));
                Some(Piece::Name(name.strip_prefix(b"\\").unwrap_or(name), at))
            }
            [b'$', name @ ..] => Some(Piece::Other(self.take(1 + count(name, is_name)))),
            [b'-', b'>', ..] | [b':', b':', ..] => Some(Piece::Other(self.take(2))),
            [b'.', b'.', b'.', ..] => Some(Piece::Other(self.take(3))),
            [sign, ..] => {
                match (sign, self.open.last_mut()) {
                    (b'{', Some(text)) => text.braces += 1,
                    (b'}', Some(text)) => text.braces -= 1,
                    _ => {}
                }
                Some(Piece::Other(self.take(1)))
            }
        }
    }

    /// The text that begins here.
    fn begins(&self) -> Option<Text<'a>> {
        let (from, end, is_raw) = match self.rest() {
            [quote @ (b'\'' | b'"' | b'`'), ..] => {
                (self.at + 1, End::Quote(*quote), *quote == b'\'')
            }
            [b'<', b'<', b'<', rest @ ..] => {
                let (_, rest) = rest.split_at(count(rest, is_blank));
                let quotes = count(rest, |byte| matches!(byte, b'\'' | b'"'));
                let (quote, rest) = rest.split_at(quotes.min(1));
                let (label, rest) = rest.split_at(count(rest, is_name));
                // For PHP, this is no heredoc.
                if label.first().is_none_or(u8::is_ascii_digit) {
                    return None;
                }
                let rest = rest.strip_prefix(quote)?.strip_prefix(b"\n")?;
                let from = self.code.len() - rest.len();
                (from, End::Label(label), quote == b"'")
            }
            _ => return None,
        };
        Some(Text {
            from,
            end,
            is_raw,
            has_variable: false,
            braces: 0,
        })
    }

    /// Reads on in the last text that is open, up to its end or to code in it.
    fn text(&mut self) -> Option<Piece<'a>> {
        let mut text = self.open.pop()?;
        loop {
            if let Some(length) = self.end_of(&text) {
                let says = self.code.get(text.from..self.at)?;
                self.at += length;
                return Some(match text.end {
                    End::Quote(b'\'' | b'"') if !text.has_variable => Piece::Text(says),
                    End::Quote(_) | End::Label(_) => Piece::Other(b"$"),
                });
            }
            self.at += match self.rest() {
                [] => return None,
                [b'\\', _, ..] => 2,
                [b'{', b'$', ..] | [b'$', b'{', ..] if !text.is_raw => {
                    self.at += 2;
                    (text.has_variable, text.braces) = (true, 1);
                    self.open.push(text);
                    return None;
                }
                [b'$', letter, ..] if !text.is_raw && is_name(*letter) => {
                    text.has_variable = true;
                    1
                }
                _ => 1,
            };
        }
    }

    /// How long the end of this text is, if it stands here.
    fn end_of(&self, text: &Text) -> Option<usize> {
        let (before, rest) = self.code.split_at_checked(self.at)?;
        match text.end {
            End::Quote(quote) => rest.starts_with(&[quote]).then_some(1),
            // It is the first word in its line, and the whole word. So each line is looked at once, where it begins.
            End::Label(label) if before.ends_with(b"\n") => {
                let blanks = count(rest, is_blank);
                let behind = rest.get(blanks..)?.strip_prefix(label)?.first();
                let is_whole = !behind.is_some_and(|byte| is_name(*byte));
                is_whole.then_some(blanks + label.len())
            }
            End::Label(_) => None,
        }
    }
}

/// How many bytes of this kind come first.
fn count(code: &[u8], is_kind: impl Fn(u8) -> bool) -> usize {
    code.iter().take_while(|byte| is_kind(**byte)).count()
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// PHP allows every letter in a name, not only those of ASCII.
fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// What the tests of the rule (`calls_tests.rs`) don't reach.
#[cfg(test)]
mod tests {
    use super::{MOST_PIECES, no_forbidden_call};
    use yours_core::formats::change::MAX_CHANGE;
    use yours_testkit::build::file;

    fn found(file_text: &str) -> Option<String> {
        let after = [file("pages/week.php", file_text)];
        let error = no_forbidden_call(&[], &after).err()?;
        Some(error.call)
    }

    /// The code in a text can have quotes and braces of its own.
    #[test]
    fn a_text_ends_where_it_ends_for_php() {
        for text in [
            r#""{$a["it's"]} time (UTC)""#,
            r#""${a["}"]} time (UTC)""#,
            r#""{$a(function () { return "}"; })} time (UTC)""#,
            r#""{$a["{$b["c"]} time (UTC)"]} time (UTC)""#,
            r#""{$a(function () { return 1; }, "it's")} time (UTC)""#,
            r#""${a["time (UTC)"]}""#,
            "'{$a'",
            "`echo time (UTC)`",
            r#"`echo "It's time (UTC)"`"#,
            "<<<A\n{$a[\"it's\"]} time (UTC)\nA",
            "<<<A\nNo A time (UTC)\nA",
            "<<< A\nWhat time (UTC)?\nA",
            "<<<'A'\n{$a\nA",
        ] {
            let code = format!("<?php\n$x = {text};\n");
            assert_eq!(found(&code), None, "{code}");
            let more = format!("{code}time();\n");
            assert_eq!(found(&more).as_deref(), Some("time"), "{more}");
        }
        for text in [
            "<p>What time (UTC)?</p>\n<?php\n",
            "<?phpx time() ?>\n<?php\n",
            "<?php\nx2time();\n",
            // The label at the end of a heredoc is no name.
            "<?php\n<<<time\nx\ntime();\n",
            "<?php\n<<<a_time\nx\n    a_time();\n",
        ] {
            assert_eq!(found(text), None, "{text}");
        }
    }

    /// For PHP, only the last two of these begin a heredoc. Behind the others, code goes on.
    #[test]
    fn a_label_is_one_only_if_php_takes_it() {
        for (begin, is_found) in [
            ("<<<", true),
            ("<<< \t", true),
            ("<<<1A", true),
            ("<<<''A''", true),
            ("<<<A ", true),
            ("<<<_1A", false),
            ("<<<\t\"ș1\"", false),
        ] {
            let found = found(&format!("<?php\n$x = {begin}\ntime();\n"));
            assert_eq!(found.is_some(), is_found, "{begin}");
        }
    }

    /// Each of these is as large as an answer can be, and written to keep the search busy: at each blank a look back over all
    /// blanks before it, at each call a look for its end up to the end of the file, a text in a text in a text.
    #[test]
    fn no_answer_can_hold_or_crash_the_search() {
        for (begin, again) in [("$x = <<<\nx", " "), ("", "fopen("), ("", "\"{$a[")] {
            let more = again.repeat(MAX_CHANGE / again.len());
            assert_eq!(found(&format!("<?php\n{begin}{more}")), None, "{again}");
        }
    }

    #[test]
    fn only_the_mode_of_fopen_itself_counts() {
        for (code, is_found) in [
            ("fopen(path($a, 'r'), 'w');", true),
            ("fopen(path($a, 'w'), 'r');", false),
            ("fopen(\"{$a['x']}/b\", 'w');", true),
            ("both(fopen(...), 'w');", false),
        ] {
            let found = found(&format!("<?php\n{code}\n"));
            assert_eq!(found.is_some(), is_found, "{code}");
        }
    }

    /// What stands in other brackets or behind the call says nothing about it.
    #[test]
    fn only_the_parts_of_mktime_itself_count() {
        for (code, is_found) in [
            ("mktime(0, 0, 0, max(...$days), 7);", true),
            ("day(mktime(0, 0, 0, 3, 7), 2019);", true),
            ("mktime(0, 0, 0, $a['month'], 1, $a['year']);", false),
            (
                "mktime(0, 0, 0, match ($a) { 1 => 3, 2 => 4 }, 1, $year);",
                false,
            ),
            // Whatever the others are, this one comes from the clock.
            ("mktime(0, null, ...$rest);", true),
            // Nobody can tell what it will get.
            ("$make = mktime(...);", false),
        ] {
            let found = found(&format!("<?php\n{code}\n"));
            assert_eq!(found.is_some(), is_found, "{code}");
        }
    }

    /// Nobody writes such a path by mistake.
    #[test]
    fn the_mode_is_not_looked_for_behind_a_path_without_an_end() {
        for (pieces, is_found) in [(MOST_PIECES - 1, true), (MOST_PIECES, false)] {
            let path = "$a ".repeat(pieces);
            let found = found(&format!("<?php\nfopen({path}, 'w');\n"));
            assert_eq!(found.is_some(), is_found, "{pieces}");
        }
    }

    #[test]
    fn a_date_has_its_digits_and_its_signs() {
        for (text, is_found) in [
            ("'noon-or-so'", true),
            ("'2026 12 24'", true),
            // Nobody can tell here.
            ("\"{$day} 10:00\"", false),
        ] {
            let found = found(&format!("<?php\nstrtotime({text});\n"));
            assert_eq!(found.is_some(), is_found, "{text}");
        }
    }

    #[test]
    fn a_format_is_read_as_php_reads_it() {
        for (code, is_found) in [
            // In quotes, this is `Y-m-d\H`.
            (r"date_create_from_format('Y-m-d\\H', $a);", true),
            ("date_create_from_format('Y-d H:i', $a);", true),
            ("date_create_from_format('j F y G', $a);", false),
            // Another class has a rule of its own.
            ("Week::createFromFormat('Y-m-d', $a);", false),
        ] {
            let found = found(&format!("<?php\n{code}\n"));
            assert_eq!(found.is_some(), is_found, "{code}");
        }
    }
}
