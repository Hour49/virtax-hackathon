//! Every error of virtax, and which of ours it is.
//!
//! `Refused`, `NotNow` and `Full` promise that nothing happened. So whatever does not say that for
//! sure is `Unknown`, and so is an error that this version of the SDK does not know.

use virtax::{Conflict, Error, Exhausted, Missing, Unavailable};
use yours_core::ports::platform::PlatformError;

pub(crate) fn refused(why: impl Into<String>) -> PlatformError {
    PlatformError::Refused { why: why.into() }
}

pub(crate) fn not_now(why: impl Into<String>) -> PlatformError {
    PlatformError::NotNow { why: why.into() }
}

pub(crate) fn unknown(why: impl Into<String>) -> PlatformError {
    PlatformError::Unknown { why: why.into() }
}

pub(crate) fn platform(error: Error) -> PlatformError {
    let why = error.to_string();
    match error {
        Error::Invalid(_) | Error::Forbidden(_) => PlatformError::Refused { why },
        Error::Missing(missing) if is_ours(&missing) => PlatformError::Gone,
        // Something else is missing, such as a device or a file. The thing we asked about exists.
        Error::Missing(_) => PlatformError::Refused { why },
        Error::Conflict(conflict) if is_for_ever(&conflict) => PlatformError::Refused { why },
        Error::Conflict(_) => PlatformError::NotNow { why },
        // A full disk inside a guest. `Full` would make the fleet put other machines to sleep.
        Error::Exhausted(Exhausted::NoSpace { .. }) => PlatformError::Refused { why },
        Error::Exhausted(_) => PlatformError::Full { why },
        Error::Unavailable(unavailable) if is_a_no(&unavailable) => PlatformError::Refused { why },
        Error::Unavailable(_) | Error::Transport(_) => PlatformError::Unknown { why },
        _ => PlatformError::Unknown { why },
    }
}

/// For what happens inside a machine: virtax's own sentence without its details, because a guest
/// chooses the names of its files. An error ends in a log.
pub(crate) fn inside(error: Error) -> PlatformError {
    let sentence = error.reason().into_owned();
    match platform(error) {
        PlatformError::Refused { .. } => refused(sentence),
        PlatformError::NotNow { .. } => not_now(sentence),
        PlatformError::Full { .. } => PlatformError::Full { why: sentence },
        PlatformError::Gone => PlatformError::Gone,
        PlatformError::Unknown { .. } => unknown(sentence),
    }
}

fn is_ours(missing: &Missing) -> bool {
    matches!(
        missing,
        Missing::NoSuchMachine { .. }
            | Missing::NoSuchPoint { .. }
            | Missing::NoSuchDisk { .. }
            | Missing::NoSuchNetwork { .. }
    )
}

/// Asking again later does not help.
fn is_for_ever(conflict: &Conflict) -> bool {
    matches!(
        conflict,
        Conflict::PointFailed { .. }
            | Conflict::NeverReady { .. }
            | Conflict::DiskFrozen { .. }
            | Conflict::DiskInDoubt { .. }
            | Conflict::Mismatch { .. }
            | Conflict::OtherArchitecture { .. }
    )
}

/// virtax answered, and it cannot do this.
fn is_a_no(unavailable: &Unavailable) -> bool {
    matches!(
        unavailable,
        Unavailable::NotInApi
            | Unavailable::NotBuilt { .. }
            | Unavailable::NoFirmwareThere { .. }
            | Unavailable::RulesNotAgreed { .. }
    )
}

