//! The people of the live runs (`golden-2-live.sh`) against a small server, so without virtax: what they write down
//! about the pages that they got. The checks at the end of a run believe these files.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "golden_2/live/owner.rs"]
mod owner;
#[path = "golden_2/live/planted.rs"]
mod planted;
#[allow(dead_code)]
#[path = "copy_switch/live/savers.rs"]
mod savers;
#[allow(dead_code)]
#[path = "golden_2/live/seen.rs"]
mod seen;

/// Only who they are. The real ones put the wishes into a database on virtax.
mod wishes {
    pub struct Wish {
        pub author: &'static str,
    }
    pub const MISSED: Wish = Wish {
        author: "teacher-1",
    };
    pub const WEEK: Wish = Wish { author: "parent-2" };
    pub const PUT_AWAY: Wish = Wish { author: "parent-1" };
    pub const HANDED_IN: Wish = Wish { author: "pupil-3" };
}

use control::frame::{FORM_ID, Pages, SIGN_IN};
use control::manage::updates::{
    FINE, FINE_UNSEEN, HAVE_READ, LOOK, NO_PAGE, NOT_FINE, OR_IN_PIECES, UPDATES, VERSION,
    WHAT_ELSE,
};
use control::router::{GivenBack, OurPage, OurPages, Typed};
use owner::Presses;
use savers::Group;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TEXT: &str = "save-pupil-1-1";

fn answer(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{headers}content-type: text/html\r\n\r\n{body}")
}

/// The page with the messages of the app, as far as people read it.
fn messages() -> String {
    let body = format!(
        "<html><head><link rel=\"stylesheet\" href=\"/app.css\"></head><nav><a href=\"/missed-deadlines\"></a><a href=\"/this-week\"></a></nav><ul><li>{TEXT}<form>\
         <input name=\"_form_id\" value=\"1\"><input name=\"message\" value=\"7\"></form></li></ul>\
         <form><input name=\"_form_id\" value=\"2\"><select name=\"to\"><option value=\"\"><option value=\"a\">\
         </select><select name=\"about_pupil\"><option value=\"b\"></select></form></html>"
    );
    answer("200 OK", "", &body)
}

fn broken(status: &str) -> String {
    answer(status, "", "<title>It broke</title>")
}

/// The sign-in, the page around the app, and the app.
fn usual(line: &str, cookie: &str, port: u16) -> String {
    match line {
        // The app has an address and a cookie of its own.
        "GET /" if cookie == "view=1" => messages(),
        "GET /" if cookie.is_empty() => answer(
            "200 OK",
            "set-cookie: browser=1; Path=/\r\n",
            "<input name=\"_form_id\" value=\"0\">",
        ),
        "GET /" => {
            let frame = format!("<iframe src=\"http://view.localhost:{port}/enter\">");
            answer("200 OK", "", &frame)
        }
        "GET /enter" => answer("303 See Other", "set-cookie: view=1; Path=/\r\n", ""),
        "GET /app.css" => "HTTP/1.1 200 OK\r\ncontent-type: text/css\r\n\r\nnav{}".to_owned(),
        "POST /messages" => answer("303 See Other", "", ""),
        _ if line.starts_with("POST ") => {
            answer("303 See Other", "set-cookie: session=1; Path=/\r\n", "")
        }
        _ => messages(),
    }
}

