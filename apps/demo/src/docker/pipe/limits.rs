//! A relay that says nothing, and one that says too much at its end. The clock stands still, and jumps as soon as everybody
//! only waits. So the minute costs no time, and what has passed is exactly what somebody would wait.

use super::{NoWay, Pipe};
use std::io::Cursor;
use tokio::io::{AsyncWriteExt, duplex, empty, sink};
use tokio::time::Instant;

fn gone(why: &str) -> Option<NoWay> {
    Some(NoWay::Gone(why.to_owned()))
}

/// The program makes one container after the other. So this relay would hold the whole start, and later everybody who needs a new
/// version. On a busy computer Docker takes a while to start it, so nobody gives it up earlier either.
#[tokio::test(start_paused = true)]
async fn a_relay_that_never_says_a_word_is_given_up_after_a_minute() {
    let (ours, _silent) = duplex(1);
    let began = Instant::now();
    let started = Pipe::start(ours, sink(), empty()).await;
    assert_eq!(started.err(), gone("its relay does not answer"));
    assert_eq!(began.elapsed().as_secs(), 60);
}

/// `docker` can go on without a word when its container has ended. What it has said until then is what people read.
#[tokio::test(start_paused = true)]
async fn the_last_words_of_a_relay_end_after_two_seconds() {
    let (errors, mut docker) = duplex(1 << 10);
    let words = b"docker: no such container\n";
    docker.write_all(words).await.unwrap();
    let began = Instant::now();
    let started = Pipe::start(empty(), sink(), errors).await;
    let why = "its relay has ended: docker: no such container";
    assert_eq!(started.err(), gone(why));
    assert_eq!(began.elapsed().as_secs(), 2);
}

/// They are printed on a terminal. The first ones say what was wrong.
#[tokio::test]
async fn a_flood_of_last_words_is_cut_off() {
    let first = "docker: no such container\n";
    let flood = format!("{first}{}", "x".repeat(1 << 20));
    let started = Pipe::start(empty(), sink(), Cursor::new(flood)).await;
    let why = started.err().unwrap().to_string();
    let words = why.strip_prefix("its relay has ended: ").unwrap();
    assert!(words.starts_with(first), "{words:.99}");
    assert!(words.len() <= 4 << 10, "{} bytes", words.len());
}
