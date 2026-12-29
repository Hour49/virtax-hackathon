//! Our end of the wire to one version. `relay.php` is the other end, and says what a message looks like. Many
//! connections go through it at the same time, in both directions.
//!
//! What comes out of it was next to hostile code, so it is a claim. Everything has a limit, and what doesn't fit
//! ends this wire and no other.

use control::shell::serve::{Connection, Door, NextConnection};
use std::collections::BTreeMap;
use std::future::pending;
use std::io::{self, Cursor, ErrorKind, Read};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::timeout;

#[cfg(test)]
mod limits;

/// The code of the relay, for `php -r`.
pub(super) const RELAY: &str = include_str!("relay.php");

/// Bytes in one message.
const PIECE: usize = 64 << 10;
/// What one connection may bring in all its life: the longest page with its head, and what its messages cost.
const MOST: usize = (5 << 20) + (128 << 10);
/// What a message costs us beside its bytes, or a page in very small pieces would fill our memory.
const COSTS: usize = 64;
/// And so much for connections that are over here already, until it takes the next page. The relay has not heard of
/// their end yet, but it does so soon.
const LATE: usize = 4 * MOST;
/// From the app at once. The relay lets others wait, and so do we (`Questions`).
const QUESTIONS: usize = 4;
/// Messages that the relay has not taken yet. Enough for the longest answer to each question.
const WAITING: usize = 512;
/// For its first word, because Docker starts it. On a busy computer that takes a while.
const START: Duration = Duration::from_secs(60);
/// For its word about a connection. It has nothing else to do.
const PATIENCE: Duration = Duration::from_secs(10);
/// For what it complained about before it ended, and so many bytes of it.
const LAST_WORDS: (Duration, u64) = (Duration::from_secs(2), 4 << 10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ready,
    Open,
    Bytes,
    Over,
}

struct Message {
    kind: Kind,
    number: u32,
    bytes: Vec<u8>,
}

impl Message {
    fn written(&self) -> Vec<u8> {
        let kind = match self.kind {
            Kind::Ready => b'r',
            Kind::Open => b'o',
            Kind::Bytes => b'b',
            Kind::Over => b'x',
        };
        // Never more than `PIECE`.
        let length = self.bytes.len() as u32;
        let number = self.number.to_be_bytes();
        [&[kind][..], &number, &length.to_be_bytes(), &self.bytes].concat()
    }

    async fn read(from: &mut (impl AsyncRead + Unpin)) -> Result<Self, String> {
        let ended = |_: io::Error| ENDED.to_owned();
        let kind = match from.read_u8().await.map_err(ended)? {
            b'r' => Some(Kind::Ready),
            b'o' => Some(Kind::Open),
            b'b' => Some(Kind::Bytes),
            b'x' => Some(Kind::Over),
            _ => None,
        };
        let number = from.read_u32().await.map_err(ended)?;
        let length = from.read_u32().await.map_err(ended)? as usize;
        // Before a byte of it is read.
        let kind = kind.filter(|_| length <= PIECE).ok_or(RUBBISH)?;
        let mut bytes = vec![0; length];
        from.read_exact(&mut bytes).await.map_err(ended)?;
        Ok(Self {
            kind,
            number,
            bytes,
        })
    }
}

const RUBBISH: &str = "its relay said what no relay says";
const HANGS: &str = "its relay does not answer";
const ENDED: &str = "its relay has ended";

/// Why there is no connection to an app.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoWay {
    /// It may still be starting.
    #[error("the app takes no connection")]
    NotTaken,
    /// This version is gone, and doesn't come back.
    #[error("{0}")]
    Gone(String),
}

/// A connection that is not over.
struct Open {
    /// What has come. The other end is with whoever reads it.
    bytes: mpsc::UnboundedSender<Vec<u8>>,
    /// How much may still come.
    left: usize,
    /// Until the relay says that it is ready, and what else it has to say then.
    is_ready: Option<oneshot::Sender<Vec<u8>>>,
}

enum State {
    Open {
        by_number: BTreeMap<u32, Open>,
        /// Ours are even.
        next: u32,
        /// See `LATE`.
        late: usize,
    },
    /// And why.
    Gone(String),
}

