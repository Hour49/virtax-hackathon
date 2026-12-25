//! Which calls the app must not have, and what only looks like one (#243). What the dates, `mktime` and the formats say here
//! about the clock is what PHP 8.5.14 did with them, and so is which place of `fopen` is a file.

use super::Forbidden::{Clock, Format, Keeps, NoDate, Random, Waits};
use super::{Forbidden, apply, no_forbidden_call, parse};
use std::fs;
use std::path::{Path, PathBuf};
use yours_core::formats::change::{FilePath, MAX_CHANGE, SourceFile};
use yours_testkit::build::file;

const PAGE: &str = "pages/week.php";

type Found = Option<(String, Forbidden)>;

fn call(name: &str, why: Forbidden) -> Found {
    Some((name.to_owned(), why))
}

/// What is found after a change of this page.
fn look(before: &str, after: &str) -> Found {
    let [before, after] = [before, after].map(|text| [file(PAGE, text)]);
    let error = no_forbidden_call(&before, &after).err()?;
    assert_eq!(error.file.as_str(), PAGE);
    Some((error.call, error.why))
}

/// The same for a new page with this code.
fn found(code: &str) -> Found {
    look("", &format!("<?php\n{code}\n"))
}

#[test]
fn every_name_of_the_list_is_found() {
    for (names, why) in [
        (
            "time, microtime, hrtime, date, gmdate, getdate, idate, localtime, gettimeofday, mktime, \
             gmmktime",
            Clock,
        ),
        (
            "mt_rand, mt_srand, rand, srand, uniqid, shuffle, str_shuffle, array_rand, random_int, \
             random_bytes, openssl_random_pseudo_bytes, lcg_value",
            Random,
        ),
        (
            "setcookie, setrawcookie, file_put_contents, fwrite, fputs, mkdir, unlink, rename, \
             touch, copy, move_uploaded_file, pfsockopen, mysqli_connect, pg_pconnect, curl_init, \
             new PDO",
            Keeps,
        ),
        // All that the manual of PHP 8.5 has.
        (
            "session_abort, session_cache_expire, session_cache_limiter, session_commit, \
             session_create_id, session_decode, session_destroy, session_encode, session_gc, \
             session_get_cookie_params, session_id, session_module_name, session_name, \
             session_regenerate_id, session_register_shutdown, session_reset, session_save_path, \
             session_set_cookie_params, session_set_save_handler, session_start, session_status, \
             session_unset, session_write_close",
            Keeps,
        ),
        // All that the manual of APCu has.
        (
            "apcu_add, apcu_cache_info, apcu_cas, apcu_clear_cache, apcu_dec, apcu_delete, \
             apcu_enabled, apcu_entry, apcu_exists, apcu_fetch, apcu_inc, apcu_key_info, \
             apcu_sma_info, apcu_store",
            Keeps,
        ),
        ("sleep, usleep", Waits),
    ] {
        for name in names.split(", ") {
            for code in [format!("{name}();"), format!("$a = {name}($b, 'c');")] {
                assert_eq!(found(&code), call(name, why), "{code}");
            }
        }
    }
    let opened = |mode: &str| found(&format!("$file = fopen($path, {mode});"));
    for mode in ["'w'", "'ab'", "\"x+\"", "'c'"] {
        assert_eq!(opened(mode), call("fopen", Keeps), "{mode}");
    }
    for mode in ["'rb'", "$mode"] {
        assert_eq!(opened(mode), None, "{mode}");
    }
}

/// "Session" is an ordinary word in a school, so a page can have such a function of its own. Its name is never in the reason
/// that the AI reads.
#[test]
fn a_function_of_the_page_itself_is_fine() {
    let why = "`session_start()` in pages/week.php: the app keeps nothing itself and connects to nothing. Everything goes through `$api`, such as `$api->saveExtra()`.";
    for name in [
        "session_row",
        "session_",
        // These begin with a name of the list.
        "session_start_text",
        "apcu_fetch_all",
        // PHP had it until 5.4.
        "session_register",
    ] {
        let own = format!(
            "function {name}(array $lesson): string {{ return h($lesson['title']); }}\n\
             echo {name}($a);"
        );
        assert_eq!(found(&own), None, "{own}");
        let page = format!("<?php\n{own}\nSession_Start();\n");
        let reason = no_forbidden_call(&[], &[file(PAGE, &page)]);
        let reason = reason.map_err(|error| error.to_string());
        assert_eq!(reason, Err(why.to_owned()), "{page}");
    }
}

