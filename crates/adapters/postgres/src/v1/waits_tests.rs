//! While a read waits, the store writes into the caller's span what it waits for (spec 02, "A read has 1.5
//! seconds"). The server is a few bytes of ours, and tokio's clock stands still.

use super::pool::Pool;
use super::worlds::{Login, Tunnel, Tunnels};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::time::timeout;
use tracing::instrument::WithSubscriber;
use tracing::{Instrument, Level};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

/// "You are signed in", and "ready".
const WELCOME: &[u8] = b"R\0\0\0\x08\0\0\0\0Z\0\0\0\x05I";
/// "Done", and "ready".
const DONE: &[u8] = b"C\0\0\0\x08SET\0Z\0\0\0\x05I";

/// What the server still does before it stands still.
#[derive(Debug, Clone, Copy)]
enum Until {
    TheWayIn,
    SigningIn,
    /// It answers so many queries. The first one has the settings of the session.
    Queries(usize),
}

struct Machine(Until);

impl Tunnels for Machine {
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            if matches!(self.0, Until::TheWayIn) {
                std::future::pending::<()>().await;
            }
            let (ours, theirs) = tokio::io::duplex(4096);
            tokio::spawn(server(theirs, self.0));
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

async fn server(mut stream: DuplexStream, until: Until) -> io::Result<()> {
    rest(&mut stream).await?;
    if let Until::Queries(answered) = until {
        stream.write_all(WELCOME).await?;
        for _ in 0..answered {
            stream.read_u8().await?;
            rest(&mut stream).await?;
            stream.write_all(DONE).await?;
        }
    }
    // The connection stays open, and nothing comes any more.
    std::future::pending().await
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What stands in the span when a read is given up after a second and a half.
async fn waits_for(until: Until) -> String {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    async {
        let machine = MachineId::new("machine-1").unwrap();
        let pool = Pool::in_machine(Arc::new(Machine(until)), &machine, &login());
        let pool = Arc::new(pool);
        let span = tracing::info_span!("read", waits_for = tracing::field::Empty);
        let begins = pool.read().instrument(span.clone());
        let answer = timeout(Duration::from_millis(1500), begins).await;
        assert!(answer.is_err(), "it did not stand still: {until:?}");
        span.in_scope(|| tracing::info!("given up"));
    }
    .with_subscriber(subscriber)
    .await;
    let log = log.0.lock().unwrap().clone();
    String::from_utf8(log).unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_read_says_whether_it_waits_for_a_connection_or_for_a_statement() {
    for (until, expected) in [
        (Until::TheWayIn, "connection"),
        (Until::SigningIn, "connection"),
        // Signed in, and the settings of the session get no answer.
        (Until::Queries(0), "connection"),
        // The first statement of the read gets none.
        (Until::Queries(1), "statement"),
    ] {
        let log = waits_for(until).await;
        assert!(log.contains("given up"), "{log}");
        let says = log.contains(&format!("waits_for=\"{expected}\""));
        assert!(
            says || log.contains(&format!("waits_for={expected}")),
            "{until:?}: {log}"
        );
    }
}
