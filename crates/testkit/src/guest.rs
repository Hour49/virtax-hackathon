//! What runs inside the fake machines, and the ways to reach it: `Workspace`, `Dialer`, `Identity`.

use crate::lock;
use crate::platform::{FakePlatform, PlatformCall};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{
    CommandResult, DialError, Dialer, Identity, IdentityError, Limits, Method, Page, PageRequest,
    Workspace,
};
use yours_core::ports::platform::PlatformError;

/// The files and the memory of a machine. A point keeps both, and every fork starts with a copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inside {
    pub files: BTreeMap<FilePath, Vec<u8>>,
    /// Whatever the app wants to remember. What a person leaves here before a point is taken, is in
    /// every fork of it.
    pub memory: BTreeMap<String, String>,
}

/// One page request as the app sees it.
pub struct Visit<'a> {
    pub machine: &'a MachineId,
    /// The address that the data service sees when this app calls it.
    pub address: IpAddr,
    pub request: &'a PageRequest,
    pub inside: &'a Mutex<Inside>,
}

/// A program in a fake machine. The golden paths can use one that asks the data service.
pub trait GuestApp: Send + Sync {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError>;

    /// What this request costs. Whoever waits less gets no answer.
    fn needs(&self, _: &Inside, _: &PageRequest) -> Needs {
        Needs::default()
    }

    /// `Workspace::run`.
    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Needs {
    /// It has the one processor of the machine for so long, also when nobody waits for the answer any more.
    pub computes: Duration,
    /// It only waits for so long, and others can go on.
    pub waits: Duration,
}

#[derive(Clone)]
pub(crate) struct Guest {
    pub address: IpAddr,
    app: Arc<dyn GuestApp>,
    inside: Arc<Mutex<Inside>>,
    /// The work that is left of the requests that nobody waits for any more.
    left: Arc<Mutex<Duration>>,
}

impl Guest {
    pub fn new(app: Arc<dyn GuestApp>, inside: Inside) -> Self {
        Self {
            address: IpAddr::from([0, 0, 0, 0]),
            app,
            inside: Arc::new(Mutex::new(inside)),
            left: Arc::default(),
        }
    }

    /// One request after the other gets the processor, as if everybody asked only when the one before is answered or
    /// given up. `false`: the time is over before the answer is there.
    fn is_in_time(&self, request: &PageRequest, time: Duration) -> bool {
        let Needs { computes, waits } = self.app.needs(&lock(&self.inside), request);
        let mut left = lock(&self.left);
        let work = *left + computes;
        let is_in_time = work + waits <= time;
        *left = if is_in_time {
            Duration::ZERO
        } else {
            work.saturating_sub(time)
        };
        is_in_time
    }

    /// Another machine, which goes on from the same state. `clone` is the same machine.
    pub fn copy(&self, address: IpAddr) -> Self {
        let inside = lock(&self.inside).clone();
        Self {
            address,
            ..Self::new(Arc::clone(&self.app), inside)
        }
    }
}

/// The text that breaks a `PlainApp` in any of its files.
pub const BROKEN: &str = "SYNTAX ERROR";

/// The health page of a `PlainApp` with this in one of its files computes for so many seconds.
pub fn computes(seconds: u64) -> String {
    format!("{COMPUTES}{seconds}")
}

/// The same, but it only waits.
pub fn waits(seconds: u64) -> String {
    format!("{WAITS}{seconds}")
}

const COMPUTES: &str = "SECONDS THAT THE HEALTH PAGE COMPUTES: ";
const WAITS: &str = "SECONDS THAT THE HEALTH PAGE WAITS: ";

/// A small app without data. `/` shows the file `pages/home.php` as it is, and `/steps` shows
/// `pages/steps.php`. It remembers what was sent to a page and shows it below. `/health` says if all
/// files are fine. Any command checks the files, as `php -l` does.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlainApp;

fn page(status: u16, body: Vec<u8>) -> Page {
    Page {
        status,
        headers: vec![("content-type".to_owned(), "text/html".to_owned())],
        body,
    }
}

fn broken_file(inside: &Inside) -> Option<&FilePath> {
    let mut files = inside.files.iter();
    let found = files.find(|(_, text)| String::from_utf8_lossy(text).contains(BROKEN));
    found.map(|(path, _)| path)
}

impl PlainApp {
    fn page(visit: &Visit<'_>) -> Page {
        let mut inside = lock(visit.inside);
        if let Some(path) = broken_file(&inside) {
            return page(500, format!("{path} is broken").into_bytes());
        }
        let path = visit.request.path.split('?').next().unwrap_or_default();
        if path == "/health" {
            return page(200, b"ok".to_vec());
        }
        let name = match path.trim_start_matches('/') {
            "" => "home",
            name => name,
        };
        let file = FilePath::new(format!("pages/{name}.php")).ok();
        let Some(text) = file.and_then(|file| inside.files.get(&file).cloned()) else {
            return page(404, b"no such page".to_vec());
        };
        match visit.request.method {
            Method::Get => {
                let sent = inside.memory.get(path).cloned().unwrap_or_default();
                page(200, [text, sent.into_bytes()].concat())
            }
            Method::Post => {
                let sent = String::from_utf8_lossy(&visit.request.body).into_owned();
                inside.memory.insert(path.to_owned(), sent);
                let mut answer = page(303, Vec::new());
                let back = ("location".to_owned(), path.to_owned());
                answer.headers.push(back);
                answer
            }
        }
    }
}

impl GuestApp for PlainApp {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move { Ok(Self::page(&visit)) })
    }

    fn needs(&self, inside: &Inside, request: &PageRequest) -> Needs {
        if request.path != "/health" {
            return Needs::default();
        }
        let seconds = |what: &str| {
            let texts = inside.files.values().filter_map(|text| {
                let text = String::from_utf8_lossy(text);
                text.strip_prefix(what)?.parse::<u64>().ok()
            });
            Duration::from_secs(texts.sum())
        };
        Needs {
            computes: seconds(COMPUTES),
            waits: seconds(WAITS),
        }
    }

    fn command(&self, inside: &mut Inside, _: &[String]) -> CommandResult {
        let (exit_code, output) = match broken_file(inside) {
            Some(path) => (255, format!("syntax error in {path}")),
            None => (0, "no syntax errors".to_owned()),
        };
        CommandResult {
            exit_code,
            output: output.into_bytes(),
            truncated: false,
        }
    }
}

