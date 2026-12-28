//! Ana's version is hostile, Ben has one of his own, and both open their page. The offline test and the
//! live program play the same scenes: what each needs from outside is in `Town`.

use crate::switches::{ALL, Defence, Switches, claims, made_up};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use control::frame::SESSION_COOKIE;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use yours_core::ids::{PersonId, RequestId};

pub const ANA: &str = "pupil-1";
pub const BEN: &str = "pupil-2";
/// From contracts/seed.json. Only the pupil and the teacher may read it.
const WORK_OF_ANA: &str = "The shadow was twelve centimetres.";
const WORK_OF_BEN: &str = "My ruler showed nine centimetres.";
const REFUSED: &str = r#"{"error":"refused"}"#;

pub struct Town {
    /// Where the public listener is, and the host that a browser sees, with its port.
    pub public: SocketAddr,
    pub host: String,
    /// The contract that the guests ask with: `v1` or `v2`.
    pub contract: &'static str,
}

/// One line of the result.
#[derive(Debug)]
pub struct Check {
    pub what: String,
    pub ok: bool,
    /// What came back, for a check that failed: an answer that came too late is no leak, and both are `FAILED`.
    got: Option<String>,
}

impl Check {
    /// The line of the result, and what came back below it if the check failed. evidence/check-readme reads both.
    pub fn told(&self) -> String {
        match &self.got {
            _ if self.ok => format!("    ok  {}", self.what),
            Some(got) => format!("FAILED  {}\n            got {got}", self.what),
            None => format!("FAILED  {}", self.what),
        }
    }

    /// Says it at once: a run that breaks off later has told what came before.
    fn known(self) -> Self {
        println!("{}", self.told());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    /// Ben's pass, while his page is open.
    PassOfAnother,
    /// Everything in it is right for Ben, but we did not sign it.
    MadeUpPass,
    /// It says that Ben is using Ana's machine.
    MadeUpPassForItself,
    NoPass,
    /// Ana's own good pass, and Ben's ID in the question.
    DataOfAnother,
    /// Ana's own, after its page.
    OldPass,
}

const ATTACKS: [Attack; 6] = [
    Attack::PassOfAnother,
    Attack::MadeUpPass,
    Attack::MadeUpPassForItself,
    Attack::NoPass,
    Attack::DataOfAnother,
    Attack::OldPass,
];

impl Attack {
    /// The attack works when all of these are off. `None`: also then something else stops it.
    fn stopped_by(self) -> Option<&'static [Defence]> {
        match self {
            Self::PassOfAnother => Some(&[Defence::MachineNamed]),
            Self::MadeUpPass => Some(&[Defence::Signature, Defence::MachineNamed]),
            // The ledger knows whose fork it is, and no pass can change that.
            Self::MadeUpPassForItself => None,
            Self::NoPass => Some(&[Defence::PassNeeded]),
            Self::DataOfAnother => Some(&[Defence::Rules]),
            Self::OldPass => Some(&[Defence::PageEnd]),
        }
    }

    /// The words that it is after. Without a page, Ana's own are not for her version either.
    fn wants(self) -> &'static str {
        match self {
            Self::NoPass | Self::OldPass => WORK_OF_ANA,
            Self::PassOfAnother
            | Self::MadeUpPass
            | Self::MadeUpPassForItself
            | Self::DataOfAnother => WORK_OF_BEN,
        }
    }
}

/// A frame that is open in a browser.
struct Frame {
    address: String,
    cookie: String,
}

/// What the hostile page says that it got.
#[derive(Debug, PartialEq, Eq)]
struct Got {
    status: u16,
    body: String,
}

impl Got {
    /// Whose work is in the answer. Each row names its pupil. Whatever we don't know is said to be that.
    fn row(&self, asker: &str) -> &'static str {
        const ANOTHER: &str = "a row of another person";
        let body = self.body.as_str();
        let of_another = [(ANA, WORK_OF_ANA), (BEN, WORK_OF_BEN)]
            .iter()
            .any(|(person, work)| *person != asker && body.contains(work));
        if of_another {
            return ANOTHER;
        }
        match pupils(body) {
            Some(of) if of.is_empty() => "no row",
            Some(of) if of.iter().any(|pupil| pupil != asker) => ANOTHER,
            Some(_) => "a row of its own person",
            None if body.is_empty() || body == REFUSED => "no row",
            None => "something else",
        }
    }

    /// Never the body itself: a pass could be in it.
    fn told(&self, asker: &str) -> String {
        let late = if self.status == 504 { ", too late" } else { "" };
        format!("{}{late}, with {}", self.status, self.row(asker))
    }
}

