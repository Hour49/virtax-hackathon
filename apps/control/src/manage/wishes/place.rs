//! "Show us the place" (spec 12, part 2): somebody says which place in the app their wish is about, by a name that the app has for
//! it. **What goes to the AI is a name of our own list and never a piece of the page.**

use super::widget::POINTED;
use super::{Asks, Wishes};
use crate::frame::{Place, escape};
use crate::router::{NoPage, PointedAt};
use http::Method;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;
use yours_core::Answer;
use yours_core::ports::updates::ReleaseError;
use yours_core::secret::Secret;
use yours_pages::point::{Pointed, point};

/// The fields of a wish with a place, and the same in the address of a link.
pub const PLACE: &str = "place";
pub const PAGE: &str = "page";
/// The style files of the page may take so long together. The copy comes without those that take longer. Starting value.
const STYLE_TIME: Duration = Duration::from_secs(5);

/// What the app calls its links, headings and labels today.
pub trait KnownNames: Send + Sync {
    fn today(&self) -> Answer<'_, BTreeSet<String>, ReleaseError>;
}

/// Both names are from our list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub place: String,
    /// `None`: the page has a heading that we don't know.
    pub page: Option<String>,
}

impl Spot {
    /// It stands in front of the wish, and the person reads it before they send it.
    pub fn line(&self) -> String {
        match &self.page {
            Some(page) => format!("At \"{}\" on the page \"{page}\"", self.place),
            None => format!("At \"{}\"", self.place),
        }
    }

    /// For an address, behind what stands there already. Markup.
    pub fn query(&self) -> String {
        let place = format!("&amp;{PLACE}={}", in_an_address(&self.place));
        let page = self.page.as_deref().map(in_an_address);
        place + &page.map_or_else(String::new, |page| format!("&amp;{PAGE}={page}"))
    }
}

fn in_an_address(text: &str) -> String {
    let mut done = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            done.push(char::from(byte));
        } else {
            // A `String` takes everything that is written into it.
            let _ = write!(done, "%{byte:02X}");
        }
    }
    escape(&done)
}

/// What a request says about a place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Spotted {
    #[default]
    Nothing,
    At(Spot),
    /// It isn't on our list, or nobody could read that.
    Unknown,
}

impl Spotted {
    pub fn spot(&self) -> Option<&Spot> {
        match self {
            Self::At(spot) => Some(spot),
            Self::Nothing | Self::Unknown => None,
        }
    }
}

/// Why there is no list of places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoList {
    /// There is no page to ask for, so nobody was offered one.
    NotOpen,
    Failed,
    NoName,
}

/// A version can write a page that takes long to read, and the requests of all people use the same threads. So it is read on
/// another one. That one goes on when the person has gone, and `turn` is theirs until it ends: nobody has two of them.
async fn read(
    turn: OwnedMutexGuard<()>,
    html: Vec<u8>,
    names: BTreeSet<String>,
) -> Result<Pointed, NoList> {
    let reading = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        point(&html, &names).map_err(|_| NoList::Failed)
    });
    reading.await.unwrap_or_else(|error| {
        tracing::error!(%error, "a page to point at was not read to its end");
        Err(NoList::Failed)
    })
}

impl Wishes {
    /// Only on `app`: on `try` the wish is made already.
    pub(super) async fn spotted(&self, asks: &Asks<'_>) -> Spotted {
        if asks.query(POINTED).is_some() {
            return match self.parts.frame.pointed(asks.session, asks.view) {
                Some(PointedAt::Place { place, page }) => Spotted::At(Spot { place, page }),
                Some(PointedAt::Nothing) | None => Spotted::Nothing,
            };
        }
        let sent = |name| match *asks.request.method() {
            Method::POST => asks.sent(name),
            _ => asks.query(name).unwrap_or_default(),
        };
        let (place, page) = (sent(PLACE), sent(PAGE));
        if asks.place != Place::App || place.is_empty() && page.is_empty() {
            return Spotted::Nothing;
        }
        let names = match self.parts.names.today().await {
            Ok(names) => names,
            Err(error) => {
                tracing::error!(%error, "nobody can say if a place has a name of the app");
                return Spotted::Unknown;
            }
        };
        if !names.contains(&place) || !page.is_empty() && !names.contains(&page) {
            return Spotted::Unknown;
        }
        let page = Some(page).filter(|page| !page.is_empty());
        Spotted::At(Spot { place, page })
    }

