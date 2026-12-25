//! The relay alone: this test has the other end of its pipe, and beside it runs a small app of ours. The demo itself always
//! reads, and gives each question one short answer, so it can't show these two limits.

use crate::{RELAY, class_app};
use demo::docker::{Cli, Docker, Image};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

/// What `relay.php` takes in one message.
static PIECE: [u8; 64 << 10] = [b'x'; 64 << 10];
const PIECES_OF_A_MIB: usize = 16;

/// Its connections are open, and it never reads.
const TAKES_NOTHING: &str = r#"
    $door = stream_socket_server('tcp://127.0.0.1:80', $no, $why) ?: exit("no door: $why\n");
    echo "listens\n";
    fgets(STDIN);
"#;

/// For each word it offers 64 KiB to its only connection, and says how many bytes were taken until now.
const OFFERS: &str = r#"
    $door = stream_socket_server('tcp://127.0.0.1:80', $no, $why) ?: exit("no door: $why\n");
    echo "listens\n";
    $one = stream_socket_accept($door, 60) ?: exit("nobody came\n");
    stream_set_blocking($one, false);
    [$piece, $taken] = [str_repeat('x', 65536), 0];
    while (fgets(STDIN) === "more\n") {
        $taken += (int) @fwrite($one, $piece);
        echo "$taken\n";
    }
    fclose($one);
    fgets(STDIN);
"#;

/// A container that runs this PHP. It ends and goes when its input ends, also when the test is killed.
struct Running {
    child: Child,
    from: BufReader<ChildStdout>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    fn new(image: &str, options: &[&str], code: &str) -> Self {
        let mut docker = Command::new("docker");
        docker.args(["run", "--rm", "--interactive"]).args(options);
        docker.args(["--entrypoint", "php", image, "-n", "-r", code]);
        let docker = docker.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = docker.spawn().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        Self { child, from }
    }

    fn gets(&mut self, bytes: &[u8]) {
        let to = self.child.stdin.as_mut().unwrap();
        to.write_all(bytes).unwrap();
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        line.trim_end().to_owned()
    }

    /// A message to the relay: its kind, the number of a connection, a length, and the bytes.
    fn says(&mut self, kind: char, number: u32, bytes: &[u8]) {
        let head = [number, u32::try_from(bytes.len()).unwrap()].map(u32::to_be_bytes);
        self.gets(&[&[kind as u8][..], &head.concat(), bytes].concat());
    }

    fn hears(&mut self) -> (char, u32, Vec<u8>) {
        let mut head = [0; 9];
        self.from.read_exact(&mut head).unwrap();
        let word = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
        let mut bytes = vec![0; word(5) as usize];
        self.from.read_exact(&mut bytes).unwrap();
        (char::from(head[0]), word(1), bytes)
    }
}

/// This app and the relay in one closed network, with the connection 2 from us to the app.
async fn beside(app: &str, name: &str) -> (Running, Running) {
    let Image(image) = Cli.build(&class_app()).await.unwrap();
    let name = format!("{name}-{}", std::process::id());
    let mut app = Running::new(&image, &["--name", &name, "--network", "none"], app);
    assert_eq!(app.line(), "listens");
    let network = format!("container:{name}");
    let mut relay = Running::new(&image, &["--network", &network], RELAY);
    assert_eq!(relay.hears(), ('r', 0, b"lo".to_vec()));
    relay.says('o', 2, b"");
    assert_eq!(relay.hears(), ('r', 2, vec![]));
    (app, relay)
}

/// It reads our messages one after the other, so its answer about a new connection comes after all that we said before.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn what_an_app_does_not_take_has_a_limit() {
    let (_app, mut relay) = beside(TAKES_NOTHING, "takes-nothing").await;
    let mut sends = |mebibytes: usize, then: u32| {
        for _ in 0..mebibytes * PIECES_OF_A_MIB {
            relay.says('b', 2, &PIECE);
        }
        relay.says('o', then, b"");
        relay.hears()
    };
    assert_eq!(sends(5, 4), ('r', 4, vec![]), "5 MiB may wait");
    // Much more than the limit, because the system takes some of it for the app.
    let over = "32 MiB wait, and the connection is not over";
    assert_eq!(sends(27, 6), ('x', 2, vec![]), "{over}");
    assert_eq!(relay.hears(), ('r', 6, vec![]), "only that one is over");
}

#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn while_we_take_nothing_the_relay_reads_nothing_more() {
    let (mut app, mut relay) = beside(OFFERS, "offers").await;
    let offered = 32 * PIECES_OF_A_MIB;
    let mut taken = 0;
    for _ in 0..offered {
        app.gets(b"more\n");
        taken = app.line().parse().unwrap();
    }
    // Some of it is in the relay, and in the pipes and sockets on the way to us.
    let most = offered * PIECE.len() / 2;
    assert!(taken < most, "it has taken {taken} bytes, and we none");
    // It was only a pause, so now all of it comes.
    app.gets(b"enough\n");
    let mut came = 0;
    let last = loop {
        match relay.hears() {
            ('b', 2, bytes) => came += bytes.len(),
            other => break other,
        }
    };
    assert_eq!((last, came), (('x', 2, vec![]), taken));
}