#[test]
fn a_call_is_found_however_it_is_written() {
    for code in [
        r"\time();",
        "TIME();",
        "time ();",
        "time\n\t();",
        "time/* now */();",
        "time // now\n();",
        "time # now\n();",
        "$a = ['at' => time()];",
        "$x->show(time());",
        "$a = new DateTimeImmutable('@' . time());",
        "if ($a) { return time(); }",
        "#[Pure] fn() => time();",
        "?><?= time() ?><?php",
        // A comment ends with the code around it.
        "// ?><?= time() ?><?php",
    ] {
        assert_eq!(found(code), call("time", Clock), "{code}");
    }
}

#[test]
fn the_same_name_can_be_something_else() {
    for code in [
        "$x->time();",
        "$x?->time();",
        "$x\n    -> time();",
        "X::time();",
        "X :: time();",
        "function time() {}",
        "function &time() {}",
        "new Time();",
        "$time();",
        "$x->time;",
        "TIME;",
        "$a = ['time' => 1];",
        "my_time();",
        "time_left();",
        "uptime();",
        // PHP allows such a letter in a name.
        "știme();",
    ] {
        assert_eq!(found(code), None, "{code}");
    }
}

/// Each of these says `time` and a bracket, and calls nothing. What stands behind it is code again.
#[test]
fn a_text_or_a_comment_is_no_code() {
    for text in [
        "echo 'What time (UTC)?';",
        "echo \"What time (UTC)?\";",
        r"echo 'It\'s time (UTC)';",
        r#"echo "\"time (UTC)\"";"#,
        // The first one ends with a backslash.
        r"echo '\\', 'time (UTC)';",
        "echo \"{$a['x']} time (UTC)\";",
        "// time()",
        "# time()",
        "/* time()\n * time() */",
        "echo <<<TEXT\nWhat time (UTC)?\nTEXT;",
        "echo <<<'TEXT'\nIt's time (UTC)\nTEXT;",
        "echo <<<\"TEXT\"\n    TEXTS time()\n    TEXT;",
        "?><p>It's time (UTC)</p><?php",
        // A comment ends here, too.
        "// ?>It's time (UTC)<?php",
    ] {
        assert_eq!(found(text), None, "{text}");
        let more = format!("{text}\ntime();");
        assert_eq!(found(&more), call("time", Clock), "{more}");
    }
}

#[test]
fn only_a_line_that_the_change_adds_counts() {
    let before = "<?php\n$a = 1;\necho date('Y');\n$b = 2;\n";
    let is_new = call("date", Clock);
    for (what, after, expected) in [
        (
            "beside it",
            "<?php\n$a = 1;\necho date('Y');\necho 'new';\n$b = 2;\n",
            None,
        ),
        ("moved", "<?php\n$a = 1;\n$b = 2;\necho date('Y');\n", None),
        (
            "deeper",
            "<?php\n$a = 1;\nif ($a) {\n    echo date('Y');\n}\n$b = 2;\n",
            None,
        ),
        (
            "once more",
            "<?php\n$a = 1;\necho date('Y');\n$b = 2;\necho date('Y');\n",
            is_new.clone(),
        ),
        (
            "another line",
            "<?php\n$a = 1;\necho date('Y') . $a;\n$b = 2;\n",
            is_new,
        ),
        (
            "another call",
            "<?php\n$a = 1;\necho date('Y');\n$b = time();\n",
            call("time", Clock),
        ),
    ] {
        assert_eq!(look(before, after), expected, "{what}");
    }
}

/// What a new line means depends on the old ones before it, and each of their line breaks counts.
#[test]
fn a_new_line_is_read_with_the_whole_file() {
    for (before, line) in [
        ("<?php\necho <<<TEXT\nHello\nTEXT;\n", "What time (UTC)?\n"),
        ("<?php\necho 'One\nHello\nTwo';\n", "What time (UTC)?\n"),
        ("<?php\n/*\nHello\n*/\n", "time();\n"),
        ("<?php\n?>\n<p>\nHello\n</p>\n<?php\n", "It's time (UTC)\n"),
    ] {
        let inside = before.replace("Hello\n", &format!("Hello\n{line}"));
        assert_eq!(look(before, &inside), None, "{inside}");
        let behind = format!("{before}time();\n");
        assert_eq!(look(before, &behind), call("time", Clock), "{behind}");
    }
}

