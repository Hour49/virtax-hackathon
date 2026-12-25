//! Where a machine stands, and whether a wait for it is over.

use crate::error::{not_now, refused, unknown};
use yours_core::ports::platform::{Phase, PlatformError};

/// The part of a virtax machine that says where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stand {
    pub phase: virtax::Phase,
    /// It differs from `phase` while the machine is on its way.
    pub wanted: virtax::Phase,
    /// The program in it ended.
    pub ended: bool,
    /// Why its last start, hibernation or move was called off.
    pub called_off: Option<String>,
    /// It was a start. A machine that was stopped after a sleep that failed is only stopped.
    pub not_started: bool,
    /// Why it is not yet where it is wanted.
    pub waiting: Option<String>,
}

impl From<&virtax::Machine> for Stand {
    fn from(machine: &virtax::Machine) -> Self {
        let off = machine.called_off.as_ref();
        Self {
            phase: machine.phase,
            wanted: machine.wanted,
            ended: machine.ended.is_some(),
            called_off: off.map(|off| off.why.clone()),
            not_started: off.is_some_and(|off| off.doing == virtax::Doing::Start),
            waiting: machine.waiting.clone(),
        }
    }
}

impl Stand {
    pub(crate) fn phase(&self) -> Result<Phase, PlatformError> {
        if self.phase != self.wanted {
            return Ok(Phase::Moving);
        }
        match self.phase {
            virtax::Phase::Running => Ok(Phase::Running),
            virtax::Phase::Hibernated => Ok(Phase::Asleep),
            virtax::Phase::Stopped if self.failed() => Ok(Phase::Failed),
            virtax::Phase::Stopped => Ok(Phase::Stopped),
            // Only the live database is paused, while a switch takes its point.
            virtax::Phase::Paused => Err(not_now("the machine is paused")),
            other => Err(unknown(format!("a phase that we do not know: {other}"))),
        }
    }

    fn failed(&self) -> bool {
        self.ended || self.not_started
    }

    pub(crate) fn is_at(&self, goal: virtax::Phase) -> bool {
        self.phase == goal && self.wanted == goal
    }

    /// `None`: the machine is still on its way.
    pub(crate) fn reached(&self, goal: virtax::Phase) -> Option<Result<(), PlatformError>> {
        if self.is_at(goal) {
            return Some(Ok(()));
        }
        if self.phase != self.wanted {
            return None;
        }
        let why = match &self.called_off {
            Some(why) => format!("the machine is {}: {why}", self.phase),
            None => format!("the machine is {}", self.phase),
        };
        Some(Err(
            if self.phase == virtax::Phase::Stopped && self.failed() {
                refused(why)
            } else {
                not_now(why)
            },
        ))
    }

    /// The time is over, and the machine is still on its way.
    pub(crate) fn too_late(&self) -> PlatformError {
        let waiting = self.waiting.as_deref().unwrap_or("no reason given");
        unknown(format!(
            "still {}, on its way to {}: {waiting}",
            self.phase, self.wanted
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use virtax::Phase as Theirs;

    fn stand(phase: Theirs, wanted: Theirs) -> Stand {
        Stand {
            phase,
            wanted,
            ended: false,
            called_off: None,
            not_started: false,
            waiting: None,
        }
    }

    #[test]
    fn a_machine_on_its_way_is_moving() {
        let starting = stand(Theirs::Stopped, Theirs::Running);
        assert_eq!(starting.phase(), Ok(Phase::Moving));
        assert_eq!(starting.reached(Theirs::Running), None);
        let falling_asleep = stand(Theirs::Running, Theirs::Hibernated);
        assert_eq!(falling_asleep.phase(), Ok(Phase::Moving));
        assert_eq!(falling_asleep.reached(Theirs::Running), None);
    }

    #[test]
    fn a_wait_ends_where_the_machine_rests() {
        let asleep = stand(Theirs::Hibernated, Theirs::Hibernated);
        assert_eq!(asleep.phase(), Ok(Phase::Asleep));
        assert_eq!(asleep.reached(Theirs::Hibernated), Some(Ok(())));
        let not_running = asleep.reached(Theirs::Running);
        assert!(matches!(
            not_running,
            Some(Err(PlatformError::NotNow { .. }))
        ));
    }

    /// virtax goes back to running, and says why.
    #[test]
    fn a_sleep_that_was_called_off_is_not_done() {
        let still_running = Stand {
            called_off: Some("the pool is full".to_owned()),
            ..stand(Theirs::Running, Theirs::Running)
        };
        assert_eq!(still_running.phase(), Ok(Phase::Running));
        let sleep = still_running.reached(Theirs::Hibernated);
        let why = not_now("the machine is running: the pool is full");
        assert_eq!(sleep, Some(Err(why)));
    }

    #[test]
    fn a_machine_that_ended_or_could_not_start_has_failed() {
        let stopped = stand(Theirs::Stopped, Theirs::Stopped);
        assert_eq!(stopped.phase(), Ok(Phase::Stopped));
        let ended = Stand {
            ended: true,
            ..stopped.clone()
        };
        let not_started = Stand {
            called_off: Some("its point failed".to_owned()),
            not_started: true,
            ..stopped
        };
        for failed in [ended, not_started] {
            assert_eq!(failed.phase(), Ok(Phase::Failed));
            let arrived = failed.reached(Theirs::Running);
            assert!(matches!(arrived, Some(Err(PlatformError::Refused { .. }))));
        }
    }

    #[test]
    fn a_paused_machine_is_not_called_running() {
        let paused = stand(Theirs::Paused, Theirs::Paused);
        assert!(matches!(paused.phase(), Err(PlatformError::NotNow { .. })));
    }

    #[test]
    fn a_wait_that_takes_too_long_says_what_virtax_waits_for() {
        let waiting = Stand {
            waiting: Some("no worker has room".to_owned()),
            ..stand(Theirs::Stopped, Theirs::Running)
        };
        let why = "still stopped, on its way to running: no worker has room";
        assert_eq!(waiting.too_late(), unknown(why));
    }
}
