//! Byte streams to real machines with the class app.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{adapter, machine, operation};
use std::io::ErrorKind;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use yours_adapter_virtax::Virtax;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Limits, Workspace};

const PATIENCE: Duration = Duration::from_secs(30);

/// Apache starts a moment after the machine.
async fn listens(virtax: &Virtax, machine: &MachineId) {
    let ready = async {
        while exchange(virtax, machine, b"GET /health HTTP/1.0\r\n\r\n")
            .await
            .is_none_or(|answer| !answer.starts_with(b"HTTP/1.1 200"))
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(PATIENCE, ready).await.unwrap();
}

async fn exchange(virtax: &Virtax, machine: &MachineId, request: &[u8]) -> Option<Vec<u8>> {
    let mut stream = virtax.stream(machine, 80).await.ok()?;
    stream.write_all(request).await.ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.ok()?;
    Some(answer)
}

/// How many connections the app has open, as the machine itself sees it. 01 is "established".
async fn open(virtax: &Virtax, machine: &MachineId) -> usize {
    let count = "cat /proc/net/tcp /proc/net/tcp6 | awk '$2 ~ /:0050$/ && $4 == \"01\"' | wc -l";
    let command = ["sh", "-c", count].map(str::to_owned);
    let limits = Limits {
        time: Duration::from_secs(10),
        bytes: 1 << 10,
    };
    let said = virtax.run(machine, &command, limits).await.unwrap();
    String::from_utf8(said.output)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_stream_goes_both_ways_to_the_named_machine_and_closes() {
    let virtax = adapter().await;
    let (first, second) = (operation(), operation());
    let ((first, _), (second, _)) =
        tokio::join!(machine(&virtax, &first), machine(&virtax, &second));
    tokio::join!(listens(&virtax, &first), listens(&virtax, &second));

    // Two machines, and each answers for itself.
    let echo = |name: &str| SourceFile {
        path: FilePath::new("public/echo.php").unwrap(),
        content: format!("<?php echo '{name}:' . file_get_contents('php://input');").into(),
    };
    let body = b"0123456789".repeat(50_000);
    let head = format!(
        "POST /echo.php HTTP/1.0\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let request = [head.as_bytes(), &body].concat();
    for (machine, name) in [(&first, "first"), (&second, "second")] {
        virtax.write(machine, &[echo(name)]).await.unwrap();
        let answer = exchange(&virtax, machine, &request).await.unwrap();
        let wanted = [name.as_bytes(), b":", &body].concat();
        assert!(answer.ends_with(&wanted), "{} bytes", answer.len());
    }

    // Nothing listens on port 81. virtax can say so at once or when we read.
    match virtax.stream(&first, 81).await {
        Err(DialError::NotReached { .. }) => {}
        Err(other) => panic!("{other}"),
        Ok(mut stream) => {
            let end = stream.read_to_end(&mut Vec::new()).await.unwrap_err();
            assert_eq!(end.kind(), ErrorKind::ConnectionRefused);
        }
    }

    // One that is dropped leaves no connection behind in the machine.
    let before = open(&virtax, &second).await;
    let mut stream = virtax.stream(&second, 80).await.unwrap();
    stream.write_all(b"GET /health HTTP/1.1\r\n").await.unwrap();
    let becomes = async |wanted| {
        while open(&virtax, &second).await != wanted {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let opened = tokio::time::timeout(PATIENCE, becomes(before + 1)).await;
    opened.unwrap();
    drop(stream);
    let closed = tokio::time::timeout(Duration::from_secs(5), becomes(before)).await;
    assert!(closed.is_ok(), "the connection is still open");
}