impl FakePlatform {
    fn in_files<T>(
        &self,
        call: PlatformCall,
        machine: &MachineId,
        act: impl FnOnce(&dyn GuestApp, &mut Inside) -> T,
    ) -> Result<T, PlatformError> {
        self.planned(call, || {
            let guest = self.running(machine)?;
            let mut inside = lock(&guest.inside);
            Ok(act(guest.app.as_ref(), &mut inside))
        })
    }
}

impl Workspace for FakePlatform {
    fn read_all<'a>(
        &'a self,
        machine: &'a MachineId,
    ) -> Answer<'a, Vec<SourceFile>, PlatformError> {
        Box::pin(async move {
            self.in_files(PlatformCall::Files, machine, |_, inside| {
                let files = inside.files.iter();
                files
                    .map(|(path, content)| SourceFile {
                        path: path.clone(),
                        content: content.clone(),
                    })
                    .collect()
            })
        })
    }

    fn write<'a>(
        &'a self,
        machine: &'a MachineId,
        files: &'a [SourceFile],
    ) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.in_files(PlatformCall::Files, machine, |_, inside| {
                let files = files.iter().cloned();
                inside
                    .files
                    .extend(files.map(|file| (file.path, file.content)));
            })
        })
    }

    fn remove<'a>(
        &'a self,
        machine: &'a MachineId,
        file: &'a FilePath,
    ) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.in_files(PlatformCall::Files, machine, |_, inside| {
                inside.files.remove(file);
            })
        })
    }

    fn run<'a>(
        &'a self,
        machine: &'a MachineId,
        command: &'a [String],
        limits: Limits,
    ) -> Answer<'a, CommandResult, PlatformError> {
        Box::pin(async move {
            let mut result = self.in_files(PlatformCall::Command, machine, |app, inside| {
                app.command(inside, command)
            })?;
            if result.output.len() > limits.bytes {
                result.output.truncate(limits.bytes);
                result.truncated = true;
            }
            Ok(result)
        })
    }
}

/// `Lost` is a request that never reached the app. After `LostButDone` the app did its work. The
/// caller sees no difference. Every other failure means that nothing was sent.
impl Dialer for FakePlatform {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let mut arrives = false;
            let planned = self.planned(PlatformCall::Send, || {
                arrives = true;
                self.running(machine)
            });
            let lost = match planned {
                Ok(_) => None,
                Err(PlatformError::Unknown { why }) => Some(DialError::NoAnswer { why }),
                Err(other) => {
                    let why = other.to_string();
                    return Err(DialError::NotReached { why });
                }
            };
            if let (Some(lost), false) = (&lost, arrives) {
                return Err(lost.clone());
            }
            let guest = self.running(machine).map_err(|error| {
                let why = error.to_string();
                DialError::NotReached { why }
            })?;
            let visit = Visit {
                machine,
                address: guest.address,
                request,
                inside: &guest.inside,
            };
            if !guest.is_in_time(request, limits.time) {
                let why = "the time limit".to_owned();
                return Err(DialError::NoAnswer { why });
            }
            // The app may ask other fakes, and this one too, so nothing is locked while it works.
            let page = guest.app.answer(visit).await?;
            if let Some(lost) = lost {
                return Err(lost);
            }
            if page.body.len() > limits.bytes {
                return Err(DialError::TooLarge);
            }
            Ok(page)
        })
    }
}

impl Identity for FakePlatform {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async move {
            let found = self.planned(PlatformCall::WhoIs, || Ok(self.at_address(address)));
            let found = found.map_err(|error| IdentityError::NoAnswer {
                why: error.to_string(),
            })?;
            found.ok_or(IdentityError::Nobody)
        })
    }
}
