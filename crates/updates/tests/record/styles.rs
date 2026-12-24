//! The style files of a page. The page only links them, so what they do shows nowhere else.

use crate::site::*;
use serde_json::json;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_updates::compare::{NoPage, RunState};

fn linked(address: &str) -> String {
    format!("<link rel=\"stylesheet\" href=\"{address}\">")
}

/// The files that are recorded with a page in the folder `/pages`, by their address.
fn files_of(main: &str, files: &[(&str, Reply)]) -> Vec<String> {
    let stage = stage(json!([{"open": "/pages/one"}]));
    stage.all("GET /pages/one", html(main));
    for (address, file) in files {
        stage.all(&format!("GET {address}"), file.clone());
    }
    let input = stage.records();
    let styles = &step(&input.b_plus, 1).styles;
    assert!(
        five(&input)
            .iter()
            .all(|run| step(run, 1).styles == *styles)
    );
    let asked = stage.asked(B_PLUS);
    for address in styles.keys() {
        let what = format!("GET {address}");
        assert_eq!(
            asked.iter().filter(|asked| **asked == what).count(),
            1,
            "{address} twice"
        );
    }
    styles.keys().cloned().collect()
}

/// Every way in which a page can name a file, and every way in which a file can name another.
#[test]
fn every_style_file_of_a_page_is_found() {
    let (one, two) = ("/pages/one.css", "/two.css");
    for main in [
        linked("one.css"),
        linked("/pages/one.css#top"),
        linked("one.css") + &linked("/pages/one.css"),
        "<LINK HREF=one.css REL='alternate StyleSheet'>".to_owned(),
        "<style>@import 'one.css';</style>".to_owned(),
    ] {
        let found = files_of(&main, &[(one, css("p { margin: 0 }"))]);
        assert_eq!(found, [one], "{main}");
    }
    for import in [
        "@import \"/two.css\";",
        "@import '../two.css';",
        "@import url(/two.css);",
        "@import url( \"/two.css\" ) screen;",
        "@IMPORT URL('/two.css');",
        "@import/**/\"/two.css\"",
        "/* first */ @charset \"utf-8\"; @import \"/two.css\" layer(a);",
        "@import \"/none.css\"; @import \"/two.css\";",
        "@layer a; @import url(/two.css); p { margin: 0 }",
        "@import url(\"/two.css\") supports(display: grid) print;",
        // Escaped letters are the same letters.
        "@\\69mport \"/two.css\";",
        "@import \"/tw\\6f.css\";",
    ] {
        let files = [(one, css(import)), (two, css("@import 'pages/one.css';"))];
        let found = files_of(&linked("one.css"), &files);
        assert_eq!(found, [one, two], "{import}");
    }
}

/// Those that a browser would not use. A page whose file is gone looks as if it had none.
#[test]
fn a_file_that_a_browser_would_not_use_is_not_there() {
    let good = || css("p { margin: 0 }");
    let not_shown = VisitError::NotShown {
        why: "a header is there twice".to_owned(),
    };
    for (main, reply) in [
        (
            linked("/one.css"),
            with_status(404, "There is no such page"),
        ),
        (linked("/one.css"), file(500, "text/css", "p { margin: 0 }")),
        (
            linked("/one.css"),
            file(200, "text/html", "p { margin: 0 }"),
        ),
        (linked("/one.css"), fails(not_shown)),
        (linked("https://elsewhere.test/one.css"), good()),
        ("<link rel=\"icon\" href=\"/one.css\">".to_owned(), good()),
        ("<link rel=\"stylesheet\">".to_owned(), good()),
        ("<p>@import '/one.css';</p>".to_owned(), good()),
    ] {
        assert_eq!(files_of(&main, &[("/one.css", reply)]), [""; 0], "{main}");
    }
    let kind = file(204, "TEXT/CSS;charset=latin1", "");
    assert_eq!(
        files_of(&linked("/one.css"), &[("/one.css", kind)]),
        ["/one.css"]
    );
}

/// With every byte, by the name that the page gives it. Each world has its own.
#[test]
fn a_style_file_is_recorded_whole() {
    let stage = stage(json!([{"open": "/"}]));
    stage.all("GET /", html(&linked("/app.css?v=2")));
    stage.all("GET /app.css?v=2", redirect(302, "/files/real.css"));
    for world in 0..5 {
        let mut bytes = format!("p {{ margin: {world}px }} @import 'next.css'; /* ").into_bytes();
        bytes.extend([0xff, 0xfe, 0x00]);
        stage.at(world, "GET /files/real.css", css(bytes));
        stage.at(world, "GET /files/next.css", css("h1 { color: red }\n"));
    }
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        let styles = &step(run, 1).styles;
        assert_eq!(styles.len(), 2);
        let first = &styles["/app.css?v=2"];
        assert!(first.starts_with(format!("p {{ margin: {world}px }}").as_bytes()));
        assert!(first.ends_with(&[0xff, 0xfe, 0x00]));
        // It stands beside the file that was sent in the end.
        assert_eq!(styles["/files/next.css"], b"h1 { color: red }\n");
    }
}