struct Shared {
    state: Mutex<State>,
    to_relay: mpsc::Sender<Message>,
    /// It hangs.
    given_up: Notify,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn says(&self, kind: Kind, number: u32, bytes: Vec<u8>) -> Result<(), String> {
        let message = Message {
            kind,
            number,
            bytes,
        };
        self.to_relay.try_send(message).map_err(|why| match why {
            TrySendError::Full(_) => {
                self.given_up.notify_one();
                HANGS.to_owned()
            }
            TrySendError::Closed(_) => ENDED.to_owned(),
        })
    }

    /// Everybody who waits for something of this version hears of it.
    fn is_gone(&self, why: String) {
        let mut state = self.state();
        if matches!(*state, State::Open { .. }) {
            *state = State::Gone(why);
        }
    }

    /// `None`: with the next number of ours.
    fn adds(
        self: &Arc<Self>,
        number: Option<u32>,
        is_ready: Option<oneshot::Sender<Vec<u8>>>,
    ) -> Result<Stream, NoWay> {
        let (sender, bytes) = mpsc::unbounded_channel();
        let open = Open {
            bytes: sender,
            left: MOST,
            is_ready,
        };
        let number = match &mut *self.state() {
            State::Gone(why) => return Err(NoWay::Gone(why.clone())),
            State::Open {
                by_number, next, ..
            } => {
                let number = number.unwrap_or(*next);
                if number == *next {
                    *next += 2;
                }
                by_number.insert(number, open);
                number
            }
        };
        Ok(Stream {
            number,
            bytes,
            rest: Cursor::default(),
            shared: self.clone(),
            place: None,
        })
    }

    /// `Err`: the relay is none of ours any more.
    fn takes(
        self: &Arc<Self>,
        message: Message,
        asked: &mpsc::Sender<Stream>,
    ) -> Result<(), String> {
        let Message {
            kind,
            number,
            bytes,
        } = message;
        if kind == Kind::Open {
            self.is_allowed(number)?;
            let stream = self.adds(Some(number), None);
            let stream = stream.map_err(|why| why.to_string())?;
            // If nobody takes it, it is dropped, and the app hears that it is over.
            let _ = asked.try_send(stream);
            return Ok(());
        }
        let mut state = self.state();
        let State::Open {
            by_number, late, ..
        } = &mut *state
        else {
            return Ok(());
        };
        let cost = COSTS + bytes.len();
        let Some(open) = by_number.get_mut(&number) else {
            *late += cost;
            if *late > LATE {
                return Err(RUBBISH.to_owned());
            }
            return Ok(());
        };
        if kind == Kind::Ready {
            if let Some(is_ready) = open.is_ready.take() {
                *late = 0;
                let _ = is_ready.send(bytes);
            }
            return Ok(());
        }
        open.left = open.left.saturating_sub(cost);
        if kind == Kind::Bytes && open.left > 0 {
            // An empty piece would look like the end.
            if !bytes.is_empty() {
                let _ = open.bytes.send(bytes);
            }
            return Ok(());
        }
        by_number.remove(&number);
        drop(state);
        if kind == Kind::Bytes {
            self.says(Kind::Over, number, vec![])?;
        }
        Ok(())
    }

    /// A question has an odd number that no open one has, and by its own count the relay has only so many open. A number may
    /// come again after its end. If its old `Stream` still lives then, dropping that one ends the new one too. Only a bad relay does
    /// this, and only to its own version.
    fn is_allowed(&self, number: u32) -> Result<(), String> {
        let state = self.state();
        let State::Open { by_number, .. } = &*state else {
            return Ok(());
        };
        let open = by_number.keys().filter(|open| *open % 2 == 1).count();
        if number.is_multiple_of(2) || by_number.contains_key(&number) || open >= QUESTIONS {
            return Err(RUBBISH.to_owned());
        }
        Ok(())
    }
}

/// One connection. When it is dropped, it is over at the other end too.
pub struct Stream {
    number: u32,
    bytes: mpsc::UnboundedReceiver<Vec<u8>>,
    /// The piece that somebody has begun to read.
    rest: Cursor<Vec<u8>>,
    shared: Arc<Shared>,
    /// One of `Questions`, as long as this one is in somebody's hands.
    place: Option<OwnedSemaphorePermit>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        let was_open = match &mut *self.shared.state() {
            State::Open { by_number, .. } => by_number.remove(&self.number).is_some(),
            State::Gone(_) => false,
        };
        if was_open {
            let _ = self.shared.says(Kind::Over, self.number, vec![]);
        }
    }
}

