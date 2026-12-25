//! The virtual machine platform: machines, points, disks, networks and room.
//!
//! The rules for every implementation:
//! - Every call has a time limit. When it is over, the answer is `Unknown`.
//! - Everything created carries our own mark and the `Tag` as labels, complete, so that it does
//!   not inherit the labels of its point.
//! - A list holds only what carries our mark. What does not is never shown, and never touched.
//! - Removing something that is gone is a success.

use crate::Answer;
use crate::formats::release::ImageRef;
use crate::ids::{DiskId, MachineId, NetworkId, OperationId, PointId};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlatformError {
    /// Our request is wrong. Do not repeat it.
    #[error("refused: {why}")]
    Refused { why: String },
    /// The state does not allow it yet. Nothing happened.
    #[error("not now: {why}")]
    NotNow { why: String },
    /// No room. Nothing happened.
    #[error("full: {why}")]
    Full { why: String },
    #[error("it does not exist")]
    Gone,
    /// No answer. It may have happened, so look before trying again.
    #[error("no answer: {why}")]
    Unknown { why: String },
}

/// Which step of which operation made something. It is a label on everything we create.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag {
    pub operation: OperationId,
    /// The step's place in the plan, from 0.
    pub step: usize,
}

/// Something of ours that exists on the platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen<Id> {
    pub id: Id,
    /// `None`: it has our mark, but its other labels are missing or unreadable.
    pub tag: Option<Tag>,
}

/// What to list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    AllOurs,
    /// An empty answer is not proof that nothing was made: it can still appear.
    MadeBy(Tag),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub processors: u32,
    pub memory_bytes: u64,
}

/// What the platform says a machine is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// On its way: starting, waking or going to sleep.
    Moving,
    Running,
    Asleep,
    Stopped,
    Failed,
}

/// Machines never get a way to the internet. There is no setting for it.
pub trait Machines: Send + Sync {
    /// A new machine from an image, in `network`. Its disk is new too, and has the same labels.
    fn create<'a>(
        &'a self,
        image: &'a ImageRef,
        size: Size,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError>;

    /// A fork. It has the size of its point. `boot` comes from `Points::copy_boot_disk`.
    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError>;

    fn phase<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Phase, PlatformError>;

    /// Waits until the machine runs. It says nothing about the app inside.
    fn arrived<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    /// Done when the machine is asleep and its memory is free again.
    fn sleep<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    /// Done when the machine runs.
    fn wake<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    /// The machine stands still and keeps its memory: nothing in it runs until `resume`. Done when it does.
    /// It still takes its room. `phase` has no word for it and answers `NotNow`. A point can be taken of it, and
    /// a machine that starts from that point runs. One that sleeps or is stopped can't stand still: `NotNow`.
    fn pause<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    /// The machine goes on after `pause`. Done when it runs, also if it ran already. It waits for a pause that is
    /// still on its way. If the server went down meanwhile, the machine may be stopped: then it starts from its
    /// disk. One that sleeps is not woken: `NotNow`.
    fn resume<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    /// Stops the machine if it runs, and removes it. Its disk and network stay.
    fn remove<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError>;

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<MachineId>>, PlatformError>;
}

pub trait Points: Send + Sync {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError>;

    /// Waits until machines can start from the point.
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError>;

    /// A copy of the point's boot disk for one new machine.
    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, DiskId, PlatformError>;

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError>;

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError>;
}

pub trait Networks: Send + Sync {
    /// A private network. Machines in two networks cannot reach each other.
    fn create<'a>(&'a self, tag: &'a Tag) -> Answer<'a, NetworkId, PlatformError>;

    fn remove<'a>(&'a self, network: &'a NetworkId) -> Answer<'a, (), PlatformError>;

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<NetworkId>>, PlatformError>;
}

pub trait Disks: Send + Sync {
    /// A new, empty disk.
    fn create<'a>(&'a self, bytes: u64, tag: &'a Tag) -> Answer<'a, DiskId, PlatformError>;

    fn remove<'a>(&'a self, disk: &'a DiskId) -> Answer<'a, (), PlatformError>;

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<DiskId>>, PlatformError>;
}

pub trait Capacity: Send + Sync {
    fn room(&self) -> Answer<'_, Room, PlatformError>;
}

/// How full the server is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// The declared sizes of all running and paused machines together.
    pub declared_bytes: u64,
    /// How much may be declared, in percent of the total: 100 is a ratio of 1.0.
    pub ratio_percent: u32,
}

impl Room {
    /// Would the platform start a machine of this size? Both rules must hold (spec 01, "Room").
    pub fn fits(&self, memory_bytes: u64) -> bool {
        let declared = u128::from(self.declared_bytes) + u128::from(memory_bytes);
        let most = u128::from(self.total_bytes) * u128::from(self.ratio_percent) / 100;
        self.free_bytes >= memory_bytes && declared <= most
    }

    /// The largest size that `fits`.
    pub fn left_bytes(&self) -> u64 {
        let most = u128::from(self.total_bytes) * u128::from(self.ratio_percent) / 100;
        let undeclared = most.saturating_sub(u128::from(self.declared_bytes));
        u64::try_from(undeclared).map_or(self.free_bytes, |left| left.min(self.free_bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The free memory or the declared sizes, whichever is less.
    #[test]
    fn what_is_left_is_the_largest_size_that_fits() {
        for (free_bytes, declared_bytes, ratio_percent, left) in [
            (60, 30, 100, 60),
            (60, 55, 100, 45),
            (60, 100, 100, 0),
            (60, 120, 100, 0),
            (60, 120, 150, 30),
            (0, 0, 100, 0),
            (100, 0, u32::MAX, 100),
        ] {
            let room = Room {
                total_bytes: 100,
                free_bytes,
                declared_bytes,
                ratio_percent,
            };
            assert_eq!(room.left_bytes(), left, "{room:?}");
            assert!(!room.fits(left + 1), "{room:?}");
            assert!(left == 0 || room.fits(left), "{room:?}");
        }
    }
}