/// As a browser asks for them. Otherwise each one would use up a form ID of this person.
#[test]
fn a_style_file_is_asked_for_as_a_part_of_the_page() {
    let mut stage = stage(json!([]));
    stage.check = check(&[("teacher-1", json!([{"open": "/"}]))]);
    stage.all("GET /", html(&linked("/app.css")));
    stage.all("GET /app.css", css("@import '/more.css';"));
    stage.all("GET /more.css", css(""));
    stage.records();
    let is_style =
        |seen: &Seen| seen.headers == [("sec-fetch-dest".to_owned(), "style".to_owned())];
    let seen = stage.seen();
    assert!(seen.iter().all(|seen| seen.person == "teacher-1"));
    assert_eq!(seen.iter().filter(|seen| is_style(seen)).count(), 10);
    let pages = seen.iter().filter(|seen| seen.what == "GET /");
    assert!(pages.clone().count() == 5 && pages.clone().all(|seen| seen.headers.is_empty()));
}

/// A version could save something while it sends its styles, and nobody would look there.
#[test]
fn what_a_version_does_while_it_sends_a_style_file_counts() {
    let stage = stage(json!([{"open": "/"}]));
    stage.all("GET /", html(&linked("/app.css")).with(&["me.get"]));
    stage.all(
        "GET /app.css",
        css("@import '/more.css';").with(&["extras.put"]),
    );
    stage.all(
        "GET /more.css",
        with_status(404, "").with(&["extras.refused"]),
    );
    for run in five(&stage.records()) {
        assert_eq!(
            operations(step(run, 1)),
            ["me.get", "extras.put", "extras.refused"]
        );
    }
}

/// A page that comes in a world where the step can't be done has its styles, too.
#[test]
fn every_page_has_its_styles() {
    let follow = json!({"follow": {"link": "Steps"}});
    let stage = stage(json!([{"open": "/"}, follow]));
    stage.all("GET /", html(""));
    stage.at(A_PLUS, "GET /", html("<a href=\"/steps\">Steps</a>"));
    stage.all("GET /steps", redirect(303, "/end"));
    stage.all("GET /end", with_status(404, &linked("/app.css")));
    stage.all("GET /app.css", css("p { margin: 0 }"));
    for run in five(&stage.records()) {
        assert!(step(run, 2).styles.contains_key("/app.css"));
    }
}

/// The page was here, and it is still not known what the version did after it.
#[test]
fn a_style_file_that_does_not_come_is_the_outcome_of_the_step() {
    let of_file = |reply: Reply| {
        let stage = stage(json!([{"open": "/"}, {"open": "/last"}]));
        stage.all("GET /", html(&linked("/app.css")).with(&["me.get"]));
        stage.all("GET /app.css", css(""));
        stage.all("GET /last", html(""));
        stage.at(B_PLUS, "GET /app.css", reply);
        (stage.tries(), stage)
    };
    let (input, stage) = of_file(fails(DialError::NoAnswer {
        why: "it hung up".to_owned(),
    }));
    let input = input.unwrap();
    let its = step(&input.b_plus, 1);
    assert_eq!(no_page(its), Some(NoPage::NoAnswer));
    assert_eq!(its.address, "/app.css", "where nobody answered");
    assert_eq!(operations(its), ["me.get"]);
    assert_eq!(input.b_plus.state, RunState::CutOff);
    assert_eq!(stage.asked(B_PLUS).len(), 2);
    assert_eq!(input.b.state, RunState::Complete);

    let (input, _) = of_file(fails(DialError::TooLarge));
    let input = input.unwrap();
    assert!(is_too_much(step(&input.b_plus, 1)));
    assert_eq!(step(&input.b_plus, 1).address, "/");
    assert_eq!(operations(step(&input.b_plus, 1)), ["me.get"]);
    assert_eq!(input.b_plus.state, RunState::Complete);

    let (input, _) = of_file(fails(VisitError::NotATest));
    let input = input.unwrap();
    assert_eq!(input.b_plus.state, RunState::Missing);

    let full = StoreError::Failed {
        why: "the disk is full".to_owned(),
    };
    let (input, _) = of_file(fails(full));
    assert!(matches!(
        input,
        Err(CheckError::Visit(VisitError::Store(_)))
    ));
}

/// Files that name each other come to an end. A page with more files than allowed is too much, and that is
/// the version's fault if only its page is.
#[test]
fn a_page_has_a_limited_number_of_files() {
    for (files, is_over) in [(3, false), (4, true)] {
        for in_a_chain in [true, false] {
            let mut stage = stage(json!([{"open": "/"}, {"open": "/last"}]));
            stage.limits.styles = 3;
            stage.all("GET /last", html(""));
            stage.all("GET /", html(""));
            let links: Vec<_> = (1..=files)
                .map(|number| linked(&format!("/{number}.css")))
                .collect();
            stage.at(
                B_PLUS,
                "GET /",
                html(if in_a_chain { &links[0] } else { "" }),
            );
            if !in_a_chain {
                stage.at(B_PLUS, "GET /", html(&links.concat()));
            }
            for number in 1..=files {
                let next = if in_a_chain && number < files {
                    number + 1
                } else {
                    1
                };
                let text = format!("@import '/{next}.css';");
                stage.at(B_PLUS, &format!("GET /{number}.css"), css(text));
            }
            let input = stage.records();
            assert_eq!(
                is_too_much(step(&input.b_plus, 1)),
                is_over,
                "{files} {in_a_chain}"
            );
            assert_eq!(input.b_plus.state, RunState::Complete);
            assert!(stage.asked(B_PLUS).len() <= 5, "it stops at the limit");
            if !is_over {
                assert_eq!(step(&input.b_plus, 1).styles.len(), 3);
            }
        }
    }
}
