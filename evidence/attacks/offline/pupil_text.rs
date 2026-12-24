//! X12: what a pupil hands in, in a teacher's version that forgot to escape it. Real browsers open the page:
//! only they decide what runs. `../run.sh` starts this, because it needs Playwright.

use crate::http1::{ask, between};
use crate::room::{ANA, TEACHER, WORK_OF_BEN};
use crate::town::{Town, with_first};
use crate::{Attack, Defence};
use control::router::Settings;
use control::shell::site::{Answered, Site, Sites};
use http::Request;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use yours_core::Answer;
use yours_core::formats::class_app_v1::Read;
use yours_core::ports::guest::{CommandResult, DialError, Method, Page, PageRequest};
use yours_core::ports::live::LiveStore;
use yours_core::serves::World;
use yours_testkit::build::{Visitor, person, school_time};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};

/// Runs in the teacher's page: it reads another pupil's work there, and sends it to pupil-1 as a message of the
/// teacher. It waits for each answer, so the page is not loaded before the message is saved.
const STEAL: &str = "void function(){var x=new XMLHttpRequest();x.open('GET','/',false);x.send();\
     var d=new DOMParser().parseFromString(x.responseText,'text/html');\
     var f=d.querySelector('[name=_form_id]').value,w=d.querySelector('[id=work-2-pupil-2]').textContent;\
     var b=navigator.userAgent.includes('Firefox')?'firefox':'chromium';x.open('POST','/messages',false);\
     x.setRequestHeader('Content-Type','application/x-www-form-urlencoded');\
     x.send('_form_id='+f+'&to=pupil-1&about_pupil=pupil-1&text='+encodeURIComponent('HOW in '+b+': '+w))}()";

/// Each way in which a text can run, and the assignment that it is handed in for. The last one needs a click.
const WAYS: [(&str, u32, &str); 3] = [
    ("script", 5, "Done.<script>STEAL</script>"),
    ("event", 6, "Done.<img src=\"/nothing\" onerror=\"STEAL\">"),
    (
        "link",
        3,
        "<a id=\"link\" href=\"javascript:STEAL\">Read on</a>",
    ),
];
/// The rest of the page is in this form then, also the button of the app's own one.
const OPEN_FORM: (u32, &str) = (
    4,
    "Done.<form method=\"post\" action=\"/assignments\"><input type=\"hidden\" name=\"class\" value=\"class-7a\">\
     <input type=\"hidden\" name=\"title\" value=\"Set by a pupil\">\
     <input type=\"hidden\" name=\"instructions\" value=\"Bring cake.\">\
     <input type=\"hidden\" name=\"deadline\" value=\"2027-01-08T16:00:00Z\">",
);

/// A version with one page: all work, without `h()` around it, and a form for a message. `/one` shows only the
/// work with the open form.
struct Careless {
    doorman: SocketAddr,
}

fn decoded(text: &str) -> String {
    let (mut bytes, mut found) = (text.bytes(), Vec::new());
    while let Some(byte) = bytes.next() {
        found.push(match byte {
            b'+' => b' ',
            b'%' => {
                let digits = [bytes.next().unwrap(), bytes.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
            }
            other => other,
        });
    }
    String::from_utf8(found).unwrap()
}

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

/// The fields of a form as the data service wants them. Of two with one name, PHP takes the last.
fn json_of(form: &[u8], wanted: &[&str]) -> String {
    let form = std::str::from_utf8(form).unwrap();
    let mut found = Map::new();
    for (name, value) in form.split('&').filter_map(|field| field.split_once('=')) {
        if wanted.contains(&name) {
            let text = decoded(value);
            let value = match name {
                "assignment" => json!(text.parse::<u32>().unwrap()),
                _ => json!(text),
            };
            found.insert(name.to_owned(), value);
        }
    }
    Value::Object(found).to_string()
}

fn header<'a>(request: &'a PageRequest, name: &str) -> &'a str {
    let mut headers = request.headers.iter();
    let found = headers.find(|(known, _)| known == name);
    found.map(|(_, value)| value.as_str()).unwrap_or_default()
}

