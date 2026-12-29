//! Plays checks of a package against its app with the stand-in of `guests/team-app/stub`, without our server:
//! `play_package 127.0.0.1:8080 guests/team-app/package CHECK.json...`. Each file begins with fresh data. The small
//! records of a wish are found if FAMILY says under which ID its change keeps them.
// It is a tool for the owner of a package. It may end with a panic.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::{env, fs, process};
use yours_checks::run::Runner;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{FamilyId, MachineId, PersonId, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{Method, Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{Checks, Observation, Observations, StepRun, VisitError};

struct StandIn {
    host: String,
    cookies: Mutex<BTreeMap<String, String>>,
}

impl StandIn {
    fn ask(&self, method: &str, path: &str, headers: &[(String, String)], body: &[u8]) -> Page {
        let mut head = format!(
            "{method} {path} HTTP/1.0\r\nHost: {0}\r\nOrigin: http://{0}\r\n",
            self.host
        );
        for (name, value) in headers {
            head += &format!("{name}: {value}\r\n");
        }
        head += &format!("Content-Length: {}\r\n\r\n", body.len());
        let mut stream = TcpStream::connect(&self.host).unwrap();
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        let end = answer
            .windows(4)
            .position(|four| four == b"\r\n\r\n")
            .unwrap();
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();
        let mut lines = head.lines();
        let status = lines.next().unwrap().split(' ').nth(1).unwrap().parse();
        let headers = lines.filter_map(|line| line.split_once(": "));
        Page {
            status: status.unwrap(),
            headers: headers
                .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
                .collect(),
            body: answer[end + 4..].to_vec(),
        }
    }

    fn cookie(&self, person: &PersonId) -> String {
        let mut cookies = self.cookies.lock().unwrap();
        let cookie = cookies.entry(person.to_string()).or_insert_with(|| {
            let page = self.ask("GET", &format!("/__dev/as/{person}"), &[], b"");
            let set = page.headers.iter().find(|(name, _)| name == "set-cookie");
            set.unwrap().1.split(';').next().unwrap().to_owned()
        });
        cookie.clone()
    }
}

impl Observations for StandIn {
    fn visit<'a>(
        &'a self,
        _: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        let mut headers = request.headers.clone();
        headers.push(("Cookie".to_owned(), self.cookie(person)));
        let method = match request.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        let page = self.ask(method, &request.path, &headers, &request.body);
        Box::pin(async move {
            Ok(Observation {
                page,
                operations: vec![],
                form_id: None,
            })
        })
    }

    fn record<'a>(
        &'a self,
        _: &'a TestWorldId,
        person: &'a PersonId,
        extra: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        let path = format!("/__test/record?family={}&key={}", extra.family, extra.key);
        let cookie = [("Cookie".to_owned(), self.cookie(person))];
        let page = self.ask("GET", &path, &cookie, b"");
        assert_eq!(page.status, 200);
        let mut answer: Value = serde_json::from_slice(&page.body).unwrap();
        let value = answer.as_object_mut().unwrap().remove("value");
        Box::pin(async move { Ok(value) })
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [host, package, files @ ..] = arguments.as_slice() else {
        panic!("play_package HOST:PORT PACKAGE CHECK.json...")
    };
    let read = |path: &str| fs::read_to_string(path).unwrap();
    let data: Value = serde_json::from_str(&read(&format!("{package}/data.json"))).unwrap();
    let people = data["tables"]["people"].as_array().unwrap().iter();
    let people = people.map(|one| PersonId::new(one["id"].as_str().unwrap()).unwrap());
    let site = Arc::new(StandIn {
        host: host.clone(),
        cookies: Mutex::default(),
    });
    let runner = Runner::of(
        [read(&format!("{package}/names.json")).as_str()],
        people,
        site.clone(),
    )
    .unwrap();
    let world = TestWorld {
        id: TestWorldId::new("stand-in").unwrap(),
        app: MachineId::new("app").unwrap(),
        database: MachineId::new("database").unwrap(),
        beside: None,
    };
    let family = env::var("FAMILY").ok();
    let family = family.map(|id| FamilyId::new(&id).unwrap());
    let mut all_passed = !files.is_empty();
    for file in files {
        assert_eq!(site.ask("POST", "/__test/reset", &[], b"").status, 200);
        site.cookies.lock().unwrap().clear();
        let check: Check = serde_json::from_str(&read(file)).unwrap();
        let run = yours_testkit::run(runner.run(&check, family.as_ref(), &world)).unwrap();
        println!(
            "{file}: {}",
            if run.passed(&check) {
                "passed"
            } else {
                "FAILED"
            }
        );
        all_passed &= run.passed(&check);
        let steps = check.scenes.as_slice().iter().flat_map(|scene| {
            let steps = scene.steps.as_slice().iter();
            steps.map(|step| (&scene.person, step))
        });
        for ((person, step), end) in steps.zip(&run.steps) {
            if let StepRun::Failed(failure) = end {
                println!(
                    "  {person}: {}\n    {}",
                    serde_json::to_string(step).unwrap(),
                    serde_json::to_string(failure).unwrap()
                );
            }
        }
    }
    process::exit(i32::from(!all_passed));
}
