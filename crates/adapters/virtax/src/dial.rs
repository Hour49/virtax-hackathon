use crate::Virtax;
use crate::error::platform;
use crate::http::{self, Reader};
use tokio::time::{Instant, timeout_at};
use tokio_stream::StreamExt;
use virtax::{Error, Missing, TunnelTo};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, PageRequest};
use yours_core::ports::platform::PlatformError;

/// One message to virtax holds at most 4 MiB.
const PIECE: usize = 64 << 10;

fn not_reached(error: &PlatformError) -> DialError {
    let why = error.to_string();
    DialError::NotReached { why }
}

/// virtax refused the tunnel. Only a clear refusal means that nothing was sent.
fn no_tunnel(error: Error) -> DialError {
    let error = platform(error);
    if let PlatformError::Unknown { why } = error {
        return DialError::NoAnswer { why };
    }
    not_reached(&error)
}

/// The tunnel broke while it was open, so the app may have the request already.
fn broken_tunnel(error: Error) -> DialError {
    if matches!(error, Error::Missing(Missing::NothingListens)) {
        return no_tunnel(error);
    }
    let why = error.to_string();
    DialError::NoAnswer { why }
}

impl Virtax {
    async fn exchange(
        &self,
        machine: &MachineId,
        request: &[u8],
        most: usize,
    ) -> Result<Page, DialError> {
        let to = TunnelTo::Port {
            port: self.app.port,
            address: None,
        };
        let pieces: Vec<_> = request.chunks(PIECE).map(<[u8]>::to_vec).collect();
        // Our side stays open until the answer is here. Some servers stop when it closes.
        let sent = tokio_stream::iter(pieces).chain(tokio_stream::pending());
        let machine = self.client.machine(machine.as_str());
        let mut answer = machine.tunnel(to, sent).await.map_err(no_tunnel)?;
        let mut reader = Reader::new(most);
        while let Some(bytes) = answer.next().await {
            if let Some(page) = reader.take(&bytes.map_err(broken_tunnel)?)? {
                return Ok(page);
            }
        }
        let why = "the app closed the connection too early".to_owned();
        Err(DialError::NoAnswer { why })
    }
}

/// Through virtax's own tunnel, which goes by the ID of the machine. An address could belong to
/// another machine by now, and a new fork does not have its own at first.
impl Dialer for Virtax {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let end = Instant::now() + limits.time;
            let request = http::request(request)?;
            match timeout_at(end, self.running(machine)).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => return Err(not_reached(&error)),
                Err(_) => {
                    let why = "virtax did not answer in time".to_owned();
                    return Err(DialError::NotReached { why });
                }
            }
            let exchange = self.exchange(machine, &request, limits.bytes);
            timeout_at(end, exchange).await.unwrap_or_else(|_| {
                let why = format!("nothing whole within {:?}", limits.time);
                Err(DialError::NoAnswer { why })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use virtax::{Conflict, Phase, Unavailable};

    #[test]
    fn only_a_clear_refusal_means_that_nothing_was_sent() {
        let asleep = || {
            Error::Conflict(Conflict::WrongPhase {
                phase: Phase::Hibernated,
                toward: None,
            })
        };
        let nothing_listens = || Error::Missing(Missing::NothingListens);
        let lost = || Error::Unavailable(Unavailable::NoLeader);
        let is_not_reached = |error| matches!(error, DialError::NotReached { .. });
        assert!(is_not_reached(no_tunnel(asleep())));
        assert!(is_not_reached(no_tunnel(nothing_listens())));
        assert!(!is_not_reached(no_tunnel(lost())));

        // It fell asleep while the app was working on the request.
        assert!(!is_not_reached(broken_tunnel(asleep())));
        assert!(is_not_reached(broken_tunnel(nothing_listens())));
        assert!(!is_not_reached(broken_tunnel(lost())));
    }
}
