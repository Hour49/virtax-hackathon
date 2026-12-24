//! The thread that owns the connection. SQLite waits for the disk and for other processes, and here
//! that holds up nobody else.
//!
//! It takes the calls one by one, in the order they were made. So a write whose caller was cancelled
//! cannot land after a later one and bring back an old row.

use crate::{OpenError, WriteProbe, failed, open};
use rusqlite::{Connection, TransactionBehavior};
use std::path::Path;
use std::sync::{Arc, mpsc};
use tokio::sync::oneshot;
use yours_core::Answer;
use yours_core::ports::ledger::LedgerError;

pub struct Store {
    connection: Connection,
    probe: Option<Arc<dyn WriteProbe>>,
}

type Call = Box<dyn FnOnce(&mut Store) + Send>;

/// It ends when this is dropped and every call is answered.
#[derive(Debug)]
pub struct Thread(mpsc::Sender<Call>);

impl Store {
    /// One transaction. It has the write lock from the start, so what it reads stays true.
    fn write<T>(
        &mut self,
        change: impl FnOnce(&Connection) -> Result<T, LedgerError>,
    ) -> Result<T, LedgerError> {
        let begin = TransactionBehavior::Immediate;
        let transaction = self.connection.transaction_with_behavior(begin);
        let transaction = transaction.map_err(failed)?;
        let answer = change(&transaction)?;
        if let Some(probe) = &self.probe {
            transaction.cache_flush().map_err(failed)?;
            probe.uncommitted();
        }
        transaction.commit().map_err(failed)?;
        if let Some(probe) = &self.probe {
            probe.committed()?;
        }
        Ok(answer)
    }
}

fn stopped() -> LedgerError {
    failed("the thread of the ledger has stopped")
}

impl Thread {
    pub async fn start(path: &Path, probe: Option<Arc<dyn WriteProbe>>) -> Result<Self, OpenError> {
        let path = path.to_owned();
        let (calls, waiting) = mpsc::channel::<Call>();
        let (answer, opened) = oneshot::channel();
        let thread = std::thread::Builder::new().name("ledger".to_owned());
        let run = move || {
            let connection = match open::open(&path) {
                Ok(connection) => connection,
                Err(error) => {
                    // Nobody listens if the caller was cancelled.
                    let _ = answer.send(Err(error));
                    return;
                }
            };
            let _ = answer.send(Ok(()));
            let mut store = Store { connection, probe };
            for call in waiting {
                call(&mut store);
            }
        };
        let io = |why: String| OpenError::Io { why };
        thread.spawn(run).map_err(|error| io(error.to_string()))?;
        opened
            .await
            .map_err(|_| io("the thread of the ledger has stopped".to_owned()))??;
        Ok(Self(calls))
    }

    fn call<'a, T: Send + 'static>(
        &'a self,
        act: impl FnOnce(&mut Store) -> Result<T, LedgerError> + Send + 'static,
    ) -> Answer<'a, T, LedgerError> {
        Box::pin(async move {
            let (answer, answered) = oneshot::channel();
            let call: Call = Box::new(move |store| {
                // Nobody listens if the caller was cancelled.
                let _ = answer.send(act(store));
            });
            self.0.send(call).map_err(|_| stopped())?;
            answered.await.map_err(|_| stopped())?
        })
    }

    pub fn read<'a, T: Send + 'static>(
        &'a self,
        read: impl FnOnce(&Connection) -> Result<T, LedgerError> + Send + 'static,
    ) -> Answer<'a, T, LedgerError> {
        self.call(|store| read(&store.connection))
    }

    pub fn write<'a, T: Send + 'static>(
        &'a self,
        change: impl FnOnce(&Connection) -> Result<T, LedgerError> + Send + 'static,
    ) -> Answer<'a, T, LedgerError> {
        self.call(|store| store.write(change))
    }
}
