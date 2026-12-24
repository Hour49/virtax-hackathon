//! Each version in a container of its own, and the line on which it asks for data. Who asks is decided here,
//! and nothing that an app says about itself counts: the line names the container, and the page that is open in
//! it names the machine. Which container a machine has, says `homes.rs`.

use crate::docker::{Docker, DockerError, NewContainer, NoWay, Pages};
use crate::wire;
use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{Connection, Door, Entrance, Waiting};
use control::shell::settings::Limits;
use control::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{HeaderValue, Request, Response};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{
    APP_HOST, DialError, Limits as PageLimits, Method, Page, PageRequest,
};

/// As long as the router waits for an app, and as much as it takes from one.
const PAGE: PageLimits = PageLimits {
    time: Duration::from_secs(30),
    bytes: 5 << 20,
};

/// So many containers are kept for new files, beside the first four. The rules are in the spec, "Containers for new
/// versions". (guess)
pub const MOST_NEW: usize = 8;

/// So long a page waits for its container, with the removal of another one and with the start. It has to be less than the
/// 30 s that `control` gives a page. (a starting value)
pub const LONGEST_WAIT: Duration = Duration::from_secs(20);

/// Files of the app, by path.
pub type Files = BTreeMap<FilePath, Vec<u8>>;
/// The machine whose page is open now, as the header has it.
type Whose = Arc<Mutex<Option<HeaderValue>>>;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One set of files that runs. Nothing that people save is in it, so it can be every machine that has these files.
/// What a version writes on the container's own disk stays there until the container goes.
pub struct Container {
    pages: Arc<dyn Pages>,
    /// Those that are different from the image.
    pub files: Files,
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
    /// `NotReached`: nothing was sent.
    pub async fn page(
        &self,
        machine: &MachineId,
        request: &PageRequest,
    ) -> Result<Page, DialError> {
        let _one = self.one.lock().await;
        *lock(&self.whose) = HeaderValue::from_str(machine.as_str()).ok();
        let _open = OpenPage(&self.whose);
        let connection = self.pages.connect().await.map_err(|why| {
            let why = why.to_string();
            DialError::NotReached { why }
        })?;
        wire::send(connection, APP_HOST, request, PAGE).await
    }

    /// Its Apache may still be starting. `Err`: the container is gone, and why.
    async fn connection(&self) -> Result<Box<dyn Connection>, String> {
        const EVERY: Duration = Duration::from_millis(100);
        loop {
            match self.pages.connect().await {
                Ok(connection) => return Ok(connection),
                Err(NoWay::NotTaken) => tokio::time::sleep(EVERY).await,
                Err(NoWay::Gone(why)) => return Err(why),
            }
        }
    }

    /// Waits until its app takes a connection, and asks it nothing: what a changed app answers is for whoever tests it.
    /// The caller sets the limit.
    pub async fn listens(&self) -> Result<(), String> {
        self.connection().await.map(drop)
    }

    /// Asks for the health page as soon as somebody can answer. `Err` says what is wrong.
    pub async fn is_up(&self) -> Result<(), String> {
        const MOST: Duration = Duration::from_secs(60);
        let request = PageRequest {
            method: Method::Get,
            path: "/health".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let up = async {
            let connection = self.connection().await?;
            match wire::send(connection, APP_HOST, &request, PAGE).await {
                Ok(page) if page.status == 200 => Ok(()),
                Ok(page) => Err(format!("its health page says {}", page.status)),
                Err(error) => Err(error.to_string()),
            }
        };
        let up = tokio::time::timeout(MOST, up).await;
        up.unwrap_or_else(|_| Err(format!("it did not start within {} s", MOST.as_secs())))
    }
}

/// Why nobody can use a new container. It can be there all the same.
#[derive(Debug, thiserror::Error)]
pub enum NotMade {
    #[error("Docker could not start it: {0}")]
    Docker(DockerError),
    /// And what is up in its network.
    #[error(
        "Docker gave it a network although it was told not to ({0}), so nobody gets a page of it"
    )]
    NoWall(String),
}

/// Starts it, and looks whether it is shut in before anybody asks it for a page.
pub async fn begin(docker: &dyn Docker, new: NewContainer) -> Result<(Container, Line), NotMade> {
    let ways = docker.start(&new).await.map_err(NotMade::Docker)?;
    // Its own loopback, where our relay is, and nothing else.
    if ways.interfaces != ["lo"] {
        return Err(NotMade::NoWall(ways.interfaces.join(" ")));
    }
    let container = Container::new(ways.pages, new.files);
    Ok((container, Line(ways.questions)))
}

/// Where one container asks for data.
pub struct Line(pub Box<dyn Door>);

/// What answers on the lines.
#[derive(Clone)]
pub struct Data {
    pub endpoint: Arc<DataEndpoint>,
    /// The one that the endpoint wants from a doorman.
    pub key: HeaderValue,
    pub limits: Limits,
}

impl Data {
    /// As long as somebody has the answer.
    pub fn serves(&self, container: &Container, line: Line) -> Waiting {
        let entrance = Entrance {
            door: line.0,
            site: Arc::new(Doorman {
                endpoint: self.endpoint.clone(),
                key: self.key.clone(),
                whose: container.whose.clone(),
            }),
        };
        Waiting::start(entrance, self.limits)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// After that time, a check hears that the app gave no answer, and that counts against the change. Trouble of our own
    /// must come before.
    #[test]
    fn a_page_of_a_check_waits_longer_than_a_container_may_take() {
        let page = control::router::Settings::new("http", "localhost").answer_time;
        assert!(LONGEST_WAIT < page, "{LONGEST_WAIT:?} and {page:?}");
    }
}