    /// The page that is open in the frame, read with the names of today. It has at least one of them.
    async fn page_with_places(&self, asks: &Asks<'_>) -> Result<Pointed, NoList> {
        let turn = self.readings.of(asks.person()).await;
        let html = self.parts.frame.page_again(asks.session, asks.view).await;
        let html = html.map_err(|why| match why {
            NoPage::NotOpen => NoList::NotOpen,
            NoPage::Failed => NoList::Failed,
        })?;
        let names = self.parts.names.today().await.map_err(|error| {
            tracing::error!(%error, "nobody can say what the app calls its places");
            NoList::Failed
        })?;
        let pointed = read(turn, html, names).await?;
        if pointed.places().is_empty() {
            return Err(NoList::NoName);
        }
        Ok(pointed)
    }

    /// They want to click on the page that is open. The code opens the copy of it.
    pub(super) async fn points(&self, asks: &Asks<'_>) -> Result<Secret<String>, NoList> {
        let page = self.page_with_places(asks).await?;
        let frame = &self.parts.frame;
        let mut styles = vec![];
        let all = async {
            for path in page.styles() {
                styles.extend(frame.style_again(asks.session, asks.view, path).await);
            }
        };
        if tokio::time::timeout(STYLE_TIME, all).await.is_err() {
            tracing::warn!("a page to point at comes without all of its style");
        }
        let code = frame.points(asks.session, asks.view, page, styles);
        code.ok_or(NoList::Failed)
    }

    /// The names on the page that is open in the frame, each once and in the order of the page.
    pub(super) async fn places(&self, asks: &Asks<'_>) -> Result<Vec<Spot>, NoList> {
        let pointed = self.page_with_places(asks).await?;
        let mut spots: Vec<Spot> = vec![];
        for place in pointed.places() {
            if !spots.iter().any(|spot| spot.place == *place) {
                spots.push(Spot {
                    place: place.clone(),
                    page: pointed.page().map(str::to_owned),
                });
            }
        }
        Ok(spots)
    }
}

#[cfg(test)]
mod tests {
    use super::{Spot, read};
    use crate::manage::wishes::locks::Locks;
    use std::collections::BTreeSet;
    use std::future::{Future, ready};
    use std::sync::mpsc::{Sender, channel};
    use tokio::runtime::Builder;
    use tokio::task::spawn_blocking;
    use yours_testkit::build::person;

    /// There is one thread for such work, and it is busy until somebody sends or drops this.
    fn with_a_busy_thread<F: Future<Output = ()>>(test: impl FnOnce(Sender<()>) -> F) {
        let runtime = Builder::new_current_thread()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        runtime.block_on(async {
            let (goes_on, waits) = channel();
            spawn_blocking(move || waits.recv());
            test(goes_on).await;
        });
    }

    /// Whether it ends without waiting for anything.
    async fn ends_at_once(work: impl Future) -> bool {
        tokio::select! {
            biased;
            _ = work => true,
            () = ready(()) => false,
        }
    }

    fn page() -> (Vec<u8>, BTreeSet<String>) {
        let names = BTreeSet::from(["Assignments".to_owned()]);
        (b"<h1>Assignments</h1>".to_vec(), names)
    }

    /// Red when it is read here: then one hostile page holds up the requests of everybody.
    #[test]
    fn a_page_is_read_on_another_thread() {
        with_a_busy_thread(|goes_on| async move {
            let turn = Locks::default().of(&person("pupil-1")).await;
            let (html, names) = page();
            let mut reading = Box::pin(read(turn, html, names));
            assert!(!ends_at_once(&mut reading).await, "it was read here");
            goes_on.send(()).unwrap();
            let read = reading.await.ok().unwrap();
            assert_eq!(read.places(), ["Assignments"]);
        });
    }

    /// Red when it is off: whoever asks and leaves, again and again, has all of these threads.
    #[test]
    fn whoever_leaves_has_their_turn_until_the_page_is_read() {
        with_a_busy_thread(|goes_on| async move {
            let (locks, ben) = (Locks::default(), person("pupil-1"));
            let (html, names) = page();
            let reading = Box::pin(read(locks.of(&ben).await, html, names));
            assert!(!ends_at_once(reading).await);
            assert!(!ends_at_once(locks.of(&ben)).await, "a second one");
            // Other people don't wait for it.
            assert!(ends_at_once(locks.of(&person("pupil-2"))).await);
            goes_on.send(()).unwrap();
            drop(locks.of(&ben).await);
        });
    }

    #[test]
    fn a_name_in_an_address_is_only_a_name() {
        let spot = Spot {
            place: "Due & \"day\"?".to_owned(),
            page: Some("Elevă".to_owned()),
        };
        assert_eq!(
            spot.query(),
            "&amp;place=Due%20%26%20%22day%22%3F&amp;page=Elev%C4%83"
        );
    }
}
