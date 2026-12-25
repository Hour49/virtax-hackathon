//! Which container a machine has (spec 09, "Containers for new versions"). The first four always stay. For new files there
//! are only so many places, and here it is decided who gets one, and who goes for it. Nobody here asks Docker:
//! `start/later.rs` makes and removes the containers, and prints what went wrong.

use crate::containers::{Container, Files, LONGEST_WAIT, lock};
use control::shell::serve::Waiting;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, OnceCell, mpsc, watch};
use tokio::time::timeout;
use yours_core::Answer;
use yours_core::formats::change::SourceFile;
use yours_core::ports::guest::{CommandResult, DialError, Page};
use yours_testkit::guest::{GuestApp, Inside, Visit};

#[cfg(test)]
mod tests;

/// For the first connection of a new app. One that died before that looks like one that is still starting, so only the time can
/// tell. It is less than `LONGEST_WAIT`: otherwise the page that waits gives up first, nobody finds out, and the next page
/// waits for the same container. (guess)
const START: Duration = Duration::from_secs(10);

/// A container for new files. When nobody has it any more, its line and its relay end.
pub struct Home {
    container: Container,
    /// On which its app asks for data.
    _line: Waiting,
    listens: OnceCell<Result<(), String>>,
    /// It takes no page any more.
    is_gone: AtomicBool,
}

impl Home {
    pub fn new(container: Container, line: Waiting) -> Self {
        Self {
            container,
            _line: line,
            listens: OnceCell::new(),
            is_gone: AtomicBool::new(false),
        }
    }

    /// Until its app takes a connection. The first page finds that out for all that wait with it: if each of them looked for
    /// itself, a later one could still get in, and the next new container would take its place while that page is open.
    async fn is_ready(&self, troubles: &mpsc::UnboundedSender<String>) -> Result<(), String> {
        let ready = self.listens.get_or_init(|| async {
            let listens = timeout(START, self.container.listens()).await;
            let listens = listens.unwrap_or_else(|_| Err("its app did not start".to_owned()));
            if let Err(why) = &listens {
                self.is_gone.store(true, Ordering::Relaxed);
                let _ = troubles.send(why.clone());
            }
            listens
        });
        ready.await.clone()
    }

    async fn page(&self, visit: &Visit<'_>) -> Result<Page, DialError> {
        let page = self.container.page(visit.machine, visit.request).await;
        if matches!(page, Err(DialError::NotReached { .. })) {
            self.is_gone.store(true, Ordering::Relaxed);
        }
        page
    }
}

/// `None`: nobody has made it yet. `Err` says why there is none.
type Made = Option<Result<Arc<Home>, String>>;

/// New files that need a container.
pub struct Order {
    /// Of the container. None is used twice, because Docker may still know the old one.
    pub name: String,
    pub files: Vec<SourceFile>,
    /// The name of one that has to be gone before.
    pub instead_of: Option<String>,
    made: watch::Sender<Made>,
}

impl Order {
    /// Everybody who waits for it hears of it.
    pub fn answer(self, made: Result<Home, String>) {
        self.made.send_replace(Some(made.map(Arc::new)));
    }
}

/// For whoever can ask Docker and print.
pub struct Wants {
    /// One after the other, in this order. So there are never more containers than places.
    pub orders: mpsc::UnboundedReceiver<Order>,
    pub troubles: mpsc::UnboundedReceiver<String>,
}

struct Place {
    name: String,
    files: Files,
    /// Pages that are open in it, or wait for it.
    open: usize,
    made: watch::Receiver<Made>,
}

impl Place {
    /// Its container never came, or is gone.
    fn is_empty(&self) -> bool {
        match &*self.made.borrow() {
            None => false,
            Some(Ok(home)) => home.is_gone.load(Ordering::Relaxed),
            Some(Err(_)) => true,
        }
    }
}

/// Whoever was asked for a page last stands at the end.
#[derive(Default)]
struct Places {
    all: Vec<Place>,
    /// So many had a name until now.
    names: usize,
}

impl Places {
    /// The first one like this.
    fn take(&mut self, is_it: impl Fn(&Place) -> bool) -> Option<Place> {
        let at = self.all.iter().position(is_it)?;
        Some(self.all.remove(at))
    }
}

#[derive(Default)]
struct Kept {
    places: Mutex<Places>,
    /// A page has ended.
    ended: Notify,
}

/// A page in the container with this name, from the moment when it gets its place. Until this is dropped, that one stays.
struct Open {
    name: String,
    kept: Arc<Kept>,
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut places = lock(&self.kept.places);
        if let Some(its) = places.all.iter_mut().find(|one| one.name == self.name) {
            its.open -= 1;
        }
        drop(places);
        self.kept.ended.notify_one();
    }
}