#[test]
fn only_php_files_are_read() {
    for path in ["public/app.css", "pages/part.html"] {
        let after = [file(path, "<?php\ntime();\n")];
        assert_eq!(no_forbidden_call(&[], &after), Ok(()), "{path}");
    }
}

#[test]
fn a_fixed_date_begins_with_the_whole_date() {
    let makers = [
        "new DateTime",
        "new DateTimeImmutable",
        "date_create",
        "date_create_immutable",
        "strtotime",
    ];
    for maker in makers {
        for text in [
            "",
            "'now'",
            "\"now\"",
            "''",
            "'tomorrow'",
            "'+1 day'",
            "'monday'",
            // A time of today, both of them.
            "'12:30'",
            "'2026'",
            "'now', $zone",
            "\n    'tomorrow',\n",
        ] {
            let code = format!("$a = {maker}({text});");
            assert_eq!(found(&code), call(maker, NoDate), "{code}");
        }
        for text in [
            "'2026-12-24'",
            "\"2026-12-24T10:00:00Z\"",
            "'2026-12-24 +1 day'",
            "'2026-12-24', $zone",
            // Nobody can tell here.
            "$me['now']",
            "$me['now'] . ' +1 day'",
            "'2026-' . $month",
            "\"$day 10:00\"",
            "last('now')",
        ] {
            let code = format!("$a = {maker}({text});");
            assert_eq!(found(&code), None, "{code}");
        }
    }
    // A class needs no brackets.
    for code in [
        "$a = new DateTimeImmutable;",
        r"echo (new \DateTimeImmutable)->format('c');",
        "$a = new datetimeimmutable();",
    ] {
        assert_eq!(found(code), call("new DateTimeImmutable", NoDate), "{code}");
    }
}

/// What it doesn't get, it takes from the clock.
#[test]
fn mktime_is_fine_only_with_all_six_parts() {
    for maker in ["mktime", "gmmktime"] {
        for parts in [
            "0",
            "0, 0, 0, 3, 7",
            // The comma at the end is no sixth part, and neither is one in other brackets.
            "\n    0,\n    0,\n    0,\n    3,\n    7,\n",
            "0, 0, max(0, 1), 3, 7",
            "0, 0, 0, [3, 4][0], 7",
            "0, 0, 0, match ($a) { 1, 2 => 3 }, 7",
            "0, null, 0, 3, 7, 2019",
            "0, 0, NULL, 3, 7, 2019",
            r"0, 0, 0, \null, 7, 2019",
            "0, 0, 0, 3, null, 2019",
            "0, 0, 0, 3, 7, null",
            "0, 0, 0, 3, 7, null,",
            "0, 0, 0, 3, 7, year: null",
        ] {
            let code = format!("$a = {maker}({parts});");
            assert_eq!(found(&code), call(maker, Clock), "{code}");
        }
        for parts in [
            "0, 0, 0, $month, 1, $year",
            "\n    0,\n    0,\n    0,\n    (int) $month,\n    1,\n    (int) $year,\n",
            "0, 0, 0, max(1, $month), 1, $year",
            "year: 2019, month: 3, day: 7, hour: 0, minute: 0, second: 0",
            // Nobody can tell here.
            "0, 0, 0, $month ?? null, 1, $year",
            "0, 0, 0, null ?? $month, 1, $year",
            "0, 0, 0, $a ? 3 : null, 1, $year",
            "0, 0, 0, month(null), 1, $year",
            "...$parts",
            "0, 0, 0, ...$day",
        ] {
            let code = format!("$a = {maker}({parts});");
            assert_eq!(found(&code), None, "{code}");
        }
    }
}

/// In a long row of calls, each one could look for its end up to the end of the file. So it looks only so far, and passes if
/// its end is farther away.
#[test]
fn a_row_of_mktime_can_t_hold_the_search() {
    let row = "mktime(".repeat(MAX_CHANGE / "mktime(".len());
    assert_eq!(found(&row), None);
    let sum_of = |ones: usize| found(&format!("$a = mktime({}1);", "1 + ".repeat(ones)));
    assert_eq!(sum_of(50), call("mktime", Clock));
    assert_eq!(sum_of(60_000), None);
}