impl AsyncRead for Stream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.rest.position() == self.rest.get_ref().len() as u64 {
            // `None` is the end, and reads as nothing.
            let piece = ready!(self.bytes.poll_recv(context));
            self.rest = Cursor::new(piece.unwrap_or_default());
        }
        let read = Read::read(&mut self.rest, into.initialize_unfilled())?;
        into.advance(read);
        Poll::Ready(Ok(()))
    }
}

/// It never waits: nobody here writes more than one page or one answer into a connection.
impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let piece = bytes.get(..PIECE).unwrap_or(bytes);
        let sent = self.shared.says(Kind::Bytes, self.number, piece.to_vec());
        let sent = sent.map_err(|why| io::Error::new(ErrorKind::BrokenPipe, why));
        Poll::Ready(sent.map(|()| piece.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    /// Dropping it does that.
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// The way in. When it is dropped, nothing of the wire goes on.
pub struct Pipe {
    shared: Arc<Shared>,
    works: JoinHandle<()>,
    /// For a word of the relay about a connection.
    patience: Duration,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.works.abort();
    }
}

/// The way out: the app's questions for data. A version that is gone has none.
///
/// A question that is over for the relay can still be in our hands, with all that it brought. So the count of the relay is
/// not enough: the next one waits here until fewer than `QUESTIONS` of those before are left. So many can wait. For any
/// more, the app hears that its question is over.
pub struct Questions {
    asked: mpsc::Receiver<Stream>,
    places: Arc<Semaphore>,
}

impl Door for Questions {
    fn next(&mut self) -> NextConnection<'_> {
        Box::pin(async {
            // Nobody closes it, so there always is one in the end.
            let place = self.places.clone().acquire_owned().await.ok();
            match self.asked.recv().await {
                Some(mut stream) => {
                    stream.place = place;
                    Ok(Box::new(stream) as Box<dyn Connection>)
                }
                None => pending().await,
            }
        })
    }
}

pub struct Started {
    pub pipe: Pipe,
    pub questions: Questions,
    /// What is up in the network of the relay, by name. It is also the version's network.
    pub interfaces: Vec<String>,
}

/// Also when its task is only dropped, nobody waits for a wire that is gone.
struct Ends(Arc<Shared>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.is_gone("it was ended".to_owned());
    }
}

impl Pipe {
    /// Waits until the relay listens. `from` and `to` are its output and its input, and on `errors` it complains.
    pub async fn start(
        from: impl AsyncRead + Send + Unpin + 'static,
        to: impl AsyncWrite + Send + Unpin + 'static,
        errors: impl AsyncRead + Send + Unpin + 'static,
    ) -> Result<Started, NoWay> {
        let (to_relay, queue) = mpsc::channel(WAITING);
        let (asked, questions) = mpsc::channel(QUESTIONS);
        let (sender, is_ready) = oneshot::channel();
        let its_own = Open {
            bytes: mpsc::unbounded_channel().0,
            left: 0,
            is_ready: Some(sender),
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(State::Open {
                by_number: [(0, its_own)].into(),
                next: 2,
                late: 0,
            }),
            to_relay,
            given_up: Notify::new(),
        });
        let ends = Ends(shared.clone());
        let works = tokio::spawn(async move {
            let shared = &ends.0;
            let why = carries(shared, from, to, queue, asked).await;
            let words = if why == ENDED {
                last_words(errors).await
            } else {
                None
            };
            shared.is_gone(words.map_or(why, |words| format!("{ENDED}: {words}")));
        });
        let pipe = Self {
            shared,
            works,
            patience: PATIENCE,
        };
        let interfaces = pipe.hears(is_ready, START).await?;
        let interfaces = String::from_utf8_lossy(&interfaces);
        Ok(Started {
            pipe,
            questions: Questions {
                asked: questions,
                places: Arc::new(Semaphore::new(QUESTIONS)),
            },
            interfaces: interfaces.split_whitespace().map(str::to_owned).collect(),
        })
    }

    async fn hears(
        &self,
        is_ready: oneshot::Receiver<Vec<u8>>,
        most: Duration,
    ) -> Result<Vec<u8>, NoWay> {
        match timeout(most, is_ready).await {
            Ok(Ok(said)) => Ok(said),
            // The relay has said no, or it is not there any more.
            Ok(Err(_)) => Err(match &*self.shared.state() {
                State::Gone(why) => NoWay::Gone(why.clone()),
                State::Open { .. } => NoWay::NotTaken,
            }),
            Err(_) => {
                self.shared.given_up.notify_one();
                Err(NoWay::Gone(HANGS.to_owned()))
            }
        }
    }

    /// A new connection to the app.
    pub async fn connect(&self) -> Result<Stream, NoWay> {
        let (sender, is_ready) = oneshot::channel();
        let stream = self.shared.adds(None, Some(sender))?;
        let asked = self.shared.says(Kind::Open, stream.number, vec![]);
        asked.map_err(NoWay::Gone)?;
        self.hears(is_ready, self.patience).await?;
        Ok(stream)
    }
}

