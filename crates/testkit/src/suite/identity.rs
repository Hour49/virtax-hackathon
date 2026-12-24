//! The suite for `Identity`. An old answer would give one person's data to another.

use super::cases;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Identity, IdentityError};
use yours_core::ports::platform::{Machines, PlatformError};

/// What the real side tests by itself.
pub const NOT_PROVEN: [&str; 3] = [
    "when the platform does not answer, the answer is `NoAnswer`, and not an old one",
    "a connection of a machine that was removed is refused, also after another has its address",
    "the address of a connection is the one of the machine that opened it",
];

pub type StartMachine =
    Box<dyn Fn() -> Answer<'static, (MachineId, IpAddr), PlatformError> + Send + Sync>;

/// A platform that gives the first free address to a new machine. Nobody else starts machines. The
/// setup removes what a case leaves.
pub struct Setup {
    pub identity: Arc<dyn Identity>,
    pub machines: Arc<dyn Machines>,
    /// Starts one more machine that runs, and tells its address.
    pub start: StartMachine,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        each_address_names_its_machine
        an_address_that_is_used_again_names_the_new_machine
        a_machine_that_sleeps_is_nobody_and_keeps_its_address
        an_address_without_a_machine_is_nobody
    }
}

async fn each_address_names_its_machine(setup: Setup) {
    let (one, first) = (setup.start)().await.unwrap();
    let (two, second) = (setup.start)().await.unwrap();
    for _ in 0..2 {
        assert_eq!(setup.identity.who_is(first).await, Ok(one.clone()));
        assert_eq!(setup.identity.who_is(second).await, Ok(two.clone()));
    }
}

async fn an_address_that_is_used_again_names_the_new_machine(setup: Setup) {
    let (mut machine, address) = (setup.start)().await.unwrap();
    // Asking while nobody has the address could throw an old answer away, so once nobody asks.
    for asks_between in [false, true] {
        let before = setup.identity.who_is(address).await;
        assert_eq!(before, Ok(machine.clone()));
        setup.machines.remove(&machine).await.unwrap();
        if asks_between {
            let between = setup.identity.who_is(address).await;
            assert_eq!(between, Err(IdentityError::Nobody));
        }
        let (next, same) = (setup.start)().await.unwrap();
        assert_eq!(same, address, "without this, the case shows nothing");
        assert_ne!(next, machine);
        assert_eq!(setup.identity.who_is(address).await, Ok(next.clone()));
        machine = next;
    }
}

/// It opens no connections, so nobody can speak for it, and no other machine gets its address.
async fn a_machine_that_sleeps_is_nobody_and_keeps_its_address(setup: Setup) {
    let (sleeper, address) = (setup.start)().await.unwrap();
    setup.machines.sleep(&sleeper).await.unwrap();
    let (other, its_address) = (setup.start)().await.unwrap();
    assert_ne!(its_address, address);
    let asleep = setup.identity.who_is(address).await;
    assert_eq!(asleep, Err(IdentityError::Nobody));
    assert_eq!(setup.identity.who_is(its_address).await, Ok(other));
    setup.machines.wake(&sleeper).await.unwrap();
    assert_eq!(setup.identity.who_is(address).await, Ok(sleeper));
}

async fn an_address_without_a_machine_is_nobody(setup: Setup) {
    // It is only for examples in books, so no platform gives it out.
    let nowhere = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
    let nobody = Err(IdentityError::Nobody);
    assert_eq!(setup.identity.who_is(nowhere).await, nobody);
    let (machine, address) = (setup.start)().await.unwrap();
    setup.machines.remove(&machine).await.unwrap();
    assert_eq!(setup.identity.who_is(address).await, nobody);
}
