use super::Settings;
use crate::policy::{self, Fork};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::Retire;
use yours_core::serves::{Serves, World};
use yours_core::time::Time;

pub(super) use crate::policy::Next as Idle;

pub(super) fn private(row: &MachineRecord) -> bool {
    matches!(row.purpose, Purpose::App(Serves::Private { .. })) && row.world == World::Live
}

/// Could room be made with it? A fork that sleeps or goes away takes none for long.
pub(super) fn may_sleep(row: &MachineRecord) -> bool {
    private(row)
        && !matches!(
            row.state,
            MachineState::Sleeping | MachineState::Retiring | MachineState::Gone
        )
}

/// For a machine without a lease.
pub(super) fn idle(row: &MachineRecord, is_awake: bool, now: Time, settings: Settings) -> Idle {
    if !private(row) {
        return Idle::Keep;
    }
    let fork = Fork {
        is_awake,
        open_leases: 0,
        last_used: row.last_used,
        sleeps: row.sleeps,
    };
    policy::next(&fork, now, settings.costs.times_of(&fork))
}

pub(super) fn matches(row: &MachineRecord, what: &Retire) -> bool {
    match what {
        Retire::World(world) => row.world == World::Test(world.clone()),
        Retire::Machines(version) | Retire::Version(version) => match &row.purpose {
            Purpose::App(
                Serves::Shared { version: own } | Serves::Private { version: own, .. },
            ) => own == version,
            Purpose::App(Serves::Everyone { .. })
            | Purpose::Database
            | Purpose::Workspace { .. } => false,
        },
        // Only the operation that made the machine says what its world is for.
        Retire::Worlds(_) => false,
        Retire::Release(release) => matches!(&row.purpose,
            Purpose::App(Serves::Everyone { release: own }) if own == release),
        Retire::OldForks(now) => match (&row.world, &row.purpose) {
            (World::Live, Purpose::App(Serves::Private { person, epoch, .. })) => {
                now.get(person).is_some_and(|now| epoch < now)
            }
            (World::Live | World::Test(_), _) => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Times;
    use yours_core::ids::{DiskId, MachineId, NetworkId};
    use yours_core::machine::MachineState;
    use yours_testkit::build::{epoch, operation, person, school_time, version};

    fn row() -> MachineRecord {
        MachineRecord {
            id: MachineId::new("machine").unwrap(),
            world: World::Live,
            purpose: Purpose::App(Serves::Private {
                version: version("steps"),
                person: person("ana"),
                epoch: epoch(2),
            }),
            state: MachineState::Running,
            operation: operation("start"),
            disk: DiskId::new("disk").unwrap(),
            network: NetworkId::new("net").unwrap(),
            last_used: school_time(),
            sleeps: 0,
        }
    }

    #[test]
    fn idle_boundaries() {
        let row = row();
        let settings = Settings::default();
        let Times {
            sleep_after,
            remove_after,
        } = settings.costs.times(0);
        let (sleep, remove) = (sleep_after.as_secs(), remove_after.as_secs());
        for (elapsed, is_awake, answer) in [
            (sleep - 1, true, Idle::Keep),
            (sleep, true, Idle::Sleep),
            (sleep, false, Idle::Keep),
            (remove - 1, false, Idle::Keep),
            (remove, false, Idle::Remove),
            (remove, true, Idle::Remove),
        ] {
            assert_eq!(
                idle(&row, is_awake, row.last_used.plus(elapsed), settings),
                answer
            );
        }
        assert_eq!(
            idle(&row, true, Time::from_seconds(0).unwrap(), settings),
            Idle::Keep
        );
    }

    #[test]
    fn shared_and_test_machines_are_not_idle_eviction_candidates() {
        let mut row = row();
        row.world = World::Test(yours_core::ids::TestWorldId::new("test").unwrap());
        assert!(!private(&row));
        row.world = World::Live;
        row.purpose = Purpose::App(Serves::Shared {
            version: version("steps"),
        });
        assert!(!private(&row));
    }

    #[test]
    fn retirement_scope_is_exact() {
        let row = row();
        assert!(matches(&row, &Retire::Machines(version("steps"))));
        assert!(!matches(&row, &Retire::Version(version("other"))));
        assert!(!matches(
            &row,
            &Retire::Release(yours_testkit::build::release("release"))
        ));
    }

    #[test]
    fn only_a_fork_from_before_the_epoch_of_its_person_is_old() {
        let old_for = |name, now| Retire::OldForks([(person(name), epoch(now))].into());
        let mut row = row();
        for (name, now, is_old) in [
            ("ana", 1, false),
            ("ana", 2, false),
            ("ana", 3, true),
            ("ben", 3, false),
        ] {
            assert_eq!(matches(&row, &old_for(name, now)), is_old, "{name} {now}");
        }
        row.world = World::Test(yours_core::ids::TestWorldId::new("test").unwrap());
        assert!(!matches(&row, &old_for("ana", 3)));
    }
}
