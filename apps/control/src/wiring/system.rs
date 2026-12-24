//! The real clock and real random bytes.

use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};
use yours_core::ports::system::{Clock, Ids};
use yours_core::time::Time;

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Time {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).ok();
        since
            .and_then(|since| Time::from_seconds(since.as_secs()).ok())
            .unwrap_or_else(|| give_up("the clock of this computer is wrong"))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemIds;

impl Ids for SystemIds {
    fn random(&self) -> [u8; 16] {
        random().unwrap_or_else(|_| give_up("no random bytes"))
    }
}

pub(super) fn random<const N: usize>() -> std::io::Result<[u8; N]> {
    let mut bytes = [0; N];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The ports can't say that they failed. An ID that can be guessed, or a pass from the wrong year,
/// would be worse than no program.
fn give_up(why: &str) -> ! {
    tracing::error!("{why}");
    std::process::abort()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_different_and_the_time_is_after_this_was_written() {
        assert_ne!(SystemIds.random(), SystemIds.random());
        assert!(SystemClock.now().seconds() > 1_798_000_000);
    }
}
