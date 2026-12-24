//! Each version in a container of its own, and the line on which it asks for data. Who asks is decided here,
//! and nothing that an app says about itself counts: the line names the container, and the page that is open in
//! it names the machine.

use crate::docker::{NoWay, Pages};
use crate::wire;
use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{Door, Entrance, Waiting};
use control::shell::settings::Limits;
use control::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{HeaderValue, Request, Response};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{
    APP_HOST, CommandResult, DialError, Limits as PageLimits, Method, Page, PageRequest,
};
use yours_testkit::guest::{GuestApp, Inside, Visit};

/// As long as the router waits for an app, and as much as it takes from one.
const PAGE: PageLimits = PageLimits {
    time: Duration::from_secs(30),
    bytes: 5 << 20,
};

/// So many containers are kept for new files, beside the first four. The rules are in the spec, "Containers for new
/// versions". Not built yet. (guess)
pub const MOST_NEW: usize = 8;

/// So long somebody waits for a container, with its removal and its start. A page has less, so whoever is next has a
/// place by then. (a starting value)
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// The machine whose page is open now, as the header has it.
type Whose = Arc<Mutex<Option<HeaderValue>>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One set of files that runs. Nothing that people save is in it, so it can be every machine that has these files.
/// What a version writes on the container's own disk stays there until the container goes.
pub struct Container {
    pages: Arc<dyn Pages>,
    files: BTreeMap<FilePath, Vec<u8>>,
    one: tokio::sync::Mutex<()>,
    whose: Whose,
}

/// While it lives, the container asks for this machine. It ends with the page, also when nobody waits for that
/// any more.
struct OpenPage<'a>(&'a Whose);

impl Drop for OpenPage<'_> {
    fn drop(&mut self) {
        *lock(self.0) = None;
    }
}

impl Container {
    pub fn new(pages: Arc<dyn Pages>, files: Vec<SourceFile>) -> Self {
        let files = files.into_iter().map(|file| (file.path, file.content));
        Self {
            pages,
            files: files.collect(),
            one: tokio::sync::Mutex::default(),
            whose: Whose::default(),
        }
    }

    /// One page at a time, or the line would not know for which machine the app asks. Other versions have other
    /// containers, so they don't wait.
    async fn page(&self, machine: &MachineId, request: &PageRequest) -> Result<Page, DialError> {
        let _one = self.one.lock().await;
        *lock(&self.whose) = HeaderValue::from_str(machine.as_str()).ok();
        let _open = OpenPage(&self.whose);
        let connection = self.pages.connect().await.map_err(|why| {
            let why = why.to_string();
            DialError::NotReached { why }
        })?;
        wire::send(connection, APP_HOST, request, PAGE).await
    }

    /// Asks for the health page until there is an answer. `Err` says what is wrong.
    pub async fn is_up(&self) -> Result<(), String> {
        const EVERY: Duration = Duration::from_millis(100);
        const MOST: Duration = Duration::from_secs(60);
        let request = PageRequest {
            method: Method::Get,
            path: "/health".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let up = async {
            loop {
                let connection = match self.pages.connect().await {
                    Ok(connection) => connection,
                    // Apache is still starting.
                    Err(NoWay::NotTaken) => {
                        tokio::time::sleep(EVERY).await;
                        continue;
                    }
                    Err(NoWay::Gone(why)) => return Err(why),
                };
                return match wire::send(connection, APP_HOST, &request, PAGE).await {
                    Ok(page) if page.status == 200 => Ok(()),
                    Ok(page) => Err(format!("its health page says {}", page.status)),
                    Err(error) => Err(error.to_string()),
                };
            }
        };
        let up = tokio::time::timeout(MOST, up).await;
        up.unwrap_or_else(|_| Err(format!("it did not start within {} s", MOST.as_secs())))
    }
}

/// Every container of a run. What is different in the files of a fake machine says which one it is.
pub struct Containers {
    pub all: Vec<Arc<Container>>,
    /// The files of the image. They are in every machine too, because the builder reads the app there.
    pub image: BTreeMap<FilePath, Vec<u8>>,
}

impl GuestApp for Containers {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let its = {
                let inside = lock(visit.inside);
                let changed = || {
                    let files = inside.files.iter();
                    files.filter(|(path, content)| self.image.get(*path) != Some(*content))
                };
                let mut all = self.all.iter();
                all.find(|one| one.files.iter().eq(changed()))
            };
            let Some(container) = its else {
                let why = "no container has the files of this machine".to_owned();
                return Err(DialError::NotReached { why });
            };
            container.page(visit.machine, visit.request).await
        })
    }

    /// Only the builder asks, why an app does not start. No second answer is recorded, so nobody reads this one.
    fn command(&self, _: &mut Inside, _: &[String]) -> CommandResult {
        CommandResult {
            exit_code: 127,
            output: b"the demo runs no commands in its containers".to_vec(),
            truncated: false,
        }
    }
}

/// Where one container asks for data.
pub struct Line(pub Box<dyn Door>);

impl Line {
    /// `key` is the one that the endpoint wants from a doorman.
    pub fn serve(
        self,
        container: &Container,
        endpoint: Arc<DataEndpoint>,
        key: HeaderValue,
        limits: Limits,
    ) -> Waiting {
        let entrance = Entrance {
            door: self.0,
            site: Arc::new(Doorman {
                endpoint,
                key,
                whose: container.whose.clone(),
            }),
        };
        Waiting::start(entrance, limits)
    }
}

/// Does what the doorman does in the product: it says which machine asks.
struct Doorman {
    endpoint: Arc<DataEndpoint>,
    key: HeaderValue,
    whose: Whose,
}

impl Site for Doorman {
    fn answer<'a>(&'a self, mut request: Request<Vec<u8>>) -> Answered<'a> {
        let headers = request.headers_mut();
        // `insert` and `remove` take away all that the app has written there itself.
        headers.insert(KEY_HEADER, self.key.clone());
        match lock(&self.whose).clone() {
            Some(machine) => headers.insert(MACHINE_HEADER, machine),
            // No page is open. The endpoint refuses a request without a machine.
            None => headers.remove(MACHINE_HEADER),
        };
        self.endpoint.answer(request)
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        self.endpoint.in_place_of_an_answer(head, why)
    }
}