/// Messages in both directions, until the wire ends. The answer says why.
async fn carries(
    shared: &Arc<Shared>,
    from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    mut queue: mpsc::Receiver<Message>,
    asked: mpsc::Sender<Stream>,
) -> String {
    let writes = async {
        while let Some(message) = queue.recv().await {
            if to.write_all(&message.written()).await.is_err() {
                break;
            }
        }
        ENDED.to_owned()
    };
    let reads = async {
        let mut from = tokio::io::BufReader::with_capacity(PIECE, from);
        loop {
            let message = Message::read(&mut from).await;
            let taken = message.and_then(|message| shared.takes(message, &asked));
            if let Err(why) = taken {
                return why;
            }
        }
    };
    tokio::select! {
        why = reads => why,
        why = writes => why,
        () = shared.given_up.notified() => HANGS.to_owned(),
    }
}

/// Docker's, or those of the relay.
async fn last_words(errors: impl AsyncRead + Unpin) -> Option<String> {
    let (time, most) = LAST_WORDS;
    let mut words = Vec::new();
    let _ = timeout(time, errors.take(most).read_to_end(&mut words)).await;
    let words = String::from_utf8_lossy(&words).trim().to_owned();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{DuplexStream, duplex, empty};

    /// It is only there so that a fault ends the test.
    const LIMIT: Duration = Duration::from_secs(20);

    /// A relay that says what a test wants.
    struct Relay {
        hears: DuplexStream,
        says: DuplexStream,
    }

    impl Relay {
        async fn says(&mut self, kind: u8, number: u32, bytes: &[u8]) {
            let length = bytes.len() as u32;
            let head = [&[kind][..], &number.to_be_bytes(), &length.to_be_bytes()];
            self.says.write_all(&head.concat()).await.unwrap();
            // It may be cut off in the middle.
            let _ = self.says.write_all(bytes).await;
        }

        async fn hears(&mut self) -> (Kind, u32, Vec<u8>) {
            let message = timeout(LIMIT, Message::read(&mut self.hears)).await;
            let message = message.expect("nobody says anything to it").unwrap();
            (message.kind, message.number, message.bytes)
        }
    }

    async fn begun() -> (Pipe, Questions, Relay) {
        let ((ours_in, says), (ours_out, hears)) = (duplex(1 << 10), duplex(1 << 10));
        let mut relay = Relay { hears, says };
        let started = Pipe::start(ours_in, ours_out, empty());
        let (started, ()) = tokio::join!(started, relay.says(b'r', 0, b"lo eth0"));
        let started = started.unwrap();
        assert_eq!(started.interfaces, ["lo", "eth0"]);
        (started.pipe, started.questions, relay)
    }

    /// The app has taken it.
    async fn page(pipe: &Pipe, relay: &mut Relay) -> (Stream, u32) {
        let takes = async {
            let (kind, number, _) = relay.hears().await;
            assert_eq!(kind, Kind::Open);
            relay.says(b'r', number, b"").await;
            number
        };
        let (stream, number) = tokio::join!(pipe.connect(), takes);
        (stream.unwrap(), number)
    }

    async fn all(mut stream: impl AsyncRead + Unpin) -> Vec<u8> {
        let mut bytes = Vec::new();
        let whole = timeout(LIMIT, stream.read_to_end(&mut bytes)).await;
        whole.expect("it never ends").unwrap();
        bytes
    }

    #[tokio::test]
    async fn a_question_is_answered_while_its_page_is_being_made() {
        let (pipe, mut questions, mut relay) = begun().await;
        let (mut page, number) = page(&pipe, &mut relay).await;
        page.write_all(b"GET /").await.unwrap();
        assert_eq!(
            relay.hears().await,
            (Kind::Bytes, number, b"GET /".to_vec())
        );
        relay.says(b'b', number, b"the first half, ").await;

        relay.says(b'o', 1, b"").await;
        relay.says(b'b', 1, b"who am I?").await;
        let mut question = questions.next().await.unwrap();
        let mut asked = [0; 9];
        question.read_exact(&mut asked).await.unwrap();
        assert_eq!(&asked, b"who am I?");
        question.write_all(b"Ana").await.unwrap();
        drop(question);
        assert_eq!(relay.hears().await, (Kind::Bytes, 1, b"Ana".to_vec()));
        assert_eq!(relay.hears().await, (Kind::Over, 1, vec![]));

        relay.says(b'b', number, b"").await;
        relay.says(b'b', number, b"the second").await;
        relay.says(b'x', number, b"").await;
        assert_eq!(all(page).await, b"the first half, the second");
    }

    /// For the relay a question can be over while somebody here still works on it. An app that hangs up early and asks again
    /// is no bad one, so its next question waits.
    #[tokio::test]
    async fn no_more_than_four_questions_are_in_our_hands() {
        let (pipe, mut questions, mut relay) = begun().await;
        let mut ours = vec![];
        for number in [1, 3, 5, 7] {
            relay.says(b'o', number, b"").await;
            ours.push(questions.next().await.unwrap());
            relay.says(b'x', number, b"").await;
        }
        relay.says(b'o', 9, b"").await;
        relay.says(b'b', 9, b"and me?").await;
        relay.says(b'x', 9, b"").await;
        // When this page is there, all that the relay said before has been heard.
        page(&pipe, &mut relay).await;
        let mut fifth = questions.next();
        tokio::select! {
            biased;
            _ = &mut fifth => panic!("a fifth one"),
            () = std::future::ready(()) => {}
        }
        ours.pop();
        assert_eq!(all(fifth.await.unwrap()).await, b"and me?");
    }

    #[tokio::test]
    async fn a_relay_that_talks_nonsense_ends_its_wire() {
        let too_long = vec![0; PIECE + 1];
        let nonsense: [&[(u8, u32, &[u8])]; 5] = [
            &[(b'?', 2, b"")],
            &[(b'b', 2, &too_long)],
            // An even number is one of ours.
            &[(b'o', 4, b"")],
            &[(b'o', 1, b""), (b'o', 1, b"")],
            &[
                (b'o', 1, b""),
                (b'o', 3, b""),
                (b'o', 5, b""),
                (b'o', 7, b""),
                (b'o', 9, b""),
            ],
        ];
        for messages in nonsense {
            let (pipe, _questions, mut relay) = begun().await;
            let (page, _) = page(&pipe, &mut relay).await;
            for (kind, number, bytes) in messages {
                relay.says(*kind, *number, bytes).await;
            }
            assert_eq!(all(page).await, b"", "nobody waits for it");
            let why = pipe.connect().await.err();
            assert_eq!(why, Some(NoWay::Gone(RUBBISH.to_owned())));
        }
    }

    /// The rest of the wire goes on.
    #[tokio::test]
    async fn a_page_that_never_ends_is_cut_off() {
        let (pipe, _questions, mut relay) = begun().await;
        let (page_without_end, number) = page(&pipe, &mut relay).await;
        let piece = vec![b'x'; PIECE];
        let floods = async {
            for _ in 0..MOST / PIECE + 2 {
                relay.says(b'b', number, &piece).await;
            }
        };
        let (bytes, ()) = tokio::join!(all(page_without_end), floods);
        assert!(bytes.len() <= MOST, "{}", bytes.len());
        assert_eq!(relay.hears().await, (Kind::Over, number, vec![]));
        let (next, number) = page(&pipe, &mut relay).await;
        relay.says(b'b', number, b"well").await;
        relay.says(b'x', number, b"").await;
        assert_eq!(all(next).await, b"well");
    }

    /// Each costs us more than the byte in it.
    #[tokio::test]
    async fn a_page_in_very_small_pieces_is_cut_off_too() {
        let (pipe, _questions, mut relay) = begun().await;
        let (page, number) = page(&pipe, &mut relay).await;
        let piece = [&b"b"[..], &number.to_be_bytes(), &1_u32.to_be_bytes(), b"y"].concat();
        let many = piece.repeat(MOST / COSTS);
        let floods = async { relay.says.write_all(&many).await.unwrap() };
        let (bytes, ()) = tokio::join!(all(page), floods);
        assert!(bytes.len() * COSTS <= MOST, "{}", bytes.len());
        assert_eq!(relay.hears().await, (Kind::Over, number, vec![]));
    }

    /// It has heard that a page is over, and goes on with it.
    #[tokio::test]
    async fn a_relay_that_never_stops_is_given_up() {
        let (pipe, _questions, mut relay) = begun().await;
        let piece = vec![b'x'; PIECE];
        let most = LATE / (COSTS + PIECE);
        for goes_on in [most * 3 / 4, most * 3 / 4, most + 1] {
            let (over, number) = page(&pipe, &mut relay).await;
            drop(over);
            assert_eq!(relay.hears().await, (Kind::Over, number, vec![]));
            // So much can be on its way when it hears that. With the next page it counts anew.
            for _ in 0..goes_on {
                relay.says(b'b', number, &piece).await;
            }
        }
        let why = pipe.connect().await.err();
        assert_eq!(why, Some(NoWay::Gone(RUBBISH.to_owned())));
    }

    #[tokio::test]
    async fn an_app_that_takes_no_connection_is_not_gone() {
        let (pipe, _questions, mut relay) = begun().await;
        let refuses = async {
            let (_, number, _) = relay.hears().await;
            relay.says(b'x', number, b"").await;
        };
        let (none, ()) = tokio::join!(pipe.connect(), refuses);
        assert_eq!(none.err(), Some(NoWay::NotTaken));
        page(&pipe, &mut relay).await;
    }

    #[tokio::test]
    async fn everybody_hears_of_a_relay_that_has_ended() {
        let (pipe, _questions, mut relay) = begun().await;
        let (page, _) = page(&pipe, &mut relay).await;
        drop(relay);
        assert_eq!(all(page).await, b"");
        let why = pipe.connect().await.err();
        assert_eq!(why, Some(NoWay::Gone(ENDED.to_owned())));
    }

    #[tokio::test]
    async fn a_relay_that_never_began_says_why() {
        let words = &b"docker: no such container\n"[..];
        let none = Pipe::start(empty(), tokio::io::sink(), words).await.err();
        let why = "its relay has ended: docker: no such container".to_owned();
        assert_eq!(none, Some(NoWay::Gone(why)));
    }

    #[tokio::test]
    async fn a_relay_that_hangs_is_given_up() {
        let (mut pipe, _questions, mut relay) = begun().await;
        let (page, _) = page(&pipe, &mut relay).await;
        pipe.patience = Duration::ZERO;
        // It hears, and says nothing.
        let why = pipe.connect().await.err();
        assert_eq!(why, Some(NoWay::Gone(HANGS.to_owned())));
        assert_eq!(all(page).await, b"", "and nobody else waits");
        pipe.patience = PATIENCE;
        assert!(pipe.connect().await.is_err(), "it is not asked again");
    }

    /// Else the memory of our program would fill up with answers.
    #[tokio::test]
    async fn a_relay_that_takes_nothing_is_given_up() {
        let (pipe, _questions, mut relay) = begun().await;
        let (mut page, _) = page(&pipe, &mut relay).await;
        let writes = async { while page.write_all(b"more").await.is_ok() {} };
        writes.await;
        assert_eq!(all(page).await, b"");
        let why = pipe.connect().await.err();
        assert_eq!(why, Some(NoWay::Gone(HANGS.to_owned())));
    }
}