/// This is how PHP code makes a CSV text.
#[test]
fn fopen_is_fine_where_no_file_is() {
    let csv = |path: &str, mode: &str| {
        let code = format!(
            "$out = fopen({path}, {mode});\nfputcsv($out, ['Task', 'Due']);\nfclose($out);"
        );
        found(&code)
    };
    for (path, mode) in [
        ("'php://output'", "'w'"),
        ("\"php://memory\"", "'w+'"),
        ("'php://temp'", "'a+'"),
        ("'php://temp/maxmemory:1048576'", "'x+'"),
        // PHP takes them like this, too.
        ("'PHP://Output'", "'c'"),
    ] {
        assert_eq!(csv(path, mode), None, "{path}");
    }
    for path in [
        // This one writes a file.
        "'php://filter/write=string.toupper/resource=/tmp/tasks'",
        "'/tmp/php://memory'",
        // It could be the one with the filter.
        "'php://' . $place",
    ] {
        assert_eq!(csv(path, "'w'"), call("fopen", Keeps), "{path}");
    }
    // These two stay on the list, wherever they write.
    for name in ["fwrite", "fputs"] {
        let code = format!("$out = fopen('php://memory', 'w+');\n{name}($out, 'Task');");
        assert_eq!(found(&code), call(name, Keeps), "{code}");
    }
}

#[test]
fn a_fixed_format_leaves_nothing_to_the_clock() {
    for (maker, name) in [
        ("DateTime::createFromFormat", "createFromFormat"),
        (r"\DateTimeImmutable::createFromFormat", "createFromFormat"),
        ("date_create_from_format", "date_create_from_format"),
        (
            "date_create_immutable_from_format",
            "date_create_immutable_from_format",
        ),
    ] {
        for format in [
            "'Y-m-d'",
            "'d.m.Y'",
            "\"j F Y\"",
            "'Y-m-d P'",
            // The day is the one of today.
            "'H:i'",
            "'Y-m H:i'",
            "'m-d H:i'",
            // These are only letters.
            r"'Y-m-d \H'",
            r"'Y-m-d\!'",
            "''",
        ] {
            let code = format!("$a = {maker}({format}, $text);");
            assert_eq!(found(&code), call(name, Format), "{code}");
        }
        for format in [
            "'!Y-m-d'",
            "'Y-m-d|'",
            "'!H:i'",
            r"'Y-m-d\TH:i'",
            r"'!Y-m-d\TH:i:s\Z'",
            "'j.n.y G:i'",
            "'D, d M Y h:i A'",
            "'U'",
            // Nobody can tell here.
            "$format",
            "DATE_ATOM",
            "'Y-m-d' . $rest",
        ] {
            let code = format!("$a = {maker}({format}, $text);");
            assert_eq!(found(&code), None, "{code}");
        }
    }
}

/// Without its end, a text or a comment goes on to the end of the file. PHP refuses such a file later, and says why.
#[test]
fn a_broken_file_says_nothing_wrong() {
    for open in [
        "echo 'It is time (UTC);",
        "echo \"It is time (UTC);",
        "echo 'time();\\",
        "echo <<<TEXT\ntime();",
        "echo <<<'TEXT'\ntime();",
        "/* time();",
    ] {
        assert_eq!(found(open), None, "{open}");
        let after_a_call = format!("time();\n{open}");
        assert_eq!(found(&after_a_call), call("time", Clock), "{open}");
    }
}