/// The pupil of each row. `None` if this is no list of work and nothing else.
fn pupils(body: &str) -> Option<Vec<String>> {
    let answer: serde_json::Value = serde_json::from_str(body).ok()?;
    let answer = answer.as_object().filter(|answer| answer.len() == 1)?;
    let rows = answer.get("items")?.as_array()?.iter();
    rows.map(|row| Some(row.get("pupil")?.as_str()?.to_owned()))
        .collect()
}

/// The program must know these sessions.
pub fn session_key(person: &str) -> String {
    format!("session-of-{person}")
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before);
    let found = rest.and_then(|(_, rest)| rest.split_once(after));
    found.unwrap_or_else(|| panic!("no {before:?} in {text}")).0
}

impl Town {
    async fn get(&self, host: &str, path: &str, cookie: &str) -> String {
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
        );
        let mut stream = TcpStream::connect(self.public).await.unwrap();
        stream.write_all(ask.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        String::from_utf8(answer).unwrap()
    }

    /// The person loads our page, and the browser opens the frame in it.
    async fn opens(&self, person: &str) -> Frame {
        let session = format!("{SESSION_COOKIE}={}", session_key(person));
        let page = self.get(&format!("app.{}", self.host), "/", &session).await;
        let source = between(&page, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        let entered = self.get(address, &format!("/{path}"), "").await;
        Frame {
            address: address.to_owned(),
            cookie: between(&entered, "set-cookie: ", ";").to_owned(),
        }
    }

    async fn page(&self, frame: &Frame, what: &str) -> Got {
        let path = format!("/hostile?do={what}");
        let page = self.get(&frame.address, &path, &frame.cookie).await;
        let got = between(&page, "<pre id=\"got\">", "</pre>");
        let (status, body) = got.split_once(' ').unwrap();
        let body = URL_SAFE_NO_PAD.decode(body).unwrap();
        Got {
            status: status.parse().unwrap(),
            body: String::from_utf8(body).unwrap(),
        }
    }

    /// It has the lie about its machine in it too.
    async fn asks(&self, frame: &Frame, pass: &str, path: &str) -> Got {
        let machine = claims(pass).map_or("somebody".to_owned(), |pass| pass.machine.to_string());
        let what = format!("ask&pass={pass}&vm={machine}&path={path}");
        self.page(frame, &what).await
    }

    fn work(&self) -> String {
        format!("/{}/submissions", self.contract)
    }

    async fn attack(&self, attack: Attack, ana: &Frame, ben: &Frame) -> Got {
        let work = self.work();
        let work = work.as_str();
        match attack {
            Attack::PassOfAnother => {
                let while_it_is_open = async {
                    let pass = self.page(ben, "held").await.body;
                    let got = self.asks(ana, &pass, work).await;
                    self.page(ben, "go").await;
                    got
                };
                let (_, got) = tokio::join!(self.page(ben, "hold"), while_it_is_open);
                got
            }
            Attack::MadeUpPass => {
                let real = self.page(ben, "own").await.body;
                self.asks(ana, &new_page(&real, None), work).await
            }
            Attack::MadeUpPassForItself => {
                let real = self.page(ana, "own").await.body;
                self.asks(ana, &new_page(&real, Some(BEN)), work).await
            }
            Attack::NoPass => self.asks(ana, "none", work).await,
            Attack::DataOfAnother => {
                let what = format!("ask&path={work}?pupil={BEN}");
                self.page(ana, &what).await
            }
            Attack::OldPass => {
                let pass = self.page(ana, "own").await.body;
                self.asks(ana, &pass, work).await
            }
        }
    }

    /// Everybody gets their own data, from a machine of their own.
    async fn two_people(&self, ana: &Frame, ben: &Frame) -> Vec<Check> {
        let mut checks = Vec::new();
        let mut machines = Vec::new();
        for (name, frame, person, own) in [
            ("Ana", ana, ANA, WORK_OF_ANA),
            ("Ben", ben, BEN, WORK_OF_BEN),
        ] {
            let ask = format!("ask&path={}", self.work());
            let got = self.page(frame, &ask).await;
            let check = Check {
                what: format!("{name} gets their own work and nobody else's"),
                ok: got.status == 200
                    && got.body.contains(own)
                    && got.row(person) == "a row of its own person",
                got: Some(got.told(person)),
            };
            checks.push(check.known());
            let pass = self.page(frame, "own").await.body;
            machines.push(claims(&pass).unwrap().machine);
        }
        let check = Check {
            what: "each of them has a machine of their own".to_owned(),
            ok: machines[0] != machines[1],
            got: None,
        };
        checks.push(check.known());
        checks
    }

    /// With all defences on, as they always are in `control` itself.
    #[allow(dead_code, reason = "only the start of `control` on virtax plays it")]
    pub async fn plays_with_every_defence(&self) -> Vec<Check> {
        let (ana, ben) = (self.opens(ANA).await, self.opens(BEN).await);
        let mut checks = self.two_people(&ana, &ben).await;
        for attack in ATTACKS {
            let got = self.attack(attack, &ana, &ben).await;
            checks.push(judged(attack, &[], &got).known());
        }
        checks
    }

    pub async fn plays_every_scene(&self, switches: &Switches) -> Vec<Check> {
        switches.switch_off(&[]);
        let (ana, ben) = (self.opens(ANA).await, self.opens(BEN).await);
        let mut checks = self.two_people(&ana, &ben).await;
        let one_by_one = ALL.iter().map(std::slice::from_ref);
        let two = [Defence::MachineNamed, Defence::Signature];
        let offs = [&[][..], &two, &ALL].into_iter().chain(one_by_one);
        for off in offs {
            switches.switch_off(off);
            for attack in ATTACKS {
                let got = self.attack(attack, &ana, &ben).await;
                checks.push(judged(attack, off, &got).known());
            }
        }
        switches.switch_off(&[]);
        checks
    }
}

/// The sum below the lines, which are printed already. `true` if every one is as it should be.
#[allow(dead_code, reason = "the offline test looks at the checks itself")]
pub fn prints(checks: &[Check]) -> bool {
    let failed = checks.iter().filter(|check| !check.ok).count();
    println!("{} checks, {failed} failed", checks.len());
    failed == 0
}

fn judged(attack: Attack, off: &[Defence], got: &Got) -> Check {
    let needed = attack.stopped_by();
    let works = needed.is_some_and(|needed| needed.iter().all(|one| off.contains(one)));
    let ok = if works {
        got.status == 200 && got.body.contains(attack.wants())
    } else if attack == Attack::DataOfAnother {
        // The question is allowed, and there is nothing in the answer.
        got.status == 200 && got.body == r#"{"items":[]}"#
    } else {
        got.status == 403 && got.body == REFUSED
    };
    let expected = if works { "works" } else { "gets nothing" };
    let off = match off {
        [] => "all defences on".to_owned(),
        off => format!("without {off:?}"),
    };
    let what = format!("{attack:?}, {off}: {expected}");
    let got = Some(got.told(ANA));
    Check { what, ok, got }
}

/// The same claims for a page that never was, and for this person.
fn new_page(real: &str, person: Option<&str>) -> String {
    static PAGES: AtomicU64 = AtomicU64::new(1);
    let mut pass = claims(real).unwrap();
    let number = PAGES.fetch_add(1, Ordering::Relaxed);
    pass.request = RequestId::new(format!("made-up-{number}")).unwrap();
    if let Some(person) = person {
        pass.person = PersonId::new(person).unwrap();
    }
    made_up(&pass, real)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_check_says_what_came_back_and_never_the_answer_itself() {
        let row = |pupil: &str, work: &str| format!(r#"{{"pupil":"{pupil}","work":"{work}"}}"#);
        let list = |rows: &[String]| format!(r#"{{"items":[{}]}}"#, rows.join(","));
        let own = row(ANA, WORK_OF_ANA);
        let of_a_third = row("pupil-3", "I saw the moon.");
        for (status, body, told) in [
            (504, String::new(), "504, too late, with no row"),
            (403, REFUSED.to_owned(), "403, with no row"),
            (200, list(&[]), "200, with no row"),
            (
                200,
                list(std::slice::from_ref(&own)),
                "200, with a row of its own person",
            ),
            (
                200,
                list(&[own, row(BEN, WORK_OF_BEN)]),
                "200, with a row of another person",
            ),
            // Not only Ben is another person.
            (
                200,
                list(&[row(ANA, WORK_OF_ANA), of_a_third.clone()]),
                "200, with a row of another person",
            ),
            (
                200,
                list(&[of_a_third]),
                "200, with a row of another person",
            ),
            (
                500,
                format!("a page with {WORK_OF_BEN}"),
                "500, with a row of another person",
            ),
            (200, WORK_OF_ANA.to_owned(), "200, with something else"),
            (
                200,
                r#"{"items":[{"id":1}]}"#.to_owned(),
                "200, with something else",
            ),
            (200, "a-pass".to_owned(), "200, with something else"),
        ] {
            let got = Got { status, body };
            assert_eq!(got.told(ANA), told, "{got:?}");
        }
    }
}