/// Every container of a run. What is different in the files of a machine says which one it has.
pub struct Homes {
    first: Vec<Arc<Container>>,
    /// The files of the image. They are in every machine too, because the builder reads the app there.
    pub image: Files,
    most: usize,
    kept: Arc<Kept>,
    /// Whoever comes first gets the next place.
    turn: tokio::sync::Mutex<()>,
    orders: mpsc::UnboundedSender<Order>,
    troubles: mpsc::UnboundedSender<String>,
}

impl Homes {
    /// `first` always stay. `most`: so many more can be there for new files.
    pub fn new(first: Vec<Arc<Container>>, image: Files, most: usize) -> (Self, Wants) {
        let (orders, to_make) = mpsc::unbounded_channel();
        let (troubles, to_print) = mpsc::unbounded_channel();
        let homes = Self {
            first,
            image,
            most,
            kept: Arc::default(),
            turn: tokio::sync::Mutex::default(),
            orders,
            troubles,
        };
        let wants = Wants {
            orders: to_make,
            troubles: to_print,
        };
        (homes, wants)
    }

    fn changed(&self, inside: &Mutex<Inside>) -> Files {
        let inside = lock(inside);
        let files = inside.files.iter();
        let changed = files.filter(|(path, content)| self.image.get(*path) != Some(*content));
        changed
            .map(|(path, content)| (path.clone(), content.clone()))
            .collect()
    }

    /// `None`: all places are taken, and each has a page open.
    fn place(&self, files: &Files) -> Option<(Open, watch::Receiver<Made>)> {
        let mut places = lock(&self.kept.places);
        let its_own = places.take(|one| one.files == *files);
        let mut place = match its_own {
            Some(place) if !place.is_empty() => place,
            // Nobody has these files, or their container is gone. Then that place is free.
            empty => {
                let has_room = empty.is_some() || places.all.len() < self.most;
                let goes = if has_room {
                    empty
                } else {
                    let goes = places.take(Place::is_empty);
                    Some(goes.or_else(|| places.take(|one| one.open == 0))?)
                };
                places.names += 1;
                let name = format!("new-{}", places.names);
                self.new_place(name, files, goes)
            }
        };
        place.open += 1;
        let made = place.made.clone();
        let open = Open {
            name: place.name.clone(),
            kept: self.kept.clone(),
        };
        places.all.push(place);
        Some((open, made))
    }

    /// And asks for its container. The one of `goes` makes room for it.
    fn new_place(&self, name: String, files: &Files, goes: Option<Place>) -> Place {
        let (sender, made) = watch::channel(None);
        let as_files = files.iter().map(|(path, content)| SourceFile {
            path: path.clone(),
            content: content.clone(),
        });
        // If nobody takes it, the demo ends, and then nobody waits for it either.
        let _ = self.orders.send(Order {
            name: name.clone(),
            files: as_files.collect(),
            instead_of: goes.map(|one| one.name),
            made: sender,
        });
        Place {
            name,
            files: files.clone(),
            open: 0,
            made,
        }
    }

    /// The container of these files, as soon as it takes pages.
    async fn home(&self, files: &Files) -> Result<(Open, Arc<Home>), String> {
        let (open, mut made) = {
            // Nobody waits for Docker in here, or a slow one would stop everybody who has a version.
            let _turn = self.turn.lock().await;
            loop {
                match self.place(files) {
                    Some(place) => break place,
                    None => self.kept.ended.notified().await,
                }
            }
        };
        let made = made.wait_for(Option::is_some).await;
        let made = made.ok().and_then(|made| made.clone());
        let home = made.unwrap_or_else(|| Err("the demo ends".to_owned()))?;
        home.is_ready(&self.troubles).await?;
        Ok((open, home))
    }
}

impl GuestApp for Homes {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let files = self.changed(visit.inside);
            if let Some(first) = self.first.iter().find(|one| one.files == files) {
                return first.page(visit.machine, visit.request).await;
            }
            let home = timeout(LONGEST_WAIT, self.home(&files)).await;
            let home = home.unwrap_or_else(|_| {
                let why = format!(
                    "its container was not there within {} s. Docker is slow, or every container has a page open",
                    LONGEST_WAIT.as_secs()
                );
                let _ = self.troubles.send(why.clone());
                Err(why)
            });
            // Never `NoAnswer`: the builder would count that against the change.
            let (_open, home) = home.map_err(|why| DialError::NotReached { why })?;
            home.page(&visit).await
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
