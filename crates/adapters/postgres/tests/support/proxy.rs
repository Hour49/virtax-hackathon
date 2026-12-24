use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, JoinSet};

type Ack = oneshot::Sender<()>;
type Registry = Arc<Mutex<BTreeMap<i32, oneshot::Sender<Ack>>>>;
type Cut = (i32, Ack);

/// Relay all pool connections and select the COMMIT connection by PostgreSQL's startup
/// backend PID. Unlike socket ports, that identity survives Docker's forwarding proxies.
pub struct CutConnection {
    pub port: u16,
    cut: mpsc::UnboundedSender<Cut>,
    finish: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl CutConnection {
    pub async fn new(server_port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (cut, cuts) = mpsc::unbounded_channel();
        let (finish, finished) = oneshot::channel();
        let task = tokio::spawn(serve(listener, server_port, cuts, finished));
        Self {
            port,
            cut,
            finish,
            task,
        }
    }

    pub async fn cut(self, backend_pid: i32) -> HeldBackend {
        let (ack, done) = oneshot::channel();
        self.cut.send((backend_pid, ack)).unwrap();
        done.await
            .expect("proxy must acknowledge the selected connection cut");
        HeldBackend {
            finish: self.finish,
            task: self.task,
        }
    }
}

async fn serve(
    listener: TcpListener,
    server_port: u16,
    mut cuts: mpsc::UnboundedReceiver<Cut>,
    mut finished: oneshot::Receiver<()>,
) {
    let mut connections = JoinSet::new();
    let pending = Registry::default();
    loop {
        tokio::select! {
            _ = &mut finished => break,
            Some((pid, ack)) = cuts.recv() => {
                pending.lock().unwrap().remove(&pid).expect("COMMIT backend must belong to this proxy")
                    .send(ack).expect("COMMIT socket must still be connected");
            }
            accepted = listener.accept() => {
                let (client, _) = accepted.unwrap();
                let server = TcpStream::connect(("127.0.0.1", server_port)).await.unwrap();
                let (cut, receive_cut) = oneshot::channel();
                connections.spawn(relay(client, server, pending.clone(), cut, receive_cut));
            }
        }
    }
    connections.abort_all();
    while connections.join_next().await.is_some() {}
}

async fn relay(
    client: TcpStream,
    server: TcpStream,
    registry: Registry,
    cut: oneshot::Sender<Ack>,
    mut receive_cut: oneshot::Receiver<Ack>,
) {
    let (mut client_in, mut client_out) = client.into_split();
    let (mut server_in, mut server_out) = server.into_split();
    let forwarding = async {
        tokio::try_join!(
            tokio::io::copy(&mut client_in, &mut server_out),
            backend_frames(&mut server_in, &mut client_out, registry, cut),
        )
    };
    tokio::select! {
        result = forwarding => {
            result.expect("proxy forwarding failed before the requested cut");
            return;
        }
        ack = &mut receive_cut => {
            client_out.shutdown().await.unwrap();
            drop(client_in);
            drop(client_out);
            ack.expect("proxy must select this connection").send(()).unwrap();
        }
    }
    // Keep both backend halves alive until reconciliation finishes; the supervisor then
    // aborts this task. All bytes forwarded are the server's own responses.
    std::future::pending::<()>().await;
    drop((server_in, server_out));
}

async fn backend_frames(
    input: &mut OwnedReadHalf,
    output: &mut OwnedWriteHalf,
    registry: Registry,
    cut: oneshot::Sender<Ack>,
) -> std::io::Result<()> {
    let mut cut = Some(cut);
    loop {
        let mut header = [0_u8; 5];
        match input.read_exact(&mut header).await {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(error) => return Err(error),
        }
        let length = u32::from_be_bytes(header[1..5].try_into().unwrap()) as usize;
        assert!(
            (4..=16 * 1024 * 1024).contains(&length),
            "invalid test-server frame length"
        );
        let mut body = vec![0_u8; length - 4];
        input.read_exact(&mut body).await?;
        if header[0] == b'K' {
            assert_eq!(body.len(), 8, "Postgres 16 BackendKeyData shape");
            let pid = i32::from_be_bytes(body[..4].try_into().unwrap());
            registry
                .lock()
                .unwrap()
                .insert(pid, cut.take().expect("one startup per connection"));
            // The cancellation key in the remaining four bytes is only forwarded, never logged.
        }
        output.write_all(&header).await?;
        output.write_all(&body).await?;
    }
}

pub struct HeldBackend {
    finish: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl HeldBackend {
    pub async fn finish(self) {
        self.finish.send(()).unwrap();
        self.task.await.unwrap();
    }
}
