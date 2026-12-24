use crate::error::{platform, unknown};
use crate::{Virtax, within};
use virtax::{Bytes, Health, Member, Overcommit};
use yours_core::Answer;
use yours_core::ports::platform::{Capacity, PlatformError, Room};

/// virtax's own ratio for a server that was given none.
const UNSET: Overcommit = Overcommit::Times(2.0);

/// What the server says about its memory. Each number is missing until it has said it.
#[derive(Debug, Clone, Copy)]
struct Said {
    total: Option<Bytes>,
    in_use: Option<Bytes>,
    given: Option<Bytes>,
    overcommit: Option<Overcommit>,
}

/// A number that is missing must not count as 0: the server would look empty or full.
fn room(said: Said) -> Result<Room, PlatformError> {
    let known = |bytes: Option<Bytes>, what: &str| {
        let bytes = bytes.ok_or_else(|| unknown(format!("the server does not say its {what}")))?;
        Ok(bytes.get())
    };
    let total_bytes = known(said.total, "memory")?;
    Ok(Room {
        total_bytes,
        free_bytes: total_bytes.saturating_sub(known(said.in_use, "used memory")?),
        declared_bytes: known(said.given, "declared memory")?,
        ratio_percent: ratio_percent(said.overcommit.unwrap_or(UNSET))?,
    })
}

/// Rounded down, so that we never count on more room than virtax gives.
fn ratio_percent(overcommit: Overcommit) -> Result<u32, PlatformError> {
    match overcommit {
        // virtax then looks only at the free memory.
        Overcommit::Disabled => Ok(u32::MAX),
        Overcommit::Times(times) if times.is_finite() && times >= 0.0 => {
            // 1.1 * 100.0 is a bit more than 110, and 1.15 * 100.0 a bit less than 115.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let percent = (times * 100.0 + 1e-6).floor() as u32;
            Ok(percent)
        }
        Overcommit::Times(_) => Err(unknown("the server has a strange overcommit ratio")),
        _ => Err(unknown("the server has an overcommit that we do not know")),
    }
}

impl Capacity for Virtax {
    /// virtax counts `declared_bytes` at every call. The server reports its free memory only every
    /// few seconds, so just after a start or a sleep that number is old.
    fn room(&self) -> Answer<'_, Room, PlatformError> {
        Box::pin(within(self.short, async move {
            let nodes = self.client.nodes().await.map_err(platform)?;
            let mut workers = nodes.members.iter().filter_map(|member| match member {
                Member::Worker(worker) => Some(worker),
                Member::Ingress(_) | _ => None,
            });
            let (Some(worker), None) = (workers.next(), workers.next()) else {
                return Err(unknown("there is not exactly one server for machines"));
            };
            // Its numbers are what it said last, and nothing can start there.
            if worker.health != Health::Alive {
                return Err(unknown("the server for machines does not answer virtax"));
            }
            room(Said {
                total: worker.memory_total,
                in_use: worker.memory_in_use,
                given: worker.memory_given,
                overcommit: worker.overcommit,
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Said = Said {
        total: Some(Bytes::gib(8)),
        in_use: Some(Bytes::gib(3)),
        given: Some(Bytes::gib(2)),
        overcommit: Some(Overcommit::Times(1.0)),
    };

    #[test]
    fn the_room_is_what_the_server_says() {
        let expected = Room {
            total_bytes: 8 << 30,
            free_bytes: 5 << 30,
            declared_bytes: 2 << 30,
            ratio_percent: 100,
        };
        assert_eq!(room(ALL), Ok(expected));
    }

    #[test]
    fn a_missing_number_is_not_zero() {
        for said in [
            Said { total: None, ..ALL },
            Said {
                in_use: None,
                ..ALL
            },
            Said { given: None, ..ALL },
        ] {
            assert!(matches!(room(said), Err(PlatformError::Unknown { .. })));
        }
    }

    #[test]
    fn a_ratio_becomes_a_percentage() {
        for (times, percent) in [
            (1.0, 100),
            (1.1, 110),
            (1.15, 115),
            (2.0, 200),
            (1.999, 199),
        ] {
            assert_eq!(ratio_percent(Overcommit::Times(times)), Ok(percent));
        }
        ratio_percent(Overcommit::Times(f64::NAN)).unwrap_err();
        let unset = Said {
            overcommit: None,
            ..ALL
        };
        assert_eq!(room(unset).unwrap().ratio_percent, 200);
        let no_limit = Said {
            overcommit: Some(Overcommit::Disabled),
            given: Some(Bytes::gib(100)),
            ..ALL
        };
        assert!(room(no_limit).unwrap().fits(4 << 30));
    }
}