/// A step of a call was refused after an earlier step had changed something. The refusal alone
/// would say that nothing happened.
pub(crate) fn after_a_change(error: PlatformError) -> PlatformError {
    match error {
        PlatformError::Refused { why }
        | PlatformError::NotNow { why }
        | PlatformError::Full { why } => unknown(format!("done in part: {why}")),
        PlatformError::Gone | PlatformError::Unknown { .. } => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use virtax::{Architecture, Forbidden, Invalid, Phase, Transport, Unready};

    #[derive(Debug, PartialEq)]
    enum Ours {
        Refused,
        NotNow,
        Full,
        Gone,
        Unknown,
    }

    fn check(rows: Vec<(Error, Ours)>) {
        for (error, expected) in rows {
            let said = error.to_string();
            let ours = match platform(error) {
                PlatformError::Refused { .. } => Ours::Refused,
                PlatformError::NotNow { .. } => Ours::NotNow,
                PlatformError::Full { .. } => Ours::Full,
                PlatformError::Gone => Ours::Gone,
                PlatformError::Unknown { .. } => Ours::Unknown,
            };
            assert_eq!(ours, expected, "{said}");
        }
    }

    fn text() -> String {
        "x".to_owned()
    }

    #[test]
    fn only_our_four_kinds_of_things_can_be_gone() {
        let (name, reason, path) = (text(), text(), vec![]);
        check(
            [
                (
                    Missing::NoSuchMachine {
                        machine: "x".into(),
                    },
                    Ours::Gone,
                ),
                (Missing::NoSuchPoint { point: "x".into() }, Ours::Gone),
                (Missing::NoSuchDisk { disk: "x".into() }, Ours::Gone),
                (
                    Missing::NoSuchNetwork {
                        network: "x".into(),
                    },
                    Ours::Gone,
                ),
                (Missing::NoSuchDevice { name: text() }, Ours::Refused),
                (Missing::NothingListens, Ours::Refused),
                (Missing::NotFound { path }, Ours::Refused),
                (Missing::NoLicense, Ours::Refused),
                (Missing::Other { name, reason }, Ours::Refused),
            ]
            .map(|(error, ours)| (Error::Missing(error), ours))
            .into(),
        );
    }

    fn check_conflicts(rows: Vec<(Conflict, Ours)>) {
        let rows = rows.into_iter();
        check(
            rows.map(|(error, ours)| (Error::Conflict(error), ours))
                .collect(),
        );
    }

    #[test]
    fn a_conflict_can_end() {
        let (disk, machine) = (|| "d".into(), "m".into());
        let (name, reason, network) = (text(), text(), "n".into());
        let (phase, toward) = (Phase::Running, None);
        let (point, worker) = ("p".into(), "w".into());
        let what = Unready::Disk(disk());
        check_conflicts(vec![
            (Conflict::WrongPhase { phase, toward }, Ours::NotNow),
            (Conflict::NetworkInUse { network }, Ours::NotNow),
            (
                Conflict::DiskInUse {
                    disk: disk(),
                    machine,
                },
                Ours::NotNow,
            ),
            (
                Conflict::DiskHeld {
                    disk: disk(),
                    point,
                },
                Ours::NotNow,
            ),
            (
                Conflict::DiskNotLetGo {
                    disk: disk(),
                    worker,
                },
                Ours::NotNow,
            ),
            (Conflict::NotReady { what }, Ours::NotNow),
            (Conflict::Other { name, reason }, Ours::NotNow),
        ]);
    }

    #[test]
    fn a_conflict_that_is_for_ever_is_a_refusal() {
        let disk = || "d".into();
        let (point, why, device) = ("p".into(), text(), text());
        let (disk_architecture, machine) = (Architecture::Arm64, Architecture::X86_64);
        check_conflicts(vec![
            (Conflict::PointFailed { point, why }, Ours::Refused),
            (
                Conflict::NeverReady {
                    disk: disk(),
                    why: text(),
                },
                Ours::Refused,
            ),
            (Conflict::DiskFrozen { disk: disk() }, Ours::Refused),
            (Conflict::DiskInDoubt { disk: disk() }, Ours::Refused),
            (Conflict::Mismatch { device }, Ours::Refused),
            (
                Conflict::OtherArchitecture {
                    disk: disk(),
                    disk_architecture,
                    machine,
                },
                Ours::Refused,
            ),
        ]);
    }

    #[test]
    fn full_means_the_server_and_not_a_guest() {
        let (name, reason) = (text(), text());
        let (why, lacks) = (None, vec![]);
        check(
            [
                (Exhausted::NoRoom { why, lacks }, Ours::Full),
                (Exhausted::PoolFull, Ours::Full),
                (Exhausted::NoAddressFree { block: text() }, Ours::Full),
                (Exhausted::Other { name, reason }, Ours::Full),
                (Exhausted::NoSpace { path: vec![] }, Ours::Refused),
            ]
            .map(|(error, ours)| (Error::Exhausted(error), ours))
            .into(),
        );
    }

    #[test]
    fn what_may_have_happened_is_unknown() {
        let (name, reason) = (text(), text());
        let machine = || "m".into();
        let architecture = Architecture::X86_64;
        let (needs, agreed, waits_for) = (2, 1, vec![]);
        check(
            [
                (Unavailable::NoLeader, Ours::Unknown),
                (Unavailable::OutcomeUnknown { why: text() }, Ours::Unknown),
                (
                    Unavailable::Unreachable { machine: machine() },
                    Ours::Unknown,
                ),
                (
                    Unavailable::NotSettled {
                        machine: machine(),
                        on: "w".into(),
                    },
                    Ours::Unknown,
                ),
                (
                    Unavailable::DisksNotSaid { machine: machine() },
                    Ours::Unknown,
                ),
                (Unavailable::IoError { path: vec![] }, Ours::Unknown),
                (Unavailable::Other { name, reason }, Ours::Unknown),
                (Unavailable::NotInApi, Ours::Refused),
                (Unavailable::NotBuilt { what: text() }, Ours::Refused),
                (Unavailable::NoFirmwareThere { architecture }, Ours::Refused),
                (
                    Unavailable::RulesNotAgreed {
                        needs,
                        agreed,
                        waits_for,
                    },
                    Ours::Refused,
                ),
            ]
            .map(|(error, ours)| (Error::Unavailable(error), ours))
            .into(),
        );
        let (api, source) = (text(), || "x".into());
        check(vec![
            (
                Error::Transport(Transport::Broken { source: source() }),
                Ours::Unknown,
            ),
            (
                Error::Transport(Transport::Unreachable {
                    api,
                    source: source(),
                }),
                Ours::Unknown,
            ),
        ]);
    }

    #[test]
    fn a_wrong_request_is_refused() {
        check(vec![
            (Error::Invalid(Invalid::Refused), Ours::Refused),
            (Error::Forbidden(Forbidden::Unproven), Ours::Refused),
        ]);
    }

    #[test]
    fn a_refusal_after_a_change_does_not_say_that_nothing_happened() {
        let full = PlatformError::Full { why: text() };
        for error in [refused("x"), not_now("x"), full] {
            assert_eq!(after_a_change(error), unknown("done in part: x"));
        }
        assert_eq!(after_a_change(PlatformError::Gone), PlatformError::Gone);
        assert_eq!(after_a_change(unknown("x")), unknown("x"));
    }
}