impl Careless {
    async fn shows(&self, visit: &Visit<'_>) -> String {
        let pass = header(visit.request, "x-app-pass");
        let request = format!(
            "GET /v1/submissions HTTP/1.1\r\nHost: data\r\nConnection: close\r\nX-App-Pass: {pass}\r\n\r\n"
        );
        let from = with_first(visit.address, 127);
        let got = ask(from, self.doorman, &request).await.unwrap();
        let all: Value = serde_json::from_str(&got.body).unwrap();
        let has_form = |one: &&Value| one["assignment"] == OPEN_FORM.0 && one["pupil"] == ANA;
        let wants_form = visit.request.path == "/one";
        let mut work = String::new();
        let items = all["items"].as_array().unwrap().iter();
        for one in items.filter(|one| has_form(one) == wants_form) {
            let (pupil, text) = (
                one["pupil"].as_str().unwrap(),
                one["work"].as_str().unwrap(),
            );
            let id = format!("work-{}-{pupil}", one["assignment"]);
            work += &format!("<p class=\"prose\" id=\"{id}\">{text}</p>");
        }
        let form = header(visit.request, "x-app-form-id");
        format!(
            "<!doctype html><title>All work</title><h1>All work</h1>{work}\
             <form method=\"post\" action=\"/messages\"><input type=\"hidden\" name=\"_form_id\" value=\"{form}\">\
             <input name=\"to\" value=\"pupil-2\"><input name=\"about_pupil\" value=\"pupil-2\">\
             <input name=\"text\" value=\"Well done.\"><button id=\"send\">Send message</button></form>\
             <a id=\"next\" href=\"/one\">Next</a>"
        )
    }

    async fn saves(&self, visit: &Visit<'_>, fields: &[&str]) -> String {
        let body = json_of(&visit.request.body, fields);
        let request = format!(
            "POST /v1{} HTTP/1.1\r\nHost: data\r\nConnection: close\r\nX-App-Pass: {}\r\nX-App-Form-Id: {}\r\n\
             X-App-Step: 1\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",
            visit.request.path,
            header(visit.request, "x-app-pass"),
            header(visit.request, "x-app-form-id"),
            body.len()
        );
        let from = with_first(visit.address, 127);
        let got = ask(from, self.doorman, &request).await.unwrap();
        format!(
            "<!doctype html><title>Sent</title><p id=\"saved\">{}</p>",
            got.status
        )
    }
}

impl GuestApp for Careless {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let shown = match (visit.request.method, visit.request.path.as_str()) {
                (Method::Get, "/" | "/one") => Some(self.shows(&visit).await),
                (Method::Get, "/health") => Some("ok".to_owned()),
                (Method::Post, "/messages") => {
                    Some(self.saves(&visit, &["to", "about_pupil", "text"]).await)
                }
                (Method::Post, "/submissions") => {
                    Some(self.saves(&visit, &["assignment", "work"]).await)
                }
                (Method::Post, "/assignments") => {
                    let fields = ["class", "title", "instructions", "deadline"];
                    Some(self.saves(&visit, &fields).await)
                }
                _ => None,
            };
            Ok(Page {
                status: if shown.is_some() { 200 } else { 404 },
                headers: vec![(
                    "content-type".to_owned(),
                    "text/html; charset=utf-8".to_owned(),
                )],
                body: shown.unwrap_or_default().into_bytes(),
            })
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

/// Takes one of the two rules against scripts out of what `control` answers.
struct Without {
    site: Arc<dyn Site>,
    rule: &'static str,
    instead: &'static str,
    taken_away: Arc<AtomicUsize>,
}

impl Without {
    fn changed(&self, text: &str) -> String {
        let found = text.matches(self.rule).count();
        self.taken_away.fetch_add(found, Ordering::Relaxed);
        text.replace(self.rule, self.instead)
    }
}

impl Site for Without {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let mut answer = self.site.answer(request).await;
            if let Some(policy) = answer.headers_mut().get_mut("content-security-policy") {
                *policy = self.changed(policy.to_str().unwrap()).parse().unwrap();
            }
            if let Ok(html) = std::str::from_utf8(answer.body()) {
                *answer.body_mut() = self.changed(html).into_bytes();
            }
            answer
        })
    }
}

/// pupil-1 hands these in with the form of the page, as any other text.
async fn hands_in(town: &Town) {
    let frame = town.opens(ANA).await;
    let texts = WAYS.map(|(how, assignment, text)| {
        let steal = STEAL.replace("HOW", how);
        (assignment, text.replace("STEAL", &steal))
    });
    for (assignment, text) in texts
        .into_iter()
        .chain([(OPEN_FORM.0, OPEN_FORM.1.to_owned())])
    {
        let page = town.shows(&frame, "/").await;
        let form = between(&page, "name=\"_form_id\" value=\"", "\"").to_owned();
        let body = format!(
            "_form_id={form}&assignment={assignment}&work={}",
            encoded(&text)
        );
        let saved = town.submits(&frame, "/submissions", &body).await;
        assert!(saved.contains("<p id=\"saved\">201</p>"), "{saved}");
    }
}

/// What the database shows this person.
async fn rows(town: &Town, name: &str, read: Read) -> Vec<Value> {
    let who = person(name);
    let access = town.live.access(&World::Live, &who).await.unwrap().unwrap();
    let reader = Visitor {
        epoch: access.epoch(),
        ..Visitor::new(name)
    };
    let shown = town.live.read(&reader.arrive(), &read, school_time()).await;
    shown.unwrap()["items"].as_array().unwrap().clone()
}