/// `says` gets each request, such as "GET /messages", before the usual answer. An empty one: no answer at all.
async fn serves(says: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> SocketAddr {
    serves_forms(move |line, _| says(line)).await
}

/// The same, and `says` gets the form that was sent too.
async fn serves_forms(
    says: impl Fn(&str, &str) -> Option<String> + Send + Sync + 'static,
) -> SocketAddr {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = door.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = door.accept().await.unwrap();
            let mut request = Vec::new();
            loop {
                stream.read_buf(&mut request).await.unwrap();
                let text = String::from_utf8_lossy(&request);
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = savers::between(head, "Content-Length: ", "\r\n").unwrap();
                if body.len() >= length.parse().unwrap() {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&request);
            let line = text.split(" HTTP/1.1").next().unwrap();
            let cookie = savers::between(&text, "Cookie: ", "\r\n").unwrap();
            let (_, form) = text.split_once("\r\n\r\n").unwrap();
            let answer = says(line, form).unwrap_or_else(|| usual(line, cookie, address.port()));
            // Whoever asked may be gone.
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    address
}

/// These answers to one kind of request, one after the other, and then the usual one.
fn first(wanted: &'static str, mut answers: Vec<String>) -> impl Fn(&str) -> Option<String> {
    answers.reverse();
    let answers = Mutex::new(answers);
    move |line| (line == wanted).then(|| answers.lock().unwrap().pop())?
}

/// A folder of its own for each test. It goes when the test ends.
struct Files(PathBuf);

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Files {
    fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("live-people-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn saves(&self) -> String {
        self.path("saves").to_str().unwrap().to_owned()
    }

    /// Without the times: who, and what it was.
    fn got(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.path("got")).unwrap_or_default();
        let lines = text.lines().map(|line| {
            let words: Vec<_> = line.splitn(3, ' ').collect();
            let (asked, had): (u128, u128) = (words[0].parse().unwrap(), words[1].parse().unwrap());
            assert!(asked <= had, "{line}");
            words[2].to_owned()
        });
        lines.collect()
    }

    fn looks(&self) -> Vec<serde_json::Value> {
        let text = std::fs::read_to_string(self.path("looks")).unwrap_or_default();
        let lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
        lines.collect()
    }

    /// Each save that was answered with "saved" has a look that was asked for later.
    fn assert_later_looks(&self) {
        let saves = std::fs::read_to_string(self.path("saves")).unwrap();
        let mut saved = 0;
        for line in saves.lines().filter(|line| line.ends_with(" saved")) {
            let had: u64 = line.split(' ').nth(1).unwrap().parse().unwrap();
            let looks = self.looks();
            let later = looks
                .iter()
                .any(|look| look["asked"].as_u64().unwrap() > had);
            assert!(later, "{line}: {looks:?}");
            saved += 1;
        }
        assert!(saved > 0, "nothing was saved: {saves}");
    }
}

fn one_pupil(saves: usize) -> Group {
    Group {
        people: vec!["pupil-1".to_owned()],
        at_once: 1,
        from: 1,
        to: saves,
        pause: Duration::ZERO,
        last_look: Duration::from_secs(60),
    }
}

/// Saves until everybody has sent all of theirs, or was told to stop.
async fn save(server: SocketAddr, files: &Files, group: Group) {
    let (server, file) = (server, files.saves());
    let saving = tokio::spawn(async move { savers::save(server, &file, group).await });
    // Without anybody left to take over, the program ends with an error. That is about long runs.
    let _ = saving.await;
}

#[tokio::test]
async fn whatever_came_instead_of_a_page_is_written_down() {
    let files = Files::new();
    let ours = OurPage::Updating { typed: None };
    let ours = String::from_utf8(Pages.html(&ours)).unwrap();
    let slow = Pages.html(&OurPage::SlowData { loads_again: true });
    let slow = String::from_utf8(slow).unwrap();
    let cut_off = messages().replace("</html>", "");
    let answers = vec![
        broken("502 Bad Gateway"),
        cut_off,
        String::new(),
        answer("503 Service Unavailable", "", &ours),
        answer("503 Service Unavailable", "", &slow),
    ];
    let server = serves(first("GET /messages", answers)).await;
    save(server, &files, one_pupil(1)).await;
    let expected = [
        "pupil-1 broken 502 It broke",
        "pupil-1 broken cut-off",
        "pupil-1 broken no-answer",
        "pupil-1 asked-to-wait 503",
        "pupil-1 told-it-is-slow 503",
    ];
    assert_eq!(files.got(), expected);
    files.assert_later_looks();
}

#[tokio::test]
async fn whatever_came_instead_of_an_answer_to_a_save_is_written_down() {
    let files = Files::new();
    let given_back = OurPage::GivenBack {
        why: GivenBack::AppUpdated,
        typed: Typed(vec![]),
    };
    let given_back = String::from_utf8(Pages.html(&given_back)).unwrap();
    let refused = String::from_utf8(Pages.html(&OurPage::Refused)).unwrap();
    let answers = vec![
        broken("500 Internal Server Error"),
        String::new(),
        answer("409 Conflict", "", &given_back),
        answer("403 Forbidden", "", &refused),
    ];
    let server = serves(first("POST /messages", answers)).await;
    save(server, &files, one_pupil(5)).await;
    let expected = [
        "pupil-1 broken 500 It broke",
        "pupil-1 broken no-answer",
        "pupil-1 given-back 409",
        "pupil-1 refused 403 This is not allowed",
    ];
    assert_eq!(files.got(), expected);
    files.assert_later_looks();
}

/// Their pause of an hour doesn't count while the switch keeps everybody out.
#[tokio::test]
async fn while_the_file_quick_is_there_nobody_makes_their_long_pause() {
    let files = Files::new();
    std::fs::write(files.path("saves.quick"), "").unwrap();
    let server = serves(|_| None).await;
    let group = Group {
        pause: Duration::from_secs(3600),
        ..one_pupil(3)
    };
    let saving = save(server, &files, group);
    let in_time = tokio::time::timeout(Duration::from_secs(60), saving).await;
    assert!(in_time.is_ok(), "they made their long pause");
    let saves = std::fs::read_to_string(files.path("saves")).unwrap();
    assert_eq!(saves.lines().count(), 3, "{saves}");
}

/// The stop comes with the answer to the save, and the page after it is broken a few times.
#[tokio::test]
async fn whoever_is_told_to_stop_still_looks_at_the_page_after_their_last_save() {
    let files = Files::new();
    let stop = files.path("saves.stop");
    let left = Arc::new(Mutex::new(0));
    let server = serves(move |line| {
        let mut left = left.lock().unwrap();
        if line == "POST /messages" {
            std::fs::write(&stop, "").unwrap();
            *left = 3;
        } else if line == "GET /messages" && *left > 0 {
            *left -= 1;
            return Some(broken("502 Bad Gateway"));
        }
        None
    })
    .await;
    savers::save(server, &files.saves(), one_pupil(40)).await;
    assert_eq!(files.got().len(), 3);
    files.assert_later_looks();
}

#[tokio::test]
async fn a_page_that_never_comes_after_the_stop_ends_the_run() {
    let files = Files::new();
    let stop = files.path("saves.stop");
    let saved = Mutex::new(false);
    let server = serves(move |line| {
        let mut saved = saved.lock().unwrap();
        if line == "POST /messages" {
            std::fs::write(&stop, "").unwrap();
            *saved = true;
        }
        (line == "GET /messages" && *saved).then(|| broken("502 Bad Gateway"))
    })
    .await;
    let file = files.saves();
    let group = Group {
        last_look: Duration::from_millis(1),
        ..one_pupil(40)
    };
    let ended = tokio::spawn(async move { savers::save(server, &file, group).await }).await;
    assert!(ended.is_err(), "a run without this look proves nothing");
}

/// Also if the answer got lost: the message can be away from then on, and a checker has to know it.
#[tokio::test]
async fn that_a_message_was_put_away_is_written_down_whatever_the_answer_was() {
    for (says, wanted) in [
        (None, "put away"),
        (Some(broken("502 Bad Gateway")), "not put away"),
        (Some(String::new()), "not put away"),
    ] {
        let files = Files::new();
        let server = serves(first("POST /messages", says.into_iter().collect())).await;
        assert_eq!(seen::put_away(server, &files.saves(), TEXT).await, wanted);
        let looks = files.looks();
        assert_eq!(looks.len(), 1, "{wanted}");
        assert_eq!(
            (&looks[0]["who"], &looks[0]["away"]),
            (&"parent-1".into(), &TEXT.into())
        );
    }
}

#[tokio::test]
async fn the_page_and_the_style_sheet_of_each_person_are_kept_or_the_check_says_whose_are_not() {
    let files = Files::new();
    let server = serves(|_| None).await;
    let expected = [
        "kept teacher-1 /missed-deadlines",
        "kept parent-1 /messages",
        "kept parent-2 /this-week",
        "kept pupil-3 /",
        "kept teacher-2 /",
    ];
    assert_eq!(seen::shows(server, &files.0, "before").await, expected);
    for name in ["teacher-1", "parent-1", "parent-2", "pupil-3", "teacher-2"] {
        let read = |end| std::fs::read_to_string(files.path(&format!("{name}-before.{end}")));
        let page = read("html").unwrap();
        assert!(
            page.starts_with("<html>") && page.ends_with("</html>"),
            "{page}"
        );
        assert_eq!(read("css").unwrap(), "nav{}");
    }
    let no_style = first("GET /app.css", vec![broken("404 Not Found")]);
    let no_page = first("GET /this-week", vec![broken("502 Bad Gateway")]);
    let server = serves(move |line| no_style(line).or_else(|| no_page(line))).await;
    let lines = seen::shows(server, &files.0, "after").await;
    assert_eq!(lines[0], "NOT kept teacher-1: /app.css: broken 404");
    assert_eq!(
        lines[2],
        "NOT kept parent-2: /this-week: broken 502 It broke"
    );
    assert!(lines[4].starts_with("kept "), "{lines:?}");
    assert!(!files.path("parent-2-after.html").exists());
}

/// The owner's pages with one question, about the wish `steps`. Gives what they got, and how often they said yes.
async fn owner_is_asked(question: &'static str) -> (Result<Vec<String>, String>, usize) {
    let (lines, [yes, no]) = owner_answers(question, &[], Presses::Program).await;
    assert_eq!(no, 0);
    (lines, yes)
}

/// The same with the wishes that get a no. Gives how often they said yes, and how often no.
async fn owner_answers(
    question: &'static str,
    mistaken: &[&str],
    presses: Presses,
) -> (Result<Vec<String>, String>, [usize; 2]) {
    let pressed = Arc::new([AtomicUsize::new(0), AtomicUsize::new(0)]);
    let count = Arc::clone(&pressed);
    let button = |action: &str| {
        format!("<form action=\"{action}\"><input name=\"{FORM_ID}\" value=\"1\"></form>")
    };
    let server = serves(move |line| {
        let look = format!("{LOOK}?{VERSION}=steps");
        let body = match line {
            "GET /" => button(SIGN_IN),
            "GET /old" => format!("<body><p>{}</p>", "word ".repeat(20)),
            "GET /new" => format!("<body><p>{} {}</p>", savers::NEW, "word ".repeat(20)),
            _ if line == format!("GET {UPDATES}") => format!("<a href=\"{look}\">answer</a>"),
            _ if line == format!("GET {look}") => {
                // As on the real page: only one of the two is there.
                let is_unseen = question.contains(LEFT_OUT);
                let yes = if is_unseen { FINE_UNSEEN } else { FINE };
                format!("{question}{}{}", button(yes), button(NOT_FINE))
            }
            _ if line == format!("POST {FINE}") || line == format!("POST {FINE_UNSEEN}") => {
                count[0].fetch_add(1, Ordering::Relaxed);
                String::new()
            }
            _ if line == format!("POST {NOT_FINE}") => {
                count[1].fetch_add(1, Ordering::Relaxed);
                String::new()
            }
            _ => String::new(),
        };
        Some(answer("200 OK", "", &body))
    })
    .await;
    let lines = owner::answers(server, "teacher-1", mistaken, presses).await;
    let pressed = [0, 1].map(|button: usize| pressed[button].load(Ordering::Relaxed));
    (lines, pressed)
}

const PAIR: &str = "<iframe src=\"http://a.localhost/old\"></iframe><iframe src=\"http://b.localhost/new\"></iframe>";

/// Since #239 a question can be about the check of a wish, without any page to compare.
#[tokio::test]
async fn the_owner_says_yes_to_a_question_without_pages_and_the_line_says_what_was_asked() {
    let title = "<h1>Does this wish come along?</h1>";
    let question = format!("{title}<p>{NO_PAGE}</p>").leak();
    let (lines, yes) = owner_is_asked(question).await;
    let expected = "steps: asked \"Does this wish come along?\", 0 pairs of pages with content";
    let lines = lines.unwrap();
    assert!(
        lines.len() == 1 && lines[0].starts_with(expected),
        "{lines:?}"
    );
    assert_eq!(yes, 1);
}

#[tokio::test]
async fn the_owner_sees_the_pairs_of_a_question_about_a_page() {
    let question = format!("<h1>Is the new page fine?</h1>{PAIR}").leak();
    let (lines, yes) = owner_is_asked(question).await;
    let expected = "steps: asked \"Is the new page fine?\", 1 pairs of pages with content";
    let lines = lines.unwrap();
    assert!(
        lines.len() == 1 && lines[0].starts_with(expected),
        "{lines:?}"
    );
    assert_eq!(yes, 1);
}

const LEFT_OUT: &str = "<p>No room.</p><ul><li>journey check, step 9</li></ul>";

/// The page has another yes then, and the line has to say so: the bar of the run is that nothing is left out.
#[tokio::test]
async fn if_something_was_not_shown_the_owner_presses_the_other_yes_and_the_line_names_it() {
    let question =
        format!("<h1>Is the new page fine?</h1>{PAIR}<h2>{WHAT_ELSE}</h2>{LEFT_OUT}").leak();
    let (lines, yes) = owner_is_asked(question).await;
    let line = &lines.unwrap()[0];
    assert!(
        line.contains("said yes, also to what was not shown, pressed"),
        "{line}"
    );
    assert!(
        line.ends_with("counts without being shown for journey check, step 9"),
        "{line}"
    );
    assert_eq!(yes, 1);
}

/// Pages that are missing are no question without pages.
#[tokio::test]
async fn the_owner_does_not_say_yes_if_the_pages_and_the_question_do_not_fit() {
    let missing = "<h1>Is the new page fine?</h1>";
    let too_many = format!("{missing}<p>{NO_PAGE}</p>{PAIR}").leak();
    for question in [missing, too_many] {
        let (lines, yes) = owner_is_asked(question).await;
        assert!(lines.is_err(), "{question}: {lines:?}");
        assert_eq!(yes, 0, "{question}");
    }
}

/// The safety net of a run with planted mistakes (spec 05): if no test has stopped one, the owner does, and the line
/// says so. Everybody else gets their yes.
#[tokio::test]
async fn the_owner_says_no_only_to_a_build_with_a_planted_mistake() {
    let question: &str = format!("<h1>Is the new page fine?</h1>{PAIR}").leak();
    let (lines, pressed) = owner_answers(question, &["put-away", "steps"], Presses::Program).await;
    assert_eq!(pressed, [0, 1], "yes and no");
    let line = &lines.unwrap()[0];
    assert!(line.starts_with("steps: asked "), "{line}");
    assert!(
        line.contains("said NO, because this build has the mistake that we planted"),
        "{line}"
    );
    let (lines, pressed) = owner_answers(question, &["put-away"], Presses::Program).await;
    assert_eq!(pressed, [1, 0], "yes and no");
    assert!(lines.unwrap()[0].contains("said yes"));
}

/// A run that is filmed: the pointer presses, and only after the same checks.
#[tokio::test]
async fn whoever_leaves_the_button_to_the_pointer_checks_the_same_and_presses_nothing() {
    let question = format!("<h1>Is the new page fine?</h1>{PAIR}").leak();
    let (lines, pressed) = owner_answers(question, &[], Presses::Pointer).await;
    assert_eq!(pressed, [0, 0], "yes and no");
    let line = &lines.unwrap()[0];
    let expected = "steps: asked \"Is the new page fine?\", 1 pairs of pages with content, left the button to the pointer";
    assert!(line.starts_with(expected), "{line}");
    let missing = "<h1>Is the new page fine?</h1>";
    let (lines, pressed) = owner_answers(missing, &[], Presses::Pointer).await;
    assert_eq!((lines.is_err(), pressed), (true, [0, 0]));
}

/// The row of the update has one word for both. So our scripts can tell only by this line that the two pages may look the
/// same, and the line about the question stays as it is.
#[tokio::test]
async fn if_a_list_may_be_read_in_smaller_pieces_a_line_of_its_own_says_so_whoever_presses() {
    // The words of the wish are on that page too. They count for nothing.
    let title =
        "<h1>Is the new page fine?</h1><blockquote>Cut tasks into smaller pieces</blockquote>";
    let in_pieces =
        "steps: LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES, and our page can't say which";
    for (more, expected) in [(OR_IN_PIECES, vec![in_pieces]), ("", vec![])] {
        let question = format!("{title}<p>It looks different there{more}.</p>{PAIR}").leak();
        for presses in [Presses::Program, Presses::Pointer] {
            let (lines, _) = owner_answers(question, &[], presses).await;
            let lines = lines.unwrap();
            let asked = "steps: asked \"Is the new page fine?\", 1 pairs of pages with content, ";
            assert!(lines[0].starts_with(asked), "{lines:?}");
            assert_eq!(lines[1..], expected);
        }
    }
}

/// What the list shows: each wish with its step.
type Shown<'a> = &'a [(&'a str, &'a str)];

/// The page of the update with a list of these wishes, and a question about `steps`. Gives what the owner got, and the
/// forms that they sent with "I have read this".
async fn owner_reads(
    list: &str,
    shown: Shown<'_>,
    mistaken: &[&str],
    presses: Presses,
) -> (Result<Vec<String>, String>, Vec<String>) {
    let shown = shown.iter().map(|(wish, step)| {
        format!("<li data-wish=\"{wish}\">A wish<p>With live data, nobody could do its own check from here on: {step}</p></li>")
    });
    let button = |action: &str, more: &str| {
        format!(
            "<form method=\"post\" action=\"{action}\"><input name=\"{FORM_ID}\" value=\"1\">{more}</form>"
        )
    };
    let field = format!("<input type=\"hidden\" name=\"list\" value=\"{list}\">");
    let look = format!("{LOOK}?{VERSION}=steps");
    let updates = format!(
        "<a href=\"{look}\">answer</a><ul>{}</ul>{}",
        shown.collect::<String>(),
        button(HAVE_READ, &field)
    );
    let question = format!("<h1>Does it come along?</h1>{NO_PAGE}{}", button(FINE, ""));
    let door = button(SIGN_IN, "");
    let forms = Arc::new(Mutex::new(Vec::new()));
    let sent = Arc::clone(&forms);
    let server = serves_forms(move |line, form| {
        let body = match line {
            "GET /" => door.as_str(),
            _ if line == format!("GET {UPDATES}") => &updates,
            _ if line == format!("GET {look}") => &question,
            _ if line == format!("POST {HAVE_READ}") => {
                sent.lock().unwrap().push(form.to_owned());
                ""
            }
            _ => "",
        };
        Some(answer("200 OK", "", body))
    })
    .await;
    let lines = owner::answers(server, "teacher-1", mistaken, presses).await;
    let forms = forms.lock().unwrap().clone();
    (lines, forms)
}

const TWO: &str = "put-away:b1 notes:b2";
const SHOWN: [(&str, &str); 2] = [
    ("put-away", "journey check, step 2, on /messages"),
    ("notes", "journey check, step 4"),
];

/// Without it, the update waits for ever: these wishes have no page of their own (#374).
#[tokio::test]
async fn the_owner_reads_what_nobody_saw_and_there_is_a_line_for_each_wish() {
    let (lines, forms) = owner_reads(TWO, &SHOWN, &[], Presses::Program).await;
    let lines = lines.unwrap();
    let read = |wish: &str, step: &str| {
        format!(
            "{wish}: ASKED TO READ that nobody saw it with live data ({step}), pressed \"I have read this\" 1 times"
        )
    };
    assert_eq!(
        lines[..2],
        [read("put-away", SHOWN[0].1), read("notes", SHOWN[1].1)]
    );
    assert!(
        lines.len() == 3 && lines[2].starts_with("steps: asked "),
        "{lines:?}"
    );
    // Once for the whole list, and the form says which builds were on it.
    let list: String = TWO.bytes().map(|byte| format!("%{byte:02X}")).collect();
    assert_eq!(forms, [format!("{FORM_ID}=1&list={list}")]);
}

#[tokio::test]
async fn i_have_read_this_is_left_to_the_pointer_too() {
    let (lines, forms) = owner_reads(TWO, &SHOWN, &[], Presses::Pointer).await;
    for (line, wish) in lines.unwrap().iter().zip(["put-away", "notes"]) {
        assert!(
            line.starts_with(&format!("{wish}: ASKED TO READ ")),
            "{line}"
        );
        assert!(
            line.ends_with("left \"I have read this\" to the pointer"),
            "{line}"
        );
    }
    assert!(forms.is_empty(), "{forms:?}");
}

/// The button is a yes for all of them, and nobody says yes to a planted mistake or to a wish that is not shown.
#[tokio::test]
async fn the_owner_does_not_press_it_for_a_planted_mistake_or_for_a_wish_that_is_not_shown() {
    let [away, notes] = SHOWN;
    let cases: [(&str, Shown, &[&str]); 5] = [
        (TWO, &SHOWN, &["notes"]),
        (TWO, &[away], &[]),
        ("", &[], &[]),
        // As many as there are, but another wish, and the two the other way round.
        (TWO, &[away, ("steps", notes.1)], &[]),
        (TWO, &[notes, away], &[]),
    ];
    for (list, shown, mistaken) in cases {
        let (lines, forms) = owner_reads(list, shown, mistaken, Presses::Program).await;
        assert!(lines.is_err(), "{shown:?}, {mistaken:?}: {lines:?}");
        assert!(forms.is_empty(), "{forms:?}");
    }
}

/// The two real answers with a mistake. A later build of the same wish without it is no planted one any more.
#[test]
fn a_build_has_the_planted_mistake_until_it_is_repaired() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../evidence/golden-2/planted"
    );
    for (wish, file, wrong) in [
        (
            "missed-deadlines",
            "pages/messages.php",
            "[$api->sendMessage($body), $api->sendMessage($body)]",
        ),
        (
            "put-away",
            "lib/upcoming.php",
            "[$b['due_at'], $b['id']] <=> [$a['due_at'], $a['id']]",
        ),
    ] {
        let files = std::fs::read_dir(format!("{folder}/{wish}")).unwrap();
        let files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
        assert_eq!(files.len(), 1, "{wish}");
        let answer = std::fs::read_to_string(&files[0]).unwrap();
        let mistake = planted::mistake_in(&answer);
        let kept: serde_json::Value = serde_json::from_str(&answer).unwrap();
        let text = kept["text"].as_str().unwrap();
        let built = |text: &str| yours_wishes::change::parse(text).unwrap();
        assert!(planted::has(&built(text), &mistake), "{wish}");

        let (repaired, planted) = text.rsplit_once(&format!("FILE {file}\n")).unwrap();
        assert!(planted.contains(wrong), "{wish}: {planted}");
        assert!(
            !planted::has(&built(&format!("{repaired}DONE\n")), &mistake),
            "{wish}"
        );
        // The same place in another way is no planted mistake either.
        let other = text.replace(wrong, "$right");
        assert!(!planted::has(&built(&other), &mistake), "{wish}");
    }
}
