use super::*;
use std::io::Write;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpSocket;
use yours_core::Answer;
use yours_core::secret::Secret;

/// Knows nobody, or never says.
struct Worker {
    silent: bool,
}

impl Identity for Worker {
    fn who_is(&self, _: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async {
            if self.silent {
                std::future::pending::<()>().await;
            }
            Err(IdentityError::Nobody)
        })
    }
}

fn config(key: &str) -> Config {
    let hour = Duration::from_secs(3600);
    Config {
        control: "127.0.0.1:1".parse().unwrap(),
        key: Secret::new(key.into()),
        limits: Limits {
            header_bytes: 100,
            body_bytes: 100,
            response_bytes: 100,
            per_address_connections: 2,
            total_connections: 2,
            identity_timeout: hour,
            request_timeout: hour,
            control_timeout: hour,
        },
    }
}

fn door(silent: bool) -> Door {
    Door::new(Arc::new(Worker { silent }), config("a key")).unwrap()
}

#[test]
fn a_key_that_no_header_can_hold_is_no_configuration() {
    for key in ["", "two\nlines"] {
        let door = Door::new(Arc::new(Worker { silent: true }), config(key));
        assert!(matches!(door, Err(ServeError::Configuration(_))));
    }
}

#[tokio::test]
async fn all_addresses_together_have_a_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    let server = tokio::spawn(accept(listener, Arc::new(door(true))));
    let mut open = Vec::new();
    for from in ["127.0.0.1:0", "127.0.0.2:0", "127.0.0.3:0"] {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind(from.parse().unwrap()).unwrap();
        open.push(socket.connect(at).await.unwrap());
    }
    let mut third = open.pop().unwrap();
    let mut answer = Vec::new();
    let ended = timeout(Duration::from_secs(10), third.read_to_end(&mut answer)).await;
    assert_eq!(ended.expect("the third got in").unwrap(), 0);
    for stream in open {
        let nothing = stream.try_read(&mut [0]).unwrap_err();
        assert_eq!(nothing.kind(), ErrorKind::WouldBlock);
    }
    server.abort();
}

/// The stream is in memory and holds 8 bytes, so tokio moves its clock by itself.
#[tokio::test(start_paused = true)]
async fn a_machine_that_does_not_take_its_answer_loses_its_place() {
    let (_machine, stream) = tokio::io::duplex(8);
    let door = door(false);
    let served = door.serve(stream, "10.0.0.1".parse().unwrap());
    let ended = timeout(Duration::from_secs(3600 * 24), served).await;
    assert!(ended.is_ok(), "it waits forever");
}

/// Takes this long for each answer.
struct Slow(Duration);

impl Identity for Slow {
    fn who_is(&self, _: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async {
            tokio::time::sleep(self.0).await;
            Ok(MachineId::new("fork-a").unwrap())
        })
    }
}

/// The app waits 4 seconds for all of it, so two slow lookups may not take the time of control.
#[tokio::test(start_paused = true)]
async fn the_two_lookups_share_their_time() {
    let hour = 3600;
    for (each, wanted) in [
        // Found after both, and before control is asked.
        (
            hour * 4 / 10,
            Failure::Refused("an app header is there twice"),
        ),
        (hour * 6 / 10, Failure::NotSaid),
    ] {
        let identity = Arc::new(Slow(Duration::from_secs(each)));
        let door = Door::new(identity, config("a key")).unwrap();
        let request = b"GET / HTTP/1.1\r\nx-app-step: 1\r\nx-app-step: 1\r\n\r\n";
        let answer = door.answer(&request[..], "10.0.0.1".parse().unwrap());
        assert_eq!(answer.await.err(), Some(wanted), "{each} s for each");
    }
}

/// Otherwise its request meets a closed connection, and it cannot tell "refused" from "don't know".
#[tokio::test(start_paused = true)]
async fn a_refused_machine_can_still_send_its_request() {
    let (mut machine, stream) = tokio::io::duplex(1024);
    let door = door(false);
    let asks = async {
        let mut head = [0; 12];
        machine.read_exact(&mut head).await.unwrap();
        machine.write_all(&[b'x'; 150]).await.unwrap();
        let mut rest = String::new();
        machine.read_to_string(&mut rest).await.unwrap();
        drop(machine);
        (head, rest)
    };
    let ((), (head, rest)) = tokio::join!(door.serve(stream, "10.0.0.1".parse().unwrap()), asks);
    assert_eq!(&head, b"HTTP/1.1 403");
    assert!(rest.ends_with(r#"{"error":"refused"}"#));
}

/// Waiting for the rest of a refused request must not give a machine more time than any other gets.
#[tokio::test(start_paused = true)]
async fn a_refused_machine_that_stays_loses_its_place_in_time() {
    let (_machine, stream) = tokio::io::duplex(1024);
    let door = door(false);
    let start = Instant::now();
    door.serve(stream, "10.0.0.1".parse().unwrap()).await;
    assert_eq!(start.elapsed().as_secs(), 3600);
}

#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Written {
    fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + 'static {
        let writer = self.clone();
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish()
    }

    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// "Refused" would be a lie to the app: nobody said no. The operator still reads why.
#[tokio::test(start_paused = true)]
async fn only_a_worker_that_is_late_is_no_refusal() {
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    for (silent, status, why) in [
        (true, "504", "the worker took too long"),
        (false, "403", "no machine has this address"),
    ] {
        let written = Written::default();
        let _guard = tracing::subscriber::set_default(written.subscriber());
        let (mut machine, stream) = tokio::io::duplex(1024);
        let door = door(silent);
        let mut answer = [0; 12];
        let ((), read) = tokio::join!(
            door.serve(stream, "10.0.0.1".parse().unwrap()),
            machine.read_exact(&mut answer)
        );
        read.unwrap();
        assert_eq!(answer, *format!("HTTP/1.1 {status}").as_bytes());
        let text = written.text();
        assert!(text.contains("refused") && text.contains(why), "{text}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_machine_cannot_fill_the_log() {
    let written = Written::default();
    // With only one subscriber in the program, tracing asks the thread that comes to a line first
    // whether anybody wants it, and that can be another test's.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(written.subscriber());
    let door = door(false);
    let address = "10.0.0.1".parse().unwrap();
    for _ in 0..1000 {
        door.report(address, Failure::Refused("a reason"));
    }
    tokio::time::advance(BETWEEN_LINES).await;
    door.report(address, Failure::Late);
    let text = written.text();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[1].contains("unsaid_before=999"), "{text}");
}