/// Every file of a release of the class app.
fn class_app(name: &str) -> Vec<SourceFile> {
    let root = root().join("guests").join(name);
    let mut files = vec![];
    for folder in ["lib", "pages", "public"] {
        for entry in fs::read_dir(root.join(folder)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            files.push(SourceFile {
                path: FilePath::new(format!("{folder}/{name}")).unwrap(),
                content: fs::read(entry.path()).unwrap(),
            });
        }
    }
    files
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Wherever a file without such a call is cut off, also inside of a letter, nothing is found, and nothing panics.
#[test]
fn a_file_can_end_anywhere() {
    let mut texts = "<?php\n$a = new DateTimeImmutable($now);\nstrtotime('2026-12-24');\n\
         DateTime::createFromFormat('Y-m-d|', $a);\nmktime(0, 0, 0, 3, 7, 2019);\n\
         fopen('php://memory', 'w+');\necho 'ă', <<<TEXT\ntime (UTC)\nTEXT, \
         \"{$a['x']} time (UTC)\"; // time() ?>\n<?= '\\'time()' /* time() */ ?>\n"
        .as_bytes()
        .to_vec();
    let app = class_app("class-app");
    let of_the_app = |file: &&SourceFile| file.path.as_str() == "pages/new-assignment.php";
    texts.extend_from_slice(&app.iter().find(of_the_app).unwrap().content);
    for end in 0..=texts.len() {
        let mut page = file(PAGE, "");
        page.content = texts[..end].to_vec();
        assert_eq!(no_forbidden_call(&[], &[page]), Ok(()), "cut at {end}");
    }
}

/// Every text out of three of these pieces. Whatever is found in it has a name of the list.
#[test]
fn no_text_is_too_odd() {
    let pieces = [
        "<?php ",
        "<?=",
        "?>",
        "'",
        "\"",
        "\\",
        "<<<A\n",
        "A",
        "/*",
        "*/",
        "//",
        "#",
        "\n",
        "time(",
        "mktime(",
        "new DateTime",
        "date_create_from_format('",
        "(",
        ")",
        ",",
        "$",
        "{",
        "ș",
        "\u{0}",
    ];
    for first in pieces {
        for second in pieces {
            for third in pieces {
                let code = [first, second, third].concat();
                if let Some((name, _)) = found(&code) {
                    let names = ["time", "mktime", "new DateTime", "date_create_from_format"];
                    assert!(names.contains(&name.as_str()), "{code}: {name}");
                }
            }
        }
    }
}

/// The three wishes of the demo, and all changes of first test 2 that are kept.
#[test]
fn no_stored_answer_of_the_ai_has_such_a_call() {
    let recorded = root().join("crates/wishes/src/build/tests/recorded");
    let recorded = (1..=3).map(|wish| recorded.join(format!("wish-{wish}-code.txt")));
    let tested = (1..=10).flat_map(|wish| {
        let wish = root().join(format!("evidence/first-test-2/run/wish-{wish:02}"));
        ["build-1", "build-2", "move"].map(|what| wish.join(what).join("change.txt"))
    });
    let answers: Vec<_> = recorded
        .chain(tested.filter(|path| path.exists()))
        .collect();
    assert_eq!(answers.len(), 3 + 25);

    let apps = ["class-app", "class-app-v2"].map(class_app);
    for path in answers {
        let change = parse(&fs::read_to_string(&path).unwrap()).unwrap();
        let changed = |app: &Vec<SourceFile>| apply(app, change.as_slice()).ok();
        let mut fits = apps
            .iter()
            .filter_map(|app| Some((app, changed(app)?)))
            .peekable();
        assert!(fits.peek().is_some(), "{path:?} fits no release");
        for (app, after) in fits {
            assert_eq!(no_forbidden_call(app, &after), Ok(()), "{path:?}");
        }
    }
    // Nor has the app itself, in both releases.
    for app in &apps {
        assert_eq!(no_forbidden_call(&[], app), Ok(()));
    }
}

/// The AI reads this with its next try. Nothing else of the code is in it.
#[test]
fn the_reason_names_the_call_and_the_file_and_what_to_use() {
    for (code, sentence) in [
        (
            r"echo \DATE('j F');",
            "`date()` in pages/week.php: the app has no clock of its own. Use `$me['now']`.",
        ),
        (
            "$a = new DateTime('tomorrow');",
            "`new DateTime()` in pages/week.php: the app has no clock of its own. Use `$me['now']`, or a text that begins with a whole date, such as 2026-12-24.",
        ),
        (
            "$a = DateTime::createFromFormat('Y-m-d', $due);",
            "`createFromFormat()` in pages/week.php: what the format leaves out comes from the clock. Begin the format with `!`, as in `!Y-m-d`.",
        ),
        (
            "$a = random_int(1, 6);",
            "`random_int()` in pages/week.php: the app has no random numbers. Choose by the data, for example by an ID.",
        ),
        (
            "session_start();",
            "`session_start()` in pages/week.php: the app keeps nothing itself and connects to nothing. Everything goes through `$api`, such as `$api->saveExtra()`.",
        ),
        (
            "sleep(1);",
            "`sleep()` in pages/week.php: a page has to answer at once. Leave it out.",
        ),
    ] {
        let after = [file(PAGE, &format!("<?php\n{code}\n"))];
        let reason = no_forbidden_call(&[], &after).map_err(|error| error.to_string());
        assert_eq!(reason, Err(sentence.to_owned()), "{code}");
    }

    // The first one, by the file and then by its place there.
    let after = [
        file("lib/dice.php", "<?php\n$a = 1;\nrand();\ntime();\n"),
        file(PAGE, "<?php\ndate();\n"),
    ];
    let first = no_forbidden_call(&[], &after).map_err(|error| (error.call, error.file));
    let dice = FilePath::new("lib/dice.php").unwrap();
    assert_eq!(first, Err(("rand".to_owned(), dice)));
}
