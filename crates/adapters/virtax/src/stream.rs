use crate::Virtax;
use crate::dial::{no_tunnel, not_reached};
use std::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};
use tokio_stream::Stream;
use virtax::{Error, Missing, TunnelTo};
use yours_core::ids::MachineId;
use yours_core::ports::guest::DialError;

/// How much we take before virtax has passed it on. After that, a write waits.
const AHEAD: usize = 64 << 10;

/// Bytes to and from one port of one machine. Dropping it closes the connection inside the machine.
pub struct MachineStream {
    /// What we write goes in here, and `Sent` gives it to virtax.
    sent: DuplexStream,
    received: Pin<Box<dyn Stream<Item = Result<Vec<u8>, Error>> + Send>>,
    /// What came and was not read yet.
    left: io::Cursor<Vec<u8>>,
}

impl fmt::Debug for MachineStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MachineStream").finish_non_exhaustive()
    }
}

/// Ends when the other side is shut down or dropped.
struct Sent(DuplexStream);

impl Stream for Sent {
    type Item = Vec<u8>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Vec<u8>>> {
        let mut bytes = vec![0; AHEAD];
        let mut buffer = ReadBuf::new(&mut bytes);
        // Reading from memory cannot fail.
        let read = ready!(Pin::new(&mut self.0).poll_read(context, &mut buffer));
        let length = buffer.filled().len();
        bytes.truncate(length);
        Poll::Ready((read.is_ok() && length > 0).then_some(bytes))
    }
}

impl Virtax {
    /// A connection to this port of this machine, by its ID, through virtax's tunnel. An address could
    /// belong to another machine by now, and whatever we say first, such as a password, would go there.
    ///
    /// The caller limits the time. `NotReached` means that nothing listens there or the machine is not
    /// one of ours that runs. That nothing listens can also show only at the first read, as
    /// `ConnectionRefused`.
    pub async fn stream(&self, machine: &MachineId, port: u16) -> Result<MachineStream, DialError> {
        self.running(machine)
            .await
            .map_err(|error| not_reached(&error))?;
        let to = TunnelTo::Port {
            port,
            address: None,
        };
        let (sent, theirs) = tokio::io::duplex(AHEAD);
        let machine = self.client.machine(machine.as_str());
        let received = machine.tunnel(to, Sent(theirs)).await.map_err(no_tunnel)?;
        Ok(MachineStream {
            sent,
            received,
            left: io::Cursor::default(),
        })
    }
}

/// virtax's own sentence, without anything that the machine chose.
fn broken(error: &Error) -> io::Error {
    let kind = if matches!(error, Error::Missing(Missing::NothingListens)) {
        io::ErrorKind::ConnectionRefused
    } else {
        io::ErrorKind::ConnectionReset
    };
    io::Error::new(kind, error.reason())
}

impl AsyncRead for MachineStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        loop {
            let before = buffer.filled().len();
            ready!(Pin::new(&mut self.left).poll_read(context, buffer))?;
            if buffer.filled().len() > before || buffer.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
            match ready!(self.received.as_mut().poll_next(context)) {
                Some(Ok(bytes)) => self.left = io::Cursor::new(bytes),
                Some(Err(error)) => return Poll::Ready(Err(broken(&error))),
                None => return Poll::Ready(Ok(())),
            }
        }
    }
}

impl AsyncWrite for MachineStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.sent).poll_write(context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.sent).poll_flush(context)
    }

    /// The machine sees the end of what we send, and can still answer.
    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.sent).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_stream::StreamExt;
    use virtax::Unavailable;

    /// What virtax would give and take.
    fn stream(received: Vec<Result<Vec<u8>, Error>>) -> (MachineStream, Sent) {
        let (sent, theirs) = tokio::io::duplex(AHEAD);
        let stream = MachineStream {
            sent,
            received: Box::pin(tokio_stream::iter(received)),
            left: io::Cursor::default(),
        };
        (stream, Sent(theirs))
    }

    #[tokio::test]
    async fn an_answer_in_pieces_is_read_whole_and_in_order() {
        let pieces = [&b"one"[..], b"", b"two", b"three"];
        let (mut stream, _sent) = stream(pieces.map(|piece| Ok(piece.to_vec())).into());
        let mut two = [0; 2];
        stream.read_exact(&mut two).await.unwrap();
        assert_eq!(&two, b"on");
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"etwothree");
    }

    /// Otherwise an answer that was cut off would look whole.
    #[tokio::test]
    async fn a_broken_tunnel_is_an_error_and_not_the_end() {
        for (error, kind) in [
            (
                Error::Missing(Missing::NothingListens),
                io::ErrorKind::ConnectionRefused,
            ),
            (
                Error::Unavailable(Unavailable::NoLeader),
                io::ErrorKind::ConnectionReset,
            ),
        ] {
            let (mut stream, _sent) = stream(vec![Ok(b"half".to_vec()), Err(error)]);
            let mut read = Vec::new();
            let end = stream.read_to_end(&mut read).await.unwrap_err();
            assert_eq!(end.kind(), kind);
            assert_eq!(read, b"half");
        }
    }

    #[tokio::test]
    async fn what_we_write_arrives_and_a_shutdown_ends_it() {
        let (mut stream, sent) = stream(vec![Ok(b"answer".to_vec())]);
        let question = vec![7; 3 * AHEAD];
        let write = async {
            stream.write_all(&question).await.unwrap();
            stream.shutdown().await.unwrap();
        };
        let ((), arrived) = tokio::join!(write, sent.collect::<Vec<_>>());
        assert_eq!(arrived.concat(), question);
        // The other direction is still open.
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert_eq!(answer, "answer");
    }

    #[tokio::test]
    async fn a_dropped_stream_ends_what_we_send() {
        let (stream, mut sent) = stream(vec![]);
        drop(stream);
        assert_eq!(sent.next().await, None);
    }

    /// A machine that takes nothing cannot fill our memory.
    #[tokio::test(start_paused = true)]
    async fn a_write_waits_when_nothing_is_taken() {
        let (mut stream, _sent) = stream(vec![]);
        let write = stream.write_all(&[0; 2 * AHEAD]);
        let hour = std::time::Duration::from_secs(3600);
        assert!(tokio::time::timeout(hour, write).await.is_err());
    }
}