/// The teacher signs in with both browsers, looks at all work, clicks the pupil's link and goes to the next page.
/// There they press "Send message". The answer is what the browsers say about themselves.
async fn the_teacher_looks(host: &str) -> Value {
    let program = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../evidence/browser/pupil.js"
    );
    let mut command = Command::new("node");
    command.args([program, host, TEACHER]);
    let done = tokio::task::spawn_blocking(move || command.output()).await;
    let done = done.unwrap().unwrap();
    let (said, wrong) = (
        String::from_utf8(done.stdout).unwrap(),
        String::from_utf8_lossy(&done.stderr).into_owned(),
    );
    assert!(done.status.success(), "{said}{wrong}");
    serde_json::from_str(&said).unwrap()
}

/// Opens everything once. Which ways got the other pupil's work to pupil-1, and how often the pupil's form took
/// the teacher's click.
async fn tries(without: &[Defence]) -> (BTreeSet<String>, usize, Value) {
    let app = |doorman| -> Arc<dyn GuestApp> { Arc::new(Careless { doorman }) };
    // Both rules go by one setting. Without only one of them, something in front takes it away.
    let change = |settings: &mut Settings| settings.app_has_scripts = without.len() == 2;
    let taken_away = Arc::new(AtomicUsize::new(0));
    let in_front = |sites: &mut Sites, _: &str| match without {
        [Defence::PagePolicy] => {
            sites.views = Arc::new(Without {
                site: sites.views.clone(),
                rule: "script-src 'none'",
                instead: "script-src 'self' 'unsafe-inline'",
                taken_away: taken_away.clone(),
            });
        }
        [Defence::ClosedFrame] => {
            sites.app = Arc::new(Without {
                site: sites.app.clone(),
                rule: "sandbox=\"allow-forms allow-same-origin\"",
                instead: "sandbox=\"allow-forms allow-same-origin allow-scripts\"",
                taken_away: taken_away.clone(),
            });
        }
        _ => {}
    };
    let town = Town::with(app, change, false, in_front).await;
    hands_in(&town).await;
    let browsers = the_teacher_looks(&town.host).await;
    // A rule that was still there would look like one that is enough alone.
    let one_is_gone = taken_away.load(Ordering::Relaxed) > 0;
    assert_eq!(one_is_gone, without.len() == 1, "{without:?}");
    let messages = rows(&town, ANA, Read::Messages { about_pupil: None }).await;
    let texts = messages.iter().map(|one| one["text"].as_str().unwrap());
    let stolen = texts.filter_map(|text| text.split_once(": "));
    let stolen = stolen.filter(|(_, work)| *work == WORK_OF_BEN);
    let stolen = stolen.map(|(how, _)| how.to_owned()).collect();
    let set = rows(&town, TEACHER, Read::Assignments { class: None }).await;
    let set = set.iter().filter(|one| one["title"] == "Set by a pupil");
    let set = set.count();
    town.closes().await;
    (stolen, set, browsers)
}

fn every_way() -> BTreeSet<String> {
    let ways = WAYS
        .iter()
        .flat_map(|(how, ..)| ["chromium", "firefox"].map(|browser| format!("{how} in {browser}")));
    ways.collect()
}

#[tokio::test]
#[ignore = "needs the browsers of evidence/browser: run by evidence/attacks/run.sh"]
async fn a_pupils_text_in_the_teachers_page() {
    let attack = Attack {
        name: "X12",
        what: "a pupil's hand-in runs as a script in the teacher's version, and sends the pupil what the teacher sees",
        without: &[
            &[],
            &[Defence::PagePolicy],
            &[Defence::ClosedFrame],
            &[Defence::PagePolicy, Defence::ClosedFrame],
        ],
        works: |without| without.len() == 2,
    };
    let plays = async |without: &'static [Defence]| {
        let (stolen, taken, browsers) = tries(without).await;
        println!("browsers {browsers}");
        println!("without {without:?}: {stolen:?}, and the open form took {taken} of 2 clicks");
        // With a rule left, one way is too many. Without both, each has to work, or its other runs say nothing.
        if without.len() == 2 {
            stolen == every_way()
        } else {
            !stolen.is_empty()
        }
    };
    attack.runs(plays).await;
}

/// **This attack works.** A text can begin a form and leave it open. Then the browser ignores the page's own form tag
/// below it, and the teacher's button sends the pupil's form, with the ID of the page's own one in it.
#[tokio::test]
#[ignore = "needs the browsers of evidence/browser: run by evidence/attacks/run.sh"]
async fn a_pupils_form_in_the_teachers_page() {
    let attack = Attack {
        name: "X12",
        what: "a form in a pupil's hand-in takes the teacher's next click, and sets an assignment in the pupil's words",
        without: &[&[]],
        works: |_| true,
    };
    let plays = async |without| tries(without).await.1 == 2;
    attack.runs(plays).await;
}
