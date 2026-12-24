//! The program against a small fake of the development router, which notes every request.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

type Asked = Arc<Mutex<Vec<String>>>;

const FORM: &str = "<main><form method=\"post\" action=\"/send\"><input type=\"hidden\" name=\"_form_id\" value=\"f1\">\
    <label>Message <textarea name=\"m\"></textarea></label><button>Send message</button></form></main>";

fn answer(request: &str) -> (&'static str, &'static str, String) {
    match request {
        "GET /__dev/as/pupil-1" => (
            "303 See Other",
            "Set-Cookie: classapp-dev=abc; Path=/; HttpOnly\r\nLocation: /",
            String::new(),
        ),
        "GET /messages" => ("200 OK", "X: 1", FORM.to_owned()),
        "POST /send" => ("303 See Other", "Location: /sent", String::new()),
        "GET /sent" => ("201 Created", "X: 1", "<main>Saved</main>".to_owned()),
        "GET /__test/state" => {
            let record = |family, person, done| json!({"family": family, "person": person, "key": "step-1", "value": {"done": done}});
            let extras = [
                record("family-steps", "pupil-2", false),
                record("family-other", "pupil-1", false),
                record("family-steps", "pupil-1", true),
            ];
            (
                "200 OK",
                "X: 1",
                json!({"seed": {"extras": extras}, "trace": []}).to_string(),
            )
        }
        _ => ("403 Forbidden", "X: 1", String::new()),
    }
}

/// Notes the request with the headers that matter, and answers it.
fn serve(stream: TcpStream, asked: &Asked) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        lines.push(line.trim_end().to_owned());
    }
    let header = |name: &str| {
        let mut found = lines.iter().filter_map(|line| line.split_once(": "));
        found
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_owned())
    };
    let length = header("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let first = lines
        .first()
        .map_or("", |line| line.trim_end_matches(" HTTP/1.1"));
    let same_origin = header("origin") == header("host").map(|host| format!("http://{host}"));
    let mut note = format!("{first} cookie={}", header("cookie").unwrap_or_default());
    if first.starts_with("POST") {
        let kind = header("content-type").unwrap_or_default();
        note += &format!(
            " same-origin={same_origin} {kind} {}",
            String::from_utf8_lossy(&body)
        );
    }
    asked
        .lock()
        .map_err(|_| std::io::ErrorKind::Other)?
        .push(note);
    let (status, headers, page) = answer(first);
    let length = page.len();
    write!(
        reader.get_mut(),
        "HTTP/1.0 {status}\r\n{headers}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{page}"
    )
}

/// The address of the fake router, and what it was asked.
fn router() -> std::io::Result<(String, Asked)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let asked = Asked::default();
    let notes = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = serve(stream, &notes);
        }
    });
    Ok((address, asked))
}

fn run(name: &str, check: &Value, address: &str) -> std::io::Result<Output> {
    let file = std::env::temp_dir().join(format!("ft2-runner-{}-{name}.json", std::process::id()));
    std::fs::write(&file, check.to_string())?;
    let done = Command::new(env!("CARGO_BIN_EXE_ft2-runner"))
        .arg(&file)
        .arg(address)
        .output();
    std::fs::remove_file(&file)?;
    done
}

fn check(person: &str, steps: Value) -> Value {
    let record = json!({"name": "step", "key_pattern": "step-{n}", "meaning": "This step is done.", "example": {"done": true}});
    json!({"version": 1, "names": {"links": [], "headings": [], "labels": [], "records": [record]}, "scenes": [{"as": person, "steps": steps}]})
}

fn text(expected: &str) -> Value {
    json!({"expect_text": {"target": {"page": true}, "contains": expected}})
}

#[test]
fn it_goes_through_the_pages_as_one_person_and_tells_every_step() {
    let (address, asked) = router().unwrap();
    let steps = json!([
        {"open": "/messages"},
        {"submit": {"form": {"label": "Send message"}, "fields": [{"label": "Message", "value": "Hello & bye"}]}},
        text("Saved"),
        {"expect_status": 200},
        {"expect_record": {"record": "step", "parameters": {"n": 1}, "equals": {"done": true}}},
        {"follow": {"link": "Assignments"}},
        text("Saved"),
    ]);
    let done = run("pages", &check("pupil-1", steps), &address).unwrap();
    assert_eq!(
        done.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );

    let failure = |step: u8, operation: &str, reason: &str| {
        json!({"scene": 1, "step": step, "operation": operation, "result": "failed", "failure": {
            "version": 1, "scene": 1, "step": step, "operation": operation, "reason": reason,
            "observed": {"path": "/sent", "status": 201, "text": "Saved", "truncated": false}}})
    };
    let expected = json!([
        {"scene": 1, "step": 1, "operation": "open", "result": "passed"},
        {"scene": 1, "step": 2, "operation": "submit", "result": "passed"},
        {"scene": 1, "step": 3, "operation": "expect_text", "result": "passed"},
        failure(4, "expect_status", "expectation_failed"),
        {"scene": 1, "step": 5, "operation": "expect_record", "result": "passed"},
        failure(6, "follow", "not_found"),
        {"scene": 1, "step": 7, "operation": "expect_text", "result": "not_reached"},
    ]);
    assert_eq!(
        serde_json::from_slice::<Value>(&done.stdout).unwrap(),
        expected
    );

    let cookie = "cookie=classapp-dev=abc";
    let expected = [
        "GET /__dev/as/pupil-1 cookie=".to_owned(),
        format!("GET /messages {cookie}"),
        format!(
            "POST /send {cookie} same-origin=true application/x-www-form-urlencoded _form_id=f1&m=Hello+%26+bye"
        ),
        format!("GET /sent {cookie}"),
        "GET /__test/state cookie=".to_owned(),
    ];
    assert_eq!(*asked.lock().unwrap(), expected);
}

#[test]
fn a_check_that_breaks_a_rule_ends_with_1_and_asks_nothing() {
    let (address, asked) = router().unwrap();
    let steps = json!([{"open": "/messages"}, {"expect_field": {"label": "Due date and time", "value": ""}}]);
    let undeclared = check("pupil-1", steps);
    for (name, wrong) in [("undeclared", &undeclared), ("empty", &json!({}))] {
        let done = run(name, wrong, &address).unwrap();
        assert_eq!(
            (done.status.code(), done.stdout.len()),
            (Some(1), 0),
            "{name}"
        );
        assert!(!done.stderr.is_empty(), "{name}");
    }
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn trouble_of_our_own_ends_with_2_and_is_no_failed_step() {
    let steps = || json!([{"open": "/messages"}, text("Saved")]);
    let (address, _) = router().unwrap();
    let refused = run("refused", &check("pupil-2", steps()), &address).unwrap();
    let nobody = run("nobody", &check("pupil-1", steps()), "http://127.0.0.1:1").unwrap();
    for done in [refused, nobody] {
        assert_eq!((done.status.code(), done.stdout.len()), (Some(2), 0));
        assert!(!done.stderr.is_empty());
    }
}
