//! What the app must never call: a clock of its own, random numbers, sessions, and whatever keeps something itself or
//! connects to somebody (spec 07, "Safe to fork"). The prompt forbids it, and this finds where the AI forgot that.
//!
//! **It finds an honest mistake and protects nobody.** `$f = 'ti' . 'me'; $f()` gets through, and so does a call inside of
//! a string, as in `"{$a[time()]}"`. What protects people are the walls around a version.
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
//! **Formats.** `createFromFormat` of the two classes, `date_create_from_format` and `date_create_immutable_from_format`
//! take from the clock what the format leaves out: the time of day with `'Y-m-d'`, and today's date with `'H:i'`. A fixed
//! format leaves nothing out if it has a `!`, a `|` or a `U`, or a year, a month, a day and a time of day. A letter behind a
//! `\` is only a letter. What is no fixed text passes.
//!
//! **The list** stands here and nowhere else in this crate. It is that of `guests/class-app/tests/test_source.py`, without
//! what stands in a text and not in code (`<script`, `style=`, `onclick=`). Every name counts that begins with `session_`
//! or `apcu_`, and `fopen` only with a fixed mode that writes: it begins with `w`, `a`, `x` or `c`.

use yours_core::formats::change::{FilePath, SourceFile};

/// A call that the app must not have, in a line that a change adds. The text goes to the AI with its next try, and nothing
/// else of the code is in it.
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
pub fn no_forbidden_call(
    _before: &[SourceFile],
    _after: &[SourceFile],
) -> Result<(), ForbiddenCall> {
    // The tests are there first (#243).
    Ok(())
}
