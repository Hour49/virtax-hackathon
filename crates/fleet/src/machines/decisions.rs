use super::Settings;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::Retire;
use yours_core::serves::{Serves, World};
use yours_core::time::Time;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Idle {
    Keep,
    Sleep,
    Remove,
}

pub(super) fn private(row: &MachineRecord) -> bool {
    matches!(row.purpose, Purpose::App(Serves::Private { .. })) && row.world == World::Live
}

pub(super) fn idle(row: &MachineRecord, open: usize, now: Time, settings: Settings) -> Idle {
    if open != 0 || !private(row) {
        return Idle::Keep;
    }
    let elapsed = now.since(row.last_used);
    if elapsed >= settings.remove_after.as_secs() {
        Idle::Remove
    } else if row.state == MachineState::Running && elapsed >= settings.sleep_after.as_secs() {
        Idle::Sleep
    } else {
        Idle::Keep
    }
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
        Retire::Release(release) => matches!(&row.purpose,
            Purpose::App(Serves::Everyone { release: own }) if own == release),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_core::ids::{DiskId, MachineId, NetworkId};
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
        }
    }

    #[test]
    fn idle_boundaries_and_active_requests() {
        let row = row();
        let settings = Settings::default();
        for (elapsed, open, answer) in [
            (599, 0, Idle::Keep),
            (600, 0, Idle::Sleep),
            (86400, 0, Idle::Remove),
            (86400, 1, Idle::Keep),
        ] {
            assert_eq!(
                idle(&row, open, row.last_used.plus(elapsed), settings),
                answer
            );
        }
        assert_eq!(
            idle(&row, 0, Time::from_seconds(0).unwrap(), settings),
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
}
