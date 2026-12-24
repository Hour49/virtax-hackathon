//! We have at most 16 connections, also when callers give up and the server stands still. The server is a few
//! bytes of ours, and tokio's clock stands still. `read_slow.rs` asks a real server.

use super::pool::Pool;
use super::worlds::{Login, Tunnel, Tunnels};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Waker};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

const MOST: usize = 16;
/// "You are signed in", and "ready".
const WELCOME: &[u8] = b"R\0\0\0\x08\0\0\0\0Z\0\0\0\x05I";
/// "Done", and "ready".
const DONE: &[u8] = b"C\0\0\0\x08SET\0Z\0\0\0\x05I";

struct Machine {
    opened: AtomicUsize,
    /// Until then it answers only the settings of a session and `BEGIN`.
    goes_on: watch::Sender<bool>,
}

impl Tunnels for Machine {
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            self.opened.fetch_add(1, Ordering::SeqCst);
            let (ours, theirs) = tokio::io::duplex(4096);
            tokio::spawn(server(theirs, self.goes_on.subscribe()));
            Ok(Box::new(ours) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, _: &MachineId) -> Result<Login, StoreError> {
        Ok(login())
    }
}

fn login() -> Login {
    Login {
        user: "app".to_owned(),
        password: Secret::new("synthetic".to_owned()),
        database: "school".to_owned(),
    }
}

/// Every message has its length in front, which counts itself.
async fn rest(from: &mut DuplexStream) -> io::Result<()> {
    let length = usize::try_from(from.read_i32().await?).unwrap();
    from.read_exact(&mut vec![0; length - 4]).await?;
    Ok(())
}

async fn server(mut stream: DuplexStream, mut goes_on: watch::Receiver<bool>) -> io::Result<()> {
    rest(&mut stream).await?;
    stream.write_all(WELCOME).await?;
    for number in 1.. {
        // An error is the end of the connection.
        stream.read_u8().await?;
        rest(&mut stream).await?;
        if number > 2 {
            let _ = goes_on.wait_for(|goes_on| *goes_on).await;
        }
        stream.write_all(DONE).await?;
    }
    Ok(())
}

/// As many reads as we may have connections, and each is given up while its statement runs.
async fn all_given_up() -> (Arc<Machine>, Arc<Pool>) {
    let machine = Arc::new(Machine {
        opened: AtomicUsize::new(0),
        goes_on: watch::Sender::new(false),
    });
    let name = MachineId::new("machine-1").unwrap();
    let pool = Arc::new(Pool::in_machine(machine.clone(), &name, &login()));
    let mut reads = Vec::new();
    for _ in 0..MOST {
        reads.push(pool.read().await.unwrap());
    }
    for read in reads {
        let mut asks = Box::pin(async move { read.batch("read", "SELECT 1").await });
        let mut context = Context::from_waker(Waker::noop());
        assert!(asks.as_mut().poll(&mut context).is_pending());
    }
    assert_eq!(machine.opened.load(Ordering::SeqCst), MOST);
    (machine, pool)
}

#[tokio::test(start_paused = true)]
async fn a_connection_that_was_given_up_keeps_its_place_until_the_server_has_answered() {
    let (machine, pool) = all_given_up().await;
    let next = timeout(Duration::from_secs(5), pool.read()).await;
    assert!(next.is_err(), "it did not wait for a place");
    assert_eq!(machine.opened.load(Ordering::SeqCst), MOST);

    machine.goes_on.send_replace(true);
    let next = timeout(Duration::from_secs(5), pool.write()).await;
    assert!(matches!(next, Ok(Ok(_))), "no place became free");
    // None of the old ones is used again.
    assert_eq!(machine.opened.load(Ordering::SeqCst), MOST + 1);
}

/// Otherwise nobody would ever read again, also when a new server is there.
#[tokio::test(start_paused = true)]
async fn a_server_that_never_answers_gives_the_places_back_in_the_end() {
    let (machine, pool) = all_given_up().await;
    sleep(Duration::from_secs(16)).await;
    let next = timeout(Duration::from_secs(5), pool.write()).await;
    assert!(matches!(next, Ok(Ok(_))), "no place became free");
    assert_eq!(machine.opened.load(Ordering::SeqCst), MOST + 1);
}
